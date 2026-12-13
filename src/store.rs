// Rust guideline compliant 2025-10-17
//! SQLite-backed persistence for tasks and their activity timelines.
//!
//! All access goes through a single connection guarded by a mutex. Every
//! operation is a handful of indexed queries, so the lock is held only briefly
//! and is never held across an `.await`.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::model::{Event, NewEvent, NewTask, Status, Task, TaskDetail, TaskFilter, TaskId, TaskPatch};

const SCHEMA: &str = "
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS tasks (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    title        TEXT NOT NULL,
    description  TEXT,
    status       TEXT NOT NULL,
    agent        TEXT,
    session_id   TEXT,
    project      TEXT,
    external_key TEXT UNIQUE,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS tasks_session ON tasks(session_id, status);
CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id    INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    message    TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS events_task ON events(task_id, id);
CREATE TABLE IF NOT EXISTS tool_calls (
    agent      TEXT NOT NULL,
    session_id TEXT NOT NULL,
    call_id    TEXT NOT NULL,
    summary    TEXT NOT NULL,
    background INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    ended_at   TEXT,
    PRIMARY KEY (agent, session_id, call_id)
);
";

const TASK_COLUMNS: &str =
    "id, title, description, status, agent, session_id, project, external_key, created_at, updated_at";

/// Persistent task store.
#[derive(Debug)]
pub struct Store {
    conn: Mutex<Connection>,
}

/// Outcome of [`Store::upsert`].
#[derive(Debug, Clone, PartialEq)]
pub struct Upserted {
    /// The task after the operation.
    pub task: Task,
    /// `true` if a new task was inserted, `false` if an existing one was updated.
    pub created: bool,
}

impl Store {
    /// Opens (creating if needed) the database file at `path`.
    ///
    /// # Errors
    /// Fails if the file cannot be opened or the schema cannot be applied.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("opening database {}", path.display()))?;
        Self::with_connection(conn)
    }

    /// Opens a throwaway in-memory database for tests.
    ///
    /// # Errors
    /// Fails if the schema cannot be applied.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        Self::with_connection(Connection::open_in_memory()?)
    }

    fn with_connection(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA).context("applying schema")?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A poisoned lock means a previous operation panicked mid-way; SQLite
        // keeps the data consistent, so continuing is safe.
        self.conn.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Creates a task, or updates the existing one with the same `external_key`.
    ///
    /// On update, the title is replaced and description/status/agent are
    /// replaced only when provided. Status changes are recorded on the timeline.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn upsert(&self, new: &NewTask) -> Result<Upserted> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let now = Utc::now();

        let existing = match &new.external_key {
            Some(key) => tx
                .query_row(&format!("SELECT {TASK_COLUMNS} FROM tasks WHERE external_key = ?1"), [key], task_from_row)
                .optional()?,
            None => None,
        };

        let (id, created) = if let Some(old) = existing {
            let status = new.status.unwrap_or(old.status);
            tx.execute(
                "UPDATE tasks SET title = ?1, description = COALESCE(?2, description), status = ?3,
                 agent = COALESCE(?4, agent), project = COALESCE(?5, project), updated_at = ?6 WHERE id = ?7",
                params![new.title, new.description, status.as_str(), new.agent, new.project, now, old.id],
            )?;
            if status != old.status {
                insert_event(&tx, old.id, "status", &format!("{} → {}", old.status, status))?;
            }
            (old.id, false)
        } else {
            let status = new.status.unwrap_or(Status::Todo);
            tx.execute(
                "INSERT INTO tasks (title, description, status, agent, session_id, project, external_key, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![
                    new.title,
                    new.description,
                    status.as_str(),
                    new.agent,
                    new.session_id,
                    new.project,
                    new.external_key,
                    now
                ],
            )?;
            let id = tx.last_insert_rowid();
            let by = new.agent.as_deref().map(|a| format!(" by {a}")).unwrap_or_default();
            insert_event(&tx, id, "created", &format!("Created in {status}{by}"))?;
            (id, true)
        };

        let task = fetch_task(&tx, id)?.context("task vanished during upsert")?;
        tx.commit()?;
        Ok(Upserted { task, created })
    }

    /// Returns the task and its timeline, or `None` if it does not exist.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn detail(&self, id: TaskId) -> Result<Option<TaskDetail>> {
        let conn = self.conn();
        let Some(task) = fetch_task(&conn, id)? else {
            return Ok(None);
        };
        let mut stmt =
            conn.prepare("SELECT id, task_id, kind, message, created_at FROM events WHERE task_id = ?1 ORDER BY id")?;
        let events = stmt.query_map([id], event_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(TaskDetail { task, events }))
    }

    /// Lists tasks matching `filter`, most recently updated first, with their latest activity.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn list(&self, filter: &TaskFilter) -> Result<Vec<Task>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {TASK_COLUMNS},
                    (SELECT message FROM events WHERE task_id = tasks.id ORDER BY id DESC LIMIT 1)
             FROM tasks
             WHERE (?1 IS NULL OR status = ?1) AND (?2 IS NULL OR project = ?2)
               AND (?3 IS NULL OR agent = ?3) AND (?4 IS NULL OR session_id = ?4)
             ORDER BY updated_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map(
            params![filter.status.map(Status::as_str), filter.project, filter.agent, filter.session_id],
            |row| Ok(Task { last_activity: row.get(10)?, ..task_from_row(row)? }),
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Applies `patch` to a task, returning the updated task or `None` if missing.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn update(&self, id: TaskId, patch: &TaskPatch) -> Result<Option<Task>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let Some(old) = fetch_task(&tx, id)? else {
            return Ok(None);
        };
        let status = patch.status.unwrap_or(old.status);
        tx.execute(
            "UPDATE tasks SET title = COALESCE(?1, title), description = COALESCE(?2, description),
             status = ?3, agent = COALESCE(?4, agent), updated_at = ?5 WHERE id = ?6",
            params![patch.title, patch.description, status.as_str(), patch.agent, Utc::now(), id],
        )?;
        if status != old.status {
            insert_event(&tx, id, "status", &format!("{} → {}", old.status, status))?;
        }
        if let Some(note) = patch.note.as_deref().filter(|n| !n.trim().is_empty()) {
            insert_event(&tx, id, "note", note)?;
        }
        let task = fetch_task(&tx, id)?;
        tx.commit()?;
        Ok(task)
    }

    /// Appends an event to a task's timeline, or returns `None` if the task is missing.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn add_event(&self, id: TaskId, event: &NewEvent) -> Result<Option<Event>> {
        let conn = self.conn();
        if fetch_task(&conn, id)?.is_none() {
            return Ok(None);
        }
        let event_id = insert_event(&conn, id, event.kind.as_deref().unwrap_or("note"), &event.message)?;
        conn.execute("UPDATE tasks SET updated_at = ?1 WHERE id = ?2", params![Utc::now(), id])?;
        let event = conn.query_row(
            "SELECT id, task_id, kind, message, created_at FROM events WHERE id = ?1",
            [event_id],
            event_from_row,
        )?;
        Ok(Some(event))
    }

    /// Deletes a task and its timeline. Returns `false` if it did not exist.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn delete(&self, id: TaskId) -> Result<bool> {
        Ok(self.conn().execute("DELETE FROM tasks WHERE id = ?1", [id])? > 0)
    }

    /// Deletes several tasks and their timelines at once. Returns how many existed.
    ///
    /// # Errors
    /// Fails on database errors; no task is deleted in that case.
    pub fn delete_many(&self, ids: &[TaskId]) -> Result<usize> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut deleted = 0;
        {
            let mut stmt = tx.prepare("DELETE FROM tasks WHERE id = ?1")?;
            for id in ids {
                deleted += stmt.execute([id])?;
            }
        }
        tx.commit()?;
        Ok(deleted)
    }

    /// Looks up a task by its idempotency key.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn find_by_key(&self, key: &str) -> Result<Option<Task>> {
        Ok(self
            .conn()
            .query_row(&format!("SELECT {TASK_COLUMNS} FROM tasks WHERE external_key = ?1"), [key], task_from_row)
            .optional()?)
    }

    /// Records that a tool call started.
    ///
    /// Hooks run asynchronously, so a fast call's `PostToolUse` can arrive
    /// before its `PreToolUse`; a call already on record is left as it is.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn call_started(&self, agent: &str, session_id: &str, call_id: &str, summary: &str) -> Result<()> {
        self.conn().execute(
            "INSERT OR IGNORE INTO tool_calls (agent, session_id, call_id, summary, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![agent, session_id, call_id, summary, Utc::now()],
        )?;
        Ok(())
    }

    /// Records that a tool call returned.
    ///
    /// A `background` call left work running, so it stays open. A call never
    /// seen starting is recorded anyway, so a late `PreToolUse` cannot reopen it.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn call_ended(
        &self,
        agent: &str,
        session_id: &str,
        call_id: &str,
        summary: &str,
        background: bool,
    ) -> Result<()> {
        let now = Utc::now();
        let ended = (!background).then_some(now);
        self.conn().execute(
            "INSERT INTO tool_calls (agent, session_id, call_id, summary, background, started_at, ended_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (agent, session_id, call_id)
             DO UPDATE SET background = excluded.background, ended_at = excluded.ended_at",
            params![agent, session_id, call_id, summary, background, now, ended],
        )?;
        Ok(())
    }

    /// Closes a session's open calls, background ones too when `include_background`.
    /// Returns how many were closed.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn close_calls(&self, agent: &str, session_id: &str, include_background: bool) -> Result<usize> {
        Ok(self.conn().execute(
            "UPDATE tool_calls SET ended_at = ?4
             WHERE agent = ?1 AND session_id = ?2 AND ended_at IS NULL AND (?3 OR background = 0)",
            params![agent, session_id, include_background, Utc::now()],
        )?)
    }

    /// Releases hook cards whose session has been silent for `stale_after`.
    ///
    /// Only in-progress cards written by a hook (keyed `{agent}:{session}:...`)
    /// are considered; cards created through the API are never touched. Every
    /// tool call refreshes a session's in-progress cards, so a card idle past
    /// the threshold belongs to a session that ended without a `Stop` hook.
    /// Prompt cards move to done; todo and task cards go back to the to-do
    /// column, since their work may be unfinished. Each release leaves a note
    /// on the card's timeline. Returns the number of cards released.
    ///
    /// A session inside a tool call is busy, not silent: a long command sends
    /// nothing until it returns. Its cards are kept while the call has been
    /// open for less than `max_call`, which bounds how long a session killed
    /// mid-call can hold them. A zero `max_call` turns this off. Records of
    /// closed calls and of calls past `max_call` are swept here too.
    ///
    /// # Errors
    /// Fails on database errors, or if a duration is too large to subtract from `now`.
    pub fn release_stale(&self, stale_after: Duration, max_call: Duration, now: DateTime<Utc>) -> Result<usize> {
        let before = |d: Duration| {
            chrono::Duration::from_std(d).ok().and_then(|d| now.checked_sub_signed(d)).context("duration out of range")
        };
        let cutoff = before(stale_after)?;
        let call_cutoff = before(max_call)?;
        let candidates = {
            let conn = self.conn();
            conn.execute(
                "DELETE FROM tool_calls WHERE ended_at < ?1 OR (ended_at IS NULL AND started_at < ?2)",
                params![cutoff, call_cutoff],
            )?;
            let mut stmt = conn.prepare(&format!(
                "SELECT {TASK_COLUMNS} FROM tasks
                 WHERE status = ?1 AND session_id IS NOT NULL AND agent IS NOT NULL
                   AND external_key IS NOT NULL AND updated_at < ?2
                   AND NOT EXISTS (
                       SELECT 1 FROM tool_calls c
                       WHERE c.agent = tasks.agent AND c.session_id = tasks.session_id
                         AND c.ended_at IS NULL AND c.started_at >= ?3)"
            ))?;
            stmt.query_map(params![Status::InProgress.as_str(), cutoff, call_cutoff], task_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let minutes = stale_after.as_secs() / 60;
        let mut released = 0;
        for task in candidates {
            let (Some(agent), Some(session), Some(key)) = (&task.agent, &task.session_id, &task.external_key) else {
                continue;
            };
            let Some(kind) = key.strip_prefix(&format!("{agent}:{session}:")) else {
                continue;
            };
            let status = if kind.starts_with("prompt:") { Status::Done } else { Status::Todo };
            let patch = TaskPatch {
                status: Some(status),
                note: Some(format!("Released by the watchdog: no activity from the session for {minutes} min")),
                ..TaskPatch::default()
            };
            if self.update(task.id, &patch)?.is_some() {
                released += 1;
            }
        }
        Ok(released)
    }
}

fn fetch_task(conn: &Connection, id: TaskId) -> Result<Option<Task>> {
    Ok(conn.query_row(&format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?1"), [id], task_from_row).optional()?)
}

fn insert_event(conn: &Connection, task_id: TaskId, kind: &str, message: &str) -> Result<i64> {
    conn.execute(
        "INSERT INTO events (task_id, kind, message, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![task_id, kind, message, Utc::now()],
    )?;
    Ok(conn.last_insert_rowid())
}

fn task_from_row(row: &Row<'_>) -> rusqlite::Result<Task> {
    let status: String = row.get(3)?;
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: status
            .parse()
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e)))?,
        agent: row.get(4)?,
        session_id: row.get(5)?,
        project: row.get(6)?,
        external_key: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        last_activity: None,
        url: None,
    })
}

fn event_from_row(row: &Row<'_>) -> rusqlite::Result<Event> {
    Ok(Event {
        id: row.get(0)?,
        task_id: row.get(1)?,
        kind: row.get(2)?,
        message: row.get(3)?,
        created_at: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_task(title: &str) -> NewTask {
        NewTask { title: title.to_owned(), ..NewTask::default() }
    }

    #[test]
    fn create_defaults_to_todo_and_logs_event() {
        let store = Store::open_in_memory().unwrap();
        let up = store.upsert(&new_task("write tests")).unwrap();
        assert!(up.created);
        assert_eq!(up.task.status, Status::Todo);
        let detail = store.detail(up.task.id).unwrap().unwrap();
        assert_eq!(detail.events.len(), 1);
        assert_eq!(detail.events[0].kind, "created");
    }

    #[test]
    fn upsert_by_key_updates_in_place() {
        let store = Store::open_in_memory().unwrap();
        let mut t = new_task("a");
        t.external_key = Some("k1".into());
        let first = store.upsert(&t).unwrap();
        t.title = "a renamed".into();
        t.status = Some(Status::InProgress);
        let second = store.upsert(&t).unwrap();
        assert!(!second.created);
        assert_eq!(first.task.id, second.task.id);
        assert_eq!(second.task.title, "a renamed");
        assert_eq!(second.task.status, Status::InProgress);
        let events = store.detail(first.task.id).unwrap().unwrap().events;
        assert_eq!(events.last().unwrap().message, "todo → in_progress");
    }

    #[test]
    fn update_moves_and_notes() {
        let store = Store::open_in_memory().unwrap();
        let id = store.upsert(&new_task("x")).unwrap().task.id;
        let patch = TaskPatch { status: Some(Status::Done), note: Some("shipped".into()), ..TaskPatch::default() };
        let task = store.update(id, &patch).unwrap().unwrap();
        assert_eq!(task.status, Status::Done);
        let kinds: Vec<_> = store.detail(id).unwrap().unwrap().events.into_iter().map(|e| e.kind).collect();
        assert_eq!(kinds, ["created", "status", "note"]);
        assert!(store.update(999, &patch).unwrap().is_none());
    }

    #[test]
    fn list_filters_by_status() {
        let store = Store::open_in_memory().unwrap();
        store.upsert(&new_task("a")).unwrap();
        let mut b = new_task("b");
        b.status = Some(Status::Done);
        store.upsert(&b).unwrap();
        let done = store.list(&TaskFilter { status: Some(Status::Done), ..TaskFilter::default() }).unwrap();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].title, "b");
        assert_eq!(store.list(&TaskFilter::default()).unwrap().len(), 2);
    }

    #[test]
    fn delete_cascades_events() {
        let store = Store::open_in_memory().unwrap();
        let id = store.upsert(&new_task("a")).unwrap().task.id;
        store.add_event(id, &NewEvent { message: "hi".into(), kind: None }).unwrap().unwrap();
        assert!(store.delete(id).unwrap());
        assert!(!store.delete(id).unwrap());
        assert!(store.detail(id).unwrap().is_none());
    }

    #[test]
    fn delete_many_counts_existing_only() {
        let store = Store::open_in_memory().unwrap();
        let a = store.upsert(&new_task("a")).unwrap().task.id;
        let b = store.upsert(&new_task("b")).unwrap().task.id;
        let c = store.upsert(&new_task("c")).unwrap().task.id;
        assert_eq!(store.delete_many(&[a, b, 999]).unwrap(), 2);
        let left = store.list(&TaskFilter::default()).unwrap();
        assert_eq!(left.iter().map(|t| t.id).collect::<Vec<_>>(), vec![c]);
        assert_eq!(store.delete_many(&[]).unwrap(), 0);
    }

    #[test]
    fn list_carries_latest_activity() {
        let store = Store::open_in_memory().unwrap();
        let id = store.upsert(&new_task("a")).unwrap().task.id;
        store.add_event(id, &NewEvent { message: "Bash: cargo test".into(), kind: Some("tool".into()) }).unwrap();
        let listed = store.list(&TaskFilter::default()).unwrap();
        assert_eq!(listed[0].last_activity.as_deref(), Some("Bash: cargo test"));
        assert!(store.detail(id).unwrap().unwrap().task.last_activity.is_none());
    }

    fn session_card(key: &str, status: Status) -> NewTask {
        NewTask {
            title: key.to_owned(),
            status: Some(status),
            agent: Some("claude-code".into()),
            session_id: Some("s1".into()),
            external_key: Some(format!("claude-code:s1:{key}")),
            ..NewTask::default()
        }
    }

    #[test]
    fn watchdog_releases_only_silent_hook_cards() {
        let store = Store::open_in_memory().unwrap();
        let prompt = store.upsert(&session_card("prompt:fix it", Status::InProgress)).unwrap().task.id;
        let todo = store.upsert(&session_card("todo:write tests", Status::InProgress)).unwrap().task.id;
        let waiting = store.upsert(&session_card("todo:later", Status::Todo)).unwrap().task.id;
        let mut manual = new_task("deploy");
        manual.status = Some(Status::InProgress);
        manual.external_key = Some("ci:deploy".into());
        let manual = store.upsert(&manual).unwrap().task.id;
        let stale_after = Duration::from_mins(30);

        // Nothing is stale yet.
        assert_eq!(store.release_stale(stale_after, MAX_CALL, Utc::now()).unwrap(), 0);

        let later = Utc::now() + chrono::Duration::minutes(31);
        assert_eq!(store.release_stale(stale_after, MAX_CALL, later).unwrap(), 2);
        let status = |id| store.detail(id).unwrap().unwrap().task.status;
        assert_eq!(status(prompt), Status::Done);
        assert_eq!(status(todo), Status::Todo);
        assert_eq!(status(waiting), Status::Todo);
        assert_eq!(status(manual), Status::InProgress);

        let events = store.detail(prompt).unwrap().unwrap().events;
        assert!(events.iter().any(|e| e.kind == "note" && e.message.contains("watchdog")));

        // A second sweep finds nothing left to release.
        assert_eq!(store.release_stale(stale_after, MAX_CALL, later).unwrap(), 0);
    }

    const MAX_CALL: Duration = Duration::from_mins(120);
    const STALE: Duration = Duration::from_mins(30);

    fn in_progress_prompt(store: &Store) -> TaskId {
        store.upsert(&session_card("prompt:run the tests", Status::InProgress)).unwrap().task.id
    }

    fn minutes_from_now(minutes: i64) -> DateTime<Utc> {
        Utc::now() + chrono::Duration::minutes(minutes)
    }

    #[test]
    fn an_open_call_keeps_a_silent_session() {
        let store = Store::open_in_memory().unwrap();
        let card = in_progress_prompt(&store);
        store.call_started("claude-code", "s1", "toolu_1", "Bash: cargo test").unwrap();

        // Forty minutes into one long command: busy, not dead.
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 0);
        assert_eq!(store.detail(card).unwrap().unwrap().task.status, Status::InProgress);

        // Once the call returns, silence counts again.
        store.call_ended("claude-code", "s1", "toolu_1", "Bash: cargo test", false).unwrap();
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 1);
    }

    #[test]
    fn a_call_past_the_limit_no_longer_protects() {
        let store = Store::open_in_memory().unwrap();
        in_progress_prompt(&store);
        store.call_started("claude-code", "s1", "toolu_1", "Bash: sleep").unwrap();
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(121)).unwrap(), 1);
        // The expired record was swept.
        assert_eq!(store.close_calls("claude-code", "s1", true).unwrap(), 0);
    }

    #[test]
    fn a_zero_limit_turns_the_protection_off() {
        let store = Store::open_in_memory().unwrap();
        in_progress_prompt(&store);
        store.call_started("claude-code", "s1", "toolu_1", "Bash: sleep").unwrap();
        assert_eq!(store.release_stale(STALE, Duration::ZERO, minutes_from_now(40)).unwrap(), 1);
    }

    #[test]
    fn a_late_pre_tool_use_does_not_reopen_a_call() {
        let store = Store::open_in_memory().unwrap();
        in_progress_prompt(&store);
        store.call_ended("claude-code", "s1", "toolu_1", "Read: a.rs", false).unwrap();
        store.call_started("claude-code", "s1", "toolu_1", "Read: a.rs").unwrap();
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 1);
    }

    #[test]
    fn a_background_call_outlives_stop_but_not_session_end() {
        let store = Store::open_in_memory().unwrap();
        let card = store.upsert(&session_card("todo:run the suite", Status::InProgress)).unwrap().task.id;
        store.call_started("claude-code", "s1", "toolu_1", "Bash: cargo test").unwrap();
        store.call_ended("claude-code", "s1", "toolu_1", "Bash: cargo test", true).unwrap();
        store.call_started("claude-code", "s1", "toolu_2", "Read: a.rs").unwrap();

        // Stop closes the foreground call only; the job keeps the session busy.
        assert_eq!(store.close_calls("claude-code", "s1", false).unwrap(), 1);
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 0);

        assert_eq!(store.close_calls("claude-code", "s1", true).unwrap(), 1);
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 1);
        assert_eq!(store.detail(card).unwrap().unwrap().task.status, Status::Todo);
    }

    #[test]
    fn calls_are_scoped_to_agent_and_session() {
        let store = Store::open_in_memory().unwrap();
        in_progress_prompt(&store);
        store.call_started("plank", "s1", "toolu_1", "bash: make").unwrap();
        store.call_started("claude-code", "s2", "toolu_1", "Bash: make").unwrap();
        assert_eq!(store.release_stale(STALE, MAX_CALL, minutes_from_now(40)).unwrap(), 1);
    }
}

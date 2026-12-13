// Rust guideline compliant 2025-10-17
//! Translation of raw Claude Code hook payloads into board actions.
//!
//! `UserPromptSubmit`, `PreToolUse`, `PostToolUse` and `Stop` hooks can pipe their stdin
//! straight to `POST /api/hooks/{agent}` (e.g. `/api/hooks/claude-code`); the
//! path segment names the agent recorded on the cards. Payloads are mapped as follows:
//!
//! * `UserPromptSubmit`: the prompt becomes an in-progress card, so every
//!   request the user makes is visible even when the agent keeps no todo list.
//! * `Stop` / `SessionEnd`: the session's in-progress prompt cards move to done.
//! * `TodoWrite`: every todo becomes a card, keyed by session and content, so
//!   re-sending the list moves cards between columns instead of duplicating them.
//! * `TaskCreate` / `TaskUpdate`: each Claude Code task becomes a card keyed by
//!   session and task id.
//! * Any other tool: a one-line summary is appended to the timeline of every
//!   card of that session that is currently in progress.
//! * `PreToolUse` / `PostToolUse` / `PostToolUseFailure`: open and close a
//!   record of the call, keyed by `tool_use_id`, so the watchdog can tell a
//!   session running one long command from a session that has gone away. A
//!   call made with `run_in_background` stays open after its `PostToolUse`,
//!   until the session ends or the call outlives the watchdog's limit.

use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::model::{NewTask, Status, TaskPatch};

/// Maximum characters of a tool summary kept on the timeline.
const SUMMARY_LIMIT: usize = 200;

/// Maximum characters of a prompt used as a card title.
const TITLE_LIMIT: usize = 100;

/// The subset of a Claude Code hook payload this server understands.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HookPayload {
    /// Claude Code session identifier.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Working directory of the session.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Hook event, e.g. `PostToolUse`.
    #[serde(default)]
    pub hook_event_name: Option<String>,
    /// Tool that was used, for tool hooks.
    #[serde(default)]
    pub tool_name: Option<String>,
    /// Identifier pairing a tool call's `PreToolUse` with its `PostToolUse`.
    #[serde(default)]
    pub tool_use_id: Option<String>,
    /// Tool arguments.
    #[serde(default)]
    pub tool_input: Value,
    /// Tool result, for `PostToolUse`.
    #[serde(default)]
    pub tool_response: Value,
    /// The user's prompt, for `UserPromptSubmit`.
    #[serde(default)]
    pub prompt: Option<String>,
}

/// A change to apply to the board as a result of a hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookAction {
    /// Create the card, or update the one with the same `external_key`.
    Upsert(NewTask),
    /// Update the card with the given key, if it exists.
    Patch {
        /// Idempotency key of the card.
        key: String,
        /// Changes to apply.
        patch: TaskPatch,
    },
    /// Append a `tool` event to every in-progress card of the agent's session.
    Activity {
        /// Agent whose cards receive the event.
        agent: String,
        /// Session whose in-progress cards receive the event.
        session_id: String,
        /// One-line summary.
        message: String,
    },
    /// Record that a tool call started and has not finished yet.
    CallStarted {
        /// Agent making the call.
        agent: String,
        /// Session making the call.
        session_id: String,
        /// The call's `tool_use_id`.
        call_id: String,
        /// One-line summary of the call.
        summary: String,
    },
    /// Record that a tool call returned. A background call stays open.
    CallEnded {
        /// Agent that made the call.
        agent: String,
        /// Session that made the call.
        session_id: String,
        /// The call's `tool_use_id`.
        call_id: String,
        /// One-line summary of the call.
        summary: String,
        /// `true` when the call started work that keeps running (`run_in_background`).
        background: bool,
    },
    /// Close the session's open calls: the agent is no longer inside a tool call.
    CloseCalls {
        /// Agent whose calls are closed.
        agent: String,
        /// Session whose calls are closed.
        session_id: String,
        /// Also close calls left running in the background (the session ended).
        include_background: bool,
    },
    /// Move the agent's in-progress prompt cards of the session to done.
    FinishPrompts {
        /// Agent whose prompt cards are finished.
        agent: String,
        /// Session whose prompt cards are finished.
        session_id: String,
    },
}

/// Key prefix shared by all prompt cards of an agent's session.
#[must_use]
pub fn prompt_key_prefix(agent: &str, session_id: &str) -> String {
    format!("{agent}:{session_id}:prompt:")
}

/// Maps a hook payload sent on behalf of `agent` to the board actions it implies.
/// Unknown payloads map to nothing.
#[must_use]
pub fn actions(agent: &str, payload: &HookPayload) -> Vec<HookAction> {
    let session = payload.session_id.clone().unwrap_or_else(|| "unknown".to_owned());
    let project = payload
        .cwd
        .as_deref()
        .and_then(|cwd| Path::new(cwd).file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let base =
        NewTask { agent: Some(agent.to_owned()), session_id: Some(session.clone()), project, ..NewTask::default() };

    let close = |include_background| HookAction::CloseCalls {
        agent: agent.to_owned(),
        session_id: session.clone(),
        include_background,
    };
    let call_id = payload.tool_use_id.clone().filter(|id| !id.is_empty());
    let tool = payload.tool_name.as_deref().unwrap_or("tool");
    let mut leading = Vec::new();
    match payload.hook_event_name.as_deref() {
        Some("UserPromptSubmit") => {
            let Some(prompt) = payload.prompt.as_deref().map(str::trim).filter(|p| !p.is_empty()) else {
                return vec![close(false)];
            };
            let first_line = prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or(prompt).trim();
            // A prompt means the agent was idle, so no foreground call is still running.
            return vec![
                close(false),
                HookAction::Upsert(NewTask {
                    title: truncate(first_line, TITLE_LIMIT),
                    description: Some(prompt.to_owned()),
                    status: Some(Status::InProgress),
                    external_key: Some(format!("{}{prompt}", prompt_key_prefix(agent, &session))),
                    ..base
                }),
            ];
        }
        Some("Stop") => {
            return vec![
                HookAction::FinishPrompts { agent: agent.to_owned(), session_id: session.clone() },
                close(false),
            ];
        }
        Some("SessionEnd") => {
            return vec![
                HookAction::FinishPrompts { agent: agent.to_owned(), session_id: session.clone() },
                close(true),
            ];
        }
        Some("PreToolUse") => {
            return call_id
                .map(|call_id| HookAction::CallStarted {
                    agent: agent.to_owned(),
                    session_id: session,
                    call_id,
                    summary: summarize(tool, &payload.tool_input),
                })
                .into_iter()
                .collect();
        }
        Some("PostToolUseFailure") => {
            let summary = summarize(tool, &payload.tool_input);
            let mut out: Vec<HookAction> = call_id
                .map(|call_id| HookAction::CallEnded {
                    agent: agent.to_owned(),
                    session_id: session.clone(),
                    call_id,
                    summary: summary.clone(),
                    background: false,
                })
                .into_iter()
                .collect();
            out.push(HookAction::Activity {
                agent: agent.to_owned(),
                session_id: session,
                message: truncate(&format!("{summary} (failed)"), SUMMARY_LIMIT),
            });
            return out;
        }
        Some("PostToolUse") | None => {
            if let Some(call_id) = call_id {
                leading.push(HookAction::CallEnded {
                    agent: agent.to_owned(),
                    session_id: session.clone(),
                    call_id,
                    summary: summarize(tool, &payload.tool_input),
                    background: payload.tool_input["run_in_background"].as_bool() == Some(true),
                });
            }
        }
        Some(_) => return Vec::new(),
    }
    leading.extend(tool_actions(agent, &session, payload, base));
    leading
}

/// Maps a finished tool call to the card changes it implies.
fn tool_actions(agent: &str, session: &str, payload: &HookPayload, base: NewTask) -> Vec<HookAction> {
    let input = &payload.tool_input;
    match payload.tool_name.as_deref() {
        Some("TodoWrite") => input["todos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|todo| {
                let content = todo["content"].as_str()?.trim();
                if content.is_empty() {
                    return None;
                }
                Some(HookAction::Upsert(NewTask {
                    title: content.to_owned(),
                    status: todo["status"].as_str().and_then(|s| s.parse().ok()),
                    external_key: Some(format!("{agent}:{session}:todo:{content}")),
                    ..base.clone()
                }))
            })
            .collect(),
        Some("TaskCreate") => {
            let Some(subject) = input["subject"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                return Vec::new();
            };
            let key = match created_task_id(&payload.tool_response) {
                Some(id) => format!("{agent}:{session}:task:{id}"),
                None => format!("{agent}:{session}:todo:{subject}"),
            };
            vec![HookAction::Upsert(NewTask {
                title: subject.to_owned(),
                description: input["description"].as_str().map(str::to_owned),
                status: Some(Status::Todo),
                external_key: Some(key),
                ..base
            })]
        }
        Some("TaskUpdate") => {
            let Some(id) = scalar_string(&input["taskId"]) else {
                return Vec::new();
            };
            let patch = TaskPatch {
                title: input["subject"].as_str().map(str::to_owned),
                description: input["description"].as_str().map(str::to_owned),
                status: input["status"].as_str().and_then(|s| s.parse().ok()),
                ..TaskPatch::default()
            };
            if patch == TaskPatch::default() {
                return Vec::new();
            }
            vec![HookAction::Patch { key: format!("{agent}:{session}:task:{id}"), patch }]
        }
        Some("TaskList" | "TaskGet") | None => Vec::new(),
        Some(tool) => vec![HookAction::Activity {
            agent: agent.to_owned(),
            session_id: session.to_owned(),
            message: summarize(tool, input),
        }],
    }
}

/// Extracts the id of a task created by `TaskCreate` from its tool response.
fn created_task_id(response: &Value) -> Option<String> {
    for pointer in ["/task/id", "/taskId", "/id"] {
        if let Some(id) = response.pointer(pointer).and_then(scalar_string) {
            return Some(id);
        }
    }
    // Fall back to text such as "Task #3 created successfully".
    let text = response.as_str()?;
    let digits: String = text.split_once('#')?.1.chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Builds a one-line, truncated description of a tool call.
fn summarize(tool: &str, input: &Value) -> String {
    let detail = ["command", "file_path", "pattern", "url", "query", "description", "prompt"]
        .iter()
        .find_map(|field| input[field].as_str())
        .unwrap_or_default();
    let line = detail.lines().next().unwrap_or_default();
    let message = if line.is_empty() { tool.to_owned() } else { format!("{tool}: {line}") };
    truncate(&message, SUMMARY_LIMIT)
}

/// Cuts `text` to at most `limit` characters, marking the cut with an ellipsis.
fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() > limit { text.chars().take(limit).collect::<String>() + "…" } else { text.to_owned() }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Agent name used by the Claude Code hook URL.
    const AGENT: &str = "claude-code";

    fn payload(value: Value) -> HookPayload {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn todo_write_upserts_each_todo() {
        let p = payload(json!({
            "session_id": "s1",
            "cwd": "/home/me/proj",
            "hook_event_name": "PostToolUse",
            "tool_name": "TodoWrite",
            "tool_input": {"todos": [
                {"content": "Write parser", "status": "completed", "activeForm": "Writing parser"},
                {"content": "Add tests", "status": "in_progress", "activeForm": "Adding tests"},
                {"content": "  ", "status": "pending"}
            ]}
        }));
        let actions = actions(AGENT, &p);
        assert_eq!(actions.len(), 2);
        let HookAction::Upsert(first) = &actions[0] else { panic!("expected upsert") };
        assert_eq!(first.title, "Write parser");
        assert_eq!(first.status, Some(Status::Done));
        assert_eq!(first.project.as_deref(), Some("proj"));
        assert_eq!(first.external_key.as_deref(), Some("claude-code:s1:todo:Write parser"));
    }

    #[test]
    fn task_create_and_update_share_a_key() {
        let created = payload(json!({
            "session_id": "s1",
            "tool_name": "TaskCreate",
            "tool_input": {"subject": "Refactor", "description": "details"},
            "tool_response": {"task": {"id": "7", "subject": "Refactor"}}
        }));
        let updated = payload(json!({
            "session_id": "s1",
            "tool_name": "TaskUpdate",
            "tool_input": {"taskId": "7", "status": "in_progress"}
        }));
        let created = actions(AGENT, &created);
        let updated = actions(AGENT, &updated);
        let [HookAction::Upsert(new)] = created.as_slice() else { panic!("expected upsert") };
        let [HookAction::Patch { key, patch }] = updated.as_slice() else { panic!("expected patch") };
        assert_eq!(new.external_key.as_deref(), Some(key.as_str()));
        assert_eq!(patch.status, Some(Status::InProgress));
    }

    #[test]
    fn task_id_parsed_from_text_response() {
        assert_eq!(created_task_id(&json!("Task #12 created successfully")), Some("12".into()));
        assert_eq!(created_task_id(&json!({"taskId": 4})), Some("4".into()));
        assert_eq!(created_task_id(&json!("ok")), None);
    }

    #[test]
    fn other_tools_become_activity() {
        let p = payload(json!({
            "session_id": "s1",
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": {"command": "cargo test\necho second line"}
        }));
        assert_eq!(
            actions(AGENT, &p),
            [HookAction::Activity { agent: AGENT.into(), session_id: "s1".into(), message: "Bash: cargo test".into() }]
        );
    }

    #[test]
    fn prompt_submit_creates_in_progress_card() {
        let p = payload(json!({
            "session_id": "s1",
            "cwd": "/x/proj",
            "hook_event_name": "UserPromptSubmit",
            "prompt": "\n  describe what does this code do\nand be brief"
        }));
        let actions = actions(AGENT, &p);
        let [HookAction::CloseCalls { include_background: false, .. }, HookAction::Upsert(task)] = actions.as_slice()
        else {
            panic!("expected close and upsert")
        };
        assert_eq!(task.title, "describe what does this code do");
        assert_eq!(task.status, Some(Status::InProgress));
        assert!(task.external_key.as_deref().unwrap().starts_with(&prompt_key_prefix(AGENT, "s1")));
    }

    #[test]
    fn stop_finishes_prompts_and_other_events_are_ignored() {
        let stop = payload(json!({"hook_event_name": "Stop", "session_id": "s1"}));
        assert_eq!(
            actions(AGENT, &stop),
            [
                HookAction::FinishPrompts { agent: AGENT.into(), session_id: "s1".into() },
                HookAction::CloseCalls { agent: AGENT.into(), session_id: "s1".into(), include_background: false },
            ]
        );
        let other = payload(json!({"hook_event_name": "Notification", "session_id": "s1"}));
        assert_eq!(actions(AGENT, &other), []);
    }

    #[test]
    fn agent_name_scopes_cards_and_keys() {
        let p = payload(json!({
            "session_id": "s1",
            "hook_event_name": "UserPromptSubmit",
            "prompt": "fix the build"
        }));
        let actions = actions("plank", &p);
        let [_, HookAction::Upsert(task)] = actions.as_slice() else { panic!("expected upsert") };
        assert_eq!(task.agent.as_deref(), Some("plank"));
        assert_eq!(task.external_key.as_deref(), Some("plank:s1:prompt:fix the build"));
        let stop = payload(json!({"hook_event_name": "Stop", "session_id": "s1"}));
        assert_eq!(
            super::actions("agy", &stop)[0],
            HookAction::FinishPrompts { agent: "agy".into(), session_id: "s1".into() }
        );
    }

    #[test]
    fn pre_tool_use_opens_a_call_and_post_closes_it() {
        let pre = payload(json!({
            "session_id": "s1", "hook_event_name": "PreToolUse", "tool_name": "Bash",
            "tool_use_id": "toolu_1", "tool_input": {"command": "cargo test --all"}
        }));
        assert_eq!(
            actions(AGENT, &pre),
            [HookAction::CallStarted {
                agent: AGENT.into(),
                session_id: "s1".into(),
                call_id: "toolu_1".into(),
                summary: "Bash: cargo test --all".into(),
            }]
        );
        let post = payload(json!({
            "session_id": "s1", "hook_event_name": "PostToolUse", "tool_name": "Bash",
            "tool_use_id": "toolu_1", "tool_input": {"command": "cargo test --all"}
        }));
        let post = actions(AGENT, &post);
        assert!(matches!(&post[0], HookAction::CallEnded { call_id, background: false, .. } if call_id == "toolu_1"));
        assert!(matches!(&post[1], HookAction::Activity { .. }));
    }

    #[test]
    fn a_background_call_stays_open() {
        let post = payload(json!({
            "session_id": "s1", "hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_use_id": "toolu_1",
            "tool_input": {"command": "cargo test", "run_in_background": true}
        }));
        assert!(matches!(&actions(AGENT, &post)[0], HookAction::CallEnded { background: true, .. }));
    }

    #[test]
    fn calls_without_an_id_are_not_tracked() {
        let pre = payload(json!({"session_id": "s1", "hook_event_name": "PreToolUse", "tool_name": "Bash"}));
        assert_eq!(actions(AGENT, &pre), []);
        let post = payload(json!({"session_id": "s1", "hook_event_name": "PostToolUse", "tool_name": "Bash"}));
        assert!(matches!(actions(AGENT, &post).as_slice(), [HookAction::Activity { .. }]));
    }

    #[test]
    fn a_failed_call_closes_and_is_logged() {
        let failed = payload(json!({
            "session_id": "s1", "hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
            "tool_use_id": "toolu_1", "tool_input": {"command": "cargo test"}
        }));
        let out = actions(AGENT, &failed);
        assert!(matches!(&out[0], HookAction::CallEnded { background: false, .. }));
        assert!(matches!(&out[1], HookAction::Activity { message, .. } if message == "Bash: cargo test (failed)"));
    }

    #[test]
    fn session_end_closes_background_calls() {
        let end = payload(json!({"hook_event_name": "SessionEnd", "session_id": "s1"}));
        assert!(matches!(&actions(AGENT, &end)[1], HookAction::CloseCalls { include_background: true, .. }));
    }
}

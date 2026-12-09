// Rust guideline compliant 2025-10-17
//! Domain types for the Kanban board: tasks, their status, and activity events.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Unique, server-assigned identifier of a task.
pub type TaskId = i64;

/// The column a task lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum Status {
    /// Not started yet (TO-DO column).
    Todo,
    /// Being worked on (IN-PROGRESS column).
    InProgress,
    /// Finished (DONE column).
    Done,
}

impl Status {
    /// Canonical string form, as stored in the database and used in the API.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when a string does not name a known [`Status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseStatusError(String);

impl fmt::Display for ParseStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown status `{}` (expected todo, in_progress or done)", self.0)
    }
}

impl std::error::Error for ParseStatusError {}

impl TryFrom<String> for Status {
    type Error = ParseStatusError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl FromStr for Status {
    type Err = ParseStatusError;

    /// Parses a status leniently: case-insensitive, `-`/`_`/space interchangeable,
    /// and common synonyms (`pending`, `completed`, ...) accepted.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let normalized: String =
            s.trim().chars().filter(|c| !matches!(c, '-' | '_' | ' ')).flat_map(char::to_lowercase).collect();
        match normalized.as_str() {
            "todo" | "pending" | "backlog" | "open" => Ok(Self::Todo),
            "inprogress" | "doing" | "active" | "started" => Ok(Self::InProgress),
            "done" | "completed" | "complete" | "finished" | "closed" => Ok(Self::Done),
            _ => Err(ParseStatusError(s.to_owned())),
        }
    }
}

/// A card on the board.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Task {
    /// Server-assigned identifier.
    pub id: TaskId,
    /// Short, one-line summary.
    pub title: String,
    /// Optional longer free-form description (Markdown is fine, rendered as text).
    pub description: Option<String>,
    /// Current column.
    pub status: Status,
    /// Name of the agent that owns the task, e.g. `claude-code`.
    pub agent: Option<String>,
    /// Agent session the task belongs to, if any.
    pub session_id: Option<String>,
    /// Project or working directory the task relates to.
    pub project: Option<String>,
    /// Caller-chosen idempotency key; posting the same key again updates the task.
    pub external_key: Option<String>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
    /// Time of the last change to the task or its events.
    pub updated_at: DateTime<Utc>,
    /// Message of the most recent timeline event; filled in only when listing tasks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_activity: Option<String>,
    /// Absolute link to the task's detail dashboard (filled in by the API layer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// An entry in a task's activity timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// Server-assigned identifier.
    pub id: i64,
    /// Task the event belongs to.
    pub task_id: TaskId,
    /// Category, e.g. `created`, `status`, `note`, `tool`.
    pub kind: String,
    /// Human-readable message.
    pub message: String,
    /// When the event was recorded.
    pub created_at: DateTime<Utc>,
}

/// A task together with its full timeline, as shown on the detail dashboard.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskDetail {
    /// The task itself.
    #[serde(flatten)]
    pub task: Task,
    /// Timeline, oldest first.
    pub events: Vec<Event>,
}

/// Request body for creating (or upserting) a task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct NewTask {
    /// Short, one-line summary. Required.
    pub title: String,
    /// Optional longer description.
    #[serde(default)]
    pub description: Option<String>,
    /// Initial column; defaults to [`Status::Todo`].
    #[serde(default)]
    pub status: Option<Status>,
    /// Owning agent.
    #[serde(default)]
    pub agent: Option<String>,
    /// Owning agent session.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Related project.
    #[serde(default)]
    pub project: Option<String>,
    /// Idempotency key; if a task with this key exists it is updated instead.
    #[serde(default)]
    pub external_key: Option<String>,
}

/// Request body for partially updating a task. Absent fields are left unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TaskPatch {
    /// New title.
    #[serde(default)]
    pub title: Option<String>,
    /// New description.
    #[serde(default)]
    pub description: Option<String>,
    /// New column.
    #[serde(default)]
    pub status: Option<Status>,
    /// New owning agent.
    #[serde(default)]
    pub agent: Option<String>,
    /// Optional note recorded on the timeline alongside the change.
    #[serde(default)]
    pub note: Option<String>,
}

/// Request body for appending an event to a task's timeline.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NewEvent {
    /// Human-readable message.
    pub message: String,
    /// Category; defaults to `note`.
    #[serde(default)]
    pub kind: Option<String>,
}

/// Request body for deleting several tasks at once.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeleteTasks {
    /// Tasks to delete; unknown ids are ignored.
    pub ids: Vec<TaskId>,
}

/// Filters for listing tasks. Absent fields match everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TaskFilter {
    /// Only tasks in this column.
    #[serde(default)]
    pub status: Option<Status>,
    /// Only tasks for this project.
    #[serde(default)]
    pub project: Option<String>,
    /// Only tasks owned by this agent.
    #[serde(default)]
    pub agent: Option<String>,
    /// Only tasks from this session.
    #[serde(default)]
    pub session_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_parses_leniently() {
        assert_eq!("TO-DO".parse(), Ok(Status::Todo));
        assert_eq!("pending".parse(), Ok(Status::Todo));
        assert_eq!("In Progress".parse(), Ok(Status::InProgress));
        assert_eq!("IN-PROGRESS".parse(), Ok(Status::InProgress));
        assert_eq!("completed".parse(), Ok(Status::Done));
        assert!("bogus".parse::<Status>().is_err());
    }

    #[test]
    fn status_serde_round_trip() {
        for status in [Status::Todo, Status::InProgress, Status::Done] {
            let json = serde_json::to_string(&status).unwrap();
            assert_eq!(json, format!("\"{status}\""));
            assert_eq!(serde_json::from_str::<Status>(&json).unwrap(), status);
        }
        assert_eq!(serde_json::from_str::<Status>("\"completed\"").unwrap(), Status::Done);
        assert_eq!(serde_json::from_str::<Status>("\"IN-PROGRESS\"").unwrap(), Status::InProgress);
    }
}

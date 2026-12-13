---
name: stripboard
description: Track work on the shared Stripboard (TO-DO / IN-PROGRESS / DONE). Use when starting, progressing, or finishing a unit of work the user should be able to follow, when asked to add/move/update a task or card, or when asked what is on the board.
---

# Stripboard

A Stripboard server runs at `${STRIPBOARD_URL:-http://127.0.0.1:7878}`. Every task has a
detail dashboard at `<url>/tasks/<id>`; responses include it as `url`. Share that
link with the user when you create or finish a task.

Columns (`status`): `todo`, `in_progress`, `done` (synonyms like `pending`,
`completed`, `IN-PROGRESS` are accepted).

## Workflow

1. **Starting work**: create a task (or several for a plan) in `todo`, then
   move the one you are working on to `in_progress`.
2. **While working**: add notes for meaningful milestones, decisions, or blockers.
   Keep them short; they form the task's timeline.
3. **Finishing**: move to `done` with a `note` summarizing the outcome.

Use `external_key` to make creation idempotent: posting again with the same key
updates the existing task instead of creating a duplicate. A good key is
`<agent>:<session or repo>:<slug>`.

The OpenCode plugin (`integrations/opencode/plugin`) already reports prompts,
tool calls and turn ends to the board as agent `opencode`, so cards may appear
without you creating them. Do not duplicate those; add notes to the existing
card, or create cards for work the plugin cannot see.

## API (JSON over HTTP)

```bash
K=${STRIPBOARD_URL:-http://127.0.0.1:7878}

# Create (201) or upsert by external_key (200)
curl -s -X POST $K/api/tasks -H 'content-type: application/json' -d '{
  "title": "Add retry to HTTP client",
  "description": "Longer context, acceptance criteria, links…",
  "status": "todo",
  "agent": "opencode",
  "project": "my-repo",
  "external_key": "opencode:my-repo:http-retry"
}'

# Move / edit (any subset of title, description, status, agent, note)
curl -s -X PATCH $K/api/tasks/12 -H 'content-type: application/json' \
  -d '{"status": "in_progress", "note": "Starting with the backoff policy"}'

# Add a timeline note (kind defaults to "note")
curl -s -X POST $K/api/tasks/12/events -H 'content-type: application/json' \
  -d '{"message": "Tests green; opening PR"}'

# List (filters: status, project, agent, session_id) and inspect
curl -s "$K/api/tasks?status=in_progress&project=my-repo"
curl -s $K/api/tasks/12          # task + full timeline

# Delete
curl -s -X DELETE $K/api/tasks/12
```

Errors come back as `{"error": "..."}` with a 4xx status. If the server is not
reachable, tell the user once and continue the actual work; the board is
tracking, not a blocker.

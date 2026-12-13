<img src="assets/logo.svg" alt="" width="64">

# Stripboard

Stripboard is a small Rust server hosting a Kanban board (TO-DO / IN-PROGRESS / DONE) that AI
agents update through HTTP, hooks, and skills. Every task links to its own detail
dashboard with description, metadata, and an activity timeline.

**Instructions for your agent on how to install it:** tell your agent to *"install Stripboard by following [INSTALL.md](INSTALL.md)"*.

Prebuilt binaries for macOS, Linux, and Windows (x86_64 and ARM64) are attached to each
[release](../../releases).

## Run

```bash
cargo run --release -- --addr 127.0.0.1:7878 --db stripboard.db
# open http://127.0.0.1:7878
```

| Flag           | Env                 | Default              |
|----------------|---------------------|----------------------|
| `--addr`       | `STRIPBOARD_ADDR`       | `127.0.0.1:7878`     |
| `--db`         | `STRIPBOARD_DB`         | `stripboard.db` (SQLite) |
| `--public-url` | `STRIPBOARD_PUBLIC_URL` | `http://<addr>`      |
| `--stale-after` | `STRIPBOARD_STALE_AFTER` | `30` (minutes; `0` disables) |
| `--max-call`   | `STRIPBOARD_MAX_CALL`     | `120` (minutes; `0` disables) |

`--public-url` sets the prefix of the `url` field returned for each task, so set it
when the board sits behind a proxy or is shared over the network.

`--stale-after` drives the watchdog. Once a minute it releases in-progress cards
written by hooks whose session has been silent for that many minutes: prompt cards
move to DONE, todo and task cards go back to TO-DO, and each gets a timeline note.
Every tool call refreshes a session's cards, so silence means the session ended
without a `Stop` (a killed process, a headless `claude -p` run). A session with a
tool call still open is not silent, since a long command sends nothing until it
returns; `--max-call` caps how long one open call counts. Cards created through
the API are never touched.

## Web UI

* `/` is the board. It updates live over server-sent events, can be filtered by
  project and agent, and accepts drag-and-drop between columns. In-progress cards
  show the agent's latest action. Finished cards can be removed one at a time, or
  all at once with **Clear all** on the DONE column; both can be undone for six
  seconds (Undo button, or ⌘/Ctrl+Z).
* `/tasks/{id}` is the task dashboard: status buttons, description, details
  (agent, project, session, key), the activity timeline, and a note box.

## API

| Method   | Path                     | Purpose                                                               |
|----------|--------------------------|-----------------------------------------------------------------------|
| `POST`   | `/api/tasks`             | Create; upsert if `external_key` already exists (201 / 200)           |
| `GET`    | `/api/tasks`             | List; filters `status`, `project`, `agent`, `session_id`              |
| `GET`    | `/api/tasks/{id}`        | Task with its full timeline                                           |
| `PATCH`  | `/api/tasks/{id}`        | Change `title`, `description`, `status`, `agent`; optional `note`     |
| `DELETE` | `/api/tasks/{id}`        | Delete the task and its timeline                                      |
| `POST`   | `/api/tasks/delete`      | Delete several tasks: `{"ids": [1, 2]}` → `{"deleted": n}`            |
| `POST`   | `/api/tasks/{id}/events` | Append `{message, kind?}` to the timeline                             |
| `POST`   | `/api/hooks/{agent}`     | Takes a raw Claude Code-style hook payload; `{agent}` labels the cards |
| `GET`    | `/api/stream`            | SSE stream that emits `changed` on every mutation                     |

The status field accepts `todo`, `in_progress`, and `done`, plus lenient synonyms
(`pending`, `IN-PROGRESS`, `completed`, …). Errors come back as `{"error": "..."}`.

```bash
curl -s -X POST localhost:7878/api/tasks -H 'content-type: application/json' \
  -d '{"title":"Add retry","agent":"codex","project":"api","external_key":"codex:api:retry"}'
curl -s -X PATCH localhost:7878/api/tasks/1 -H 'content-type: application/json' \
  -d '{"status":"done","note":"Merged in #42"}'
```

## Claude Code integration

**Hook (automatic tracking).** Merge `integrations/claude-code/settings.json` into
`~/.claude/settings.json` (or a project's `.claude/settings.json`). It forwards
`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop` and
`SessionEnd` payloads to the server. The hooks run
asynchronously with a 2 s timeout and ignore failures, so they never block the agent.

* Every prompt becomes an IN-PROGRESS card that moves to DONE when Claude stops
  responding or the session ends. Sessions that vanish without either are
  cleaned up by the watchdog (see `--stale-after`).
* A session inside a tool call is busy, not silent. `PreToolUse` opens a record of
  the call and `PostToolUse` closes it, matched by `tool_use_id`, and the watchdog
  leaves a session with an open call alone, so a 40-minute test run keeps its cards.
  A `run_in_background` call stays open until the session ends. `--max-call`
  (default 120 minutes) bounds how long one open call protects a session, so a
  session killed mid-call is still cleaned up.
* `TodoWrite` todos and `TaskCreate`/`TaskUpdate` tasks become cards, keyed per
  session, so updates move cards between columns instead of duplicating them.
* Every other tool call (`Bash: cargo test`, `Edit: src/lib.rs`, …) is appended
  to the timeline of the session's in-progress cards, so the dashboard shows
  what the agent actually did.
* Each hook call is logged (`hook received event=… applied=…`), which helps when
  checking whether hooks reach the server.

**Skill (deliberate tracking).** Copy `integrations/claude-code/skills/stripboard` to
`~/.claude/skills/`. It teaches the agent the API and when to create, move, and
annotate tasks, and to share each task's dashboard link.

**Other agents with Claude Code-style hooks.** The last segment of the hook URL is the
agent name recorded on the cards, so an agent whose hooks send the same payload shape
can post to `/api/hooks/plank`, `/api/hooks/agy`, and so on. Prompt cards, activity,
and the Stop transition are scoped to that agent, so two agents never move each
other's cards even when they report the same session id.

Other agents (Codex, Cursor, scripts, CI) can use the same `curl` calls. The API
needs nothing specific to Claude Code.

## OpenCode integration

**Plugin and skill.** [integrations/opencode/README.md](integrations/opencode/README.md)
installs both globally under `~/.config/opencode`. The plugin forwards prompts,
tool calls and execution ends to `/api/hooks/opencode`, so every session appears
as agent `opencode`: prompts become IN-PROGRESS cards, `todowrite` todos become
cards that move between columns, other tools append to the timeline, and the
session's prompt cards move to DONE when a run finishes. The skill teaches the
agent when and how to use the board directly.

## Development

```bash
cargo test
cargo clippy --all-targets -- -W clippy::pedantic
```

Layout: `src/model.rs` (types), `src/store.rs` (SQLite), `src/hooks.rs` (maps hook
payloads to board actions), `src/api.rs` (routes), `assets/` (UI, embedded in the
binary at compile time). Product and design context for UI work live in
`PRODUCT.md`, `DESIGN.md`, and `.impeccable/`.

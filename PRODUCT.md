# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
A developer running one or more AI coding agents (Claude Code, Codex, scripts, CI) on their own machine. The board sits open on a side monitor while the agents work; the developer glances at it between other tasks to see what is queued, what is moving, and what just finished, and occasionally opens a task to read its timeline or leave a note.

## Product Purpose
Stripboard makes agent work visible. Agents create and move cards through a small HTTP API and Claude Code hooks; the board shows them live in three columns (TO-DO, IN-PROGRESS, DONE), and every task has a dashboard with its description, metadata, and an activity timeline of what the agent actually did. Success: a glance answers "what are my agents doing right now?" without reading anything.

## Positioning
The cards are written by agents, not people. Activity arrives on its own (tool calls appended to in-progress cards, todos syncing from TodoWrite), so the board is closer to a live readout of agent work than a planning tool someone maintains.

## Operating Context
- Local server (`cargo run`), board at `/`, task dashboards at `/tasks/{id}`; updates arrive over server-sent events.
- Typical load is dozens of cards (20–100) at once, often bursts from a single TodoWrite.
- Filters by project and agent; drag-and-drop between columns; notes and status changes from the dashboard.
- DONE accumulates; the user clears completed work from the board (per card, or all visible DONE cards at once, with a short undo window instead of a confirm dialog).

## Capabilities and Constraints
- UI is plain HTML/CSS/JS embedded in the Rust binary at compile time (`assets/`); no build step, no external network dependencies.
- Statuses: `todo`, `in_progress`, `done`. Event kinds: `created`, `status`, `note`, `tool`.
- Deletion is permanent server-side (`DELETE /api/tasks/{id}`, `POST /api/tasks/delete`); undo is client-side by delaying the request.

## Brand Commitments
Name: "Stripboard" (renamed from "Agent Kanban"; binary, crate, env vars `STRIPBOARD_*`, and the Claude Code skill all carry it). Logo: `assets/logo.svg`, three ruled strips with the middle one cocked in amber.

## Evidence on Hand
No screenshots, testimonials, or usage data. Demo content must be labeled synthetic.

## Product Principles
1. Glanceable first: state is readable from across the desk, before any text is read.
2. Live without noise: change is visible, but nothing flashes or demands attention unless it matters.
3. Density without clutter: dozens of cards stay scannable.
4. Agents write, humans steer: the UI makes reading activity effortless and keeps human actions (move, note, delete) quick and reversible.

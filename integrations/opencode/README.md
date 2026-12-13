# OpenCode integration (instructions for an AI agent)

You are connecting OpenCode to StripBoard: a global plugin that reports what
every session does, and a global skill that teaches the agent the board API.
Follow the steps in order, run each command yourself, and stop to ask the user
only where a step says so.

The client is [OpenCode](https://opencode.ai) 2.x (the V2 plugin API). Ask for
the StripBoard base URL first — this procedure calls it `$BOARD`
(e.g. `http://magni.local:7878`) — and confirm it answers:

```sh
curl -sf "$BOARD/healthz"   # prints ok
```

## What it installs

| File | Installs to | Purpose |
|------|-------------|---------|
| `plugin/` | `$CFG/plugins/stripboard/` | Forwards prompts, tool calls and turn ends to `POST $BOARD/api/hooks/opencode` |
| `skills/stripboard/` | `$CFG/skills/stripboard/` | Teaches the agent the board API and when to use it |

`$CFG` is `${XDG_CONFIG_HOME:-$HOME/.config}/opencode` — OpenCode's global config
directory. Nothing here is project-specific: install it once and every session
in every repository is tracked.

## 1. Copy the files

```sh
CFG="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
mkdir -p "$CFG/plugins" "$CFG/skills"
rm -rf "$CFG/plugins/stripboard" "$CFG/skills/stripboard"
cp -R integrations/opencode/plugin "$CFG/plugins/stripboard"
cp -R integrations/opencode/skills/stripboard "$CFG/skills/stripboard"
```

Point the installed skill at the real board. `sed -i.bak` works on both macOS and
Linux:

```sh
BOARD=http://magni.local:7878
sed -i.bak "s|http://127.0.0.1:7878|$BOARD|g" "$CFG/skills/stripboard/SKILL.md"
rm "$CFG/skills/stripboard/SKILL.md.bak"
```

## 2. Register the plugin

Merge this entry into the `plugins` array of `$CFG/opencode.json(c)` — keep every
existing entry, append the object:

```jsonc
{
  "package": "./plugins/stripboard",
  "options": { "url": "http://magni.local:7878", "agent": "opencode" }
}
```

`url` is where the plugin sends traffic and `agent` is the name written on the
cards (the last segment of the hook URL). Omit `url` to fall back to
`STRIPBOARD_URL`, then to `http://127.0.0.1:7878`.

OpenCode watches its config and reloads plugins on save, so no restart is needed
after editing `opencode.json(c)`. If you exported `STRIPBOARD_URL` instead of
using the option, restart the shared service so it sees the new environment:
`opencode service restart`.

## 3. Verify

```sh
opencode api get /api/skill | grep -o stripboard     # skill discovered
opencode run "say hello"                              # one short session
curl -s "$BOARD/api/tasks?agent=opencode"             # prompt card, DONE after idle
```

The card should appear immediately (IN-PROGRESS) and move to DONE when the
session goes idle. The server logs each one as
`hook received event=… applied=…`, which is the fastest way to tell whether the
plugin reached it.

If the plugin fails to load, check `~/.local/share/opencode/log/opencode.log`
(`role=server`) for a stack trace. A missing `@opencode/plugin` module in the
config directory is fixed by `bun add @opencode/plugin` (or `npm i`) there.

## What appears on the board

Every card the plugin creates carries `agent` (default `opencode`) and the
session id, so parallel sessions never collide.

| OpenCode | Board |
|----------|-------|
| Prompt admitted | An IN-PROGRESS card titled with the prompt's first line |
| `todowrite` tool | One card per todo, keyed by session and content, moved between columns as the list changes |
| Any other tool | A one-line entry in the timeline of the session's in-progress cards (`shell: cargo test`, `read: src/main.rs`) |
| Execution succeeds, fails or is interrupted | The session's prompt cards move to DONE |
| Session deleted | Same, for sessions that end without an execution event |

Execution ends are observed through `session.execution.*`. `session.idle` is
subscribed too, but `opencode run` never emits it, so it cannot be the only
signal.

## Limits

- Execution events also fire for subagent child sessions; those cards are keyed by
  session, so the extra `Stop` calls are no-ops.
- OpenCode's todo `cancelled` status has no column on the board, so cancelled
  todos are dropped instead of reappearing as TO-DO.
- Todo cards are keyed by session and content, so completing a todo moves its
  card within a session. A new session that repeats the same todo creates a new
  card rather than reopening the old one.
- The board's watchdog (`STRIPBOARD_STALE_AFTER`, 30 minutes by default) releases
  in-progress cards whose session has been silent that long. A session that
  thinks for longer than that without a tool call can have its card released
  early; raise the value on the server if that happens.
- Cards created by the plugin are never deleted by the watchdog, and the board
  has no authentication: anyone who can reach the URL can edit it.

## Update and uninstall

Update by re-running step 1 and repeating the `sed` (the `cp -R` overwrites the
installed copy). Uninstall with:

```sh
rm -rf "$CFG/plugins/stripboard" "$CFG/skills/stripboard"
```

and remove the plugin's entry from the `plugins` array.

## Tests

The payload mapping is pure and tested without the OpenCode runtime:

```sh
bun test integrations/opencode/plugin
```

// OpenCode server plugin: stripboard
//
// Forwards what an OpenCode session does to a StripBoard server, using the same
// payload shape Claude Code hooks send to `POST /api/hooks/{agent}`:
//
//   prompt admitted   -> UserPromptSubmit  (an IN-PROGRESS card)
//   tool executed     -> PostToolUse       (todowrite becomes cards, others a timeline entry)
//   execution ends    -> Stop              (the session's prompt cards move to DONE)
//   session deleted   -> SessionEnd
//
// Execution ends are observed as `session.execution.*` events: `opencode run`
// never emits `session.idle`, and the interactive client may emit both, where
// the duplicate Stop is a no-op on the board.
//
// Every request is fire and forget with a short timeout: the board is tracking,
// never a blocker for the agent.
import { Plugin } from "@opencode/plugin"

import { toolFields } from "./mapping.ts"

/** Board used when neither the `url` option nor `STRIPBOARD_URL` is set. */
const DEFAULT_URL = "http://127.0.0.1:7878"

/** Options accepted from the `plugins` entry in opencode.json(c). */
interface Options {
  /** Base URL of the StripBoard server, e.g. `http://magni.local:7878`. */
  url?: string
  /** Agent name recorded on the cards; the last segment of the hook URL. */
  agent?: string
}

export default Plugin.define({
  id: "stripboard",
  async setup(ctx) {
    const options = ctx.options as Options
    const url = options.url ?? process.env.STRIPBOARD_URL ?? DEFAULT_URL
    const agent = options.agent ?? "opencode"
    const cwd = ctx.location.directory

    const send = (payload: Record<string, unknown>) =>
      void fetch(`${url}/api/hooks/${agent}`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ cwd, ...payload }),
        signal: AbortSignal.timeout(2000),
      }).catch(() => {})

    await ctx.session.hook("prompt", (event) =>
      send({ hook_event_name: "UserPromptSubmit", session_id: event.sessionID, prompt: event.prompt.text }),
    )

    await ctx.tool.hook("execute.after", (event) =>
      send({ hook_event_name: "PostToolUse", session_id: event.sessionID, ...toolFields(event.tool, event.input) }),
    )

    const controller = new AbortController()
    void (async () => {
      for await (const event of ctx.event.subscribe({
        types: [
          "session.execution.succeeded",
          "session.execution.failed",
          "session.execution.interrupted",
          "session.idle",
          "session.deleted",
        ],
        signal: controller.signal,
      })) {
        const hook = event.type === "session.deleted" ? "SessionEnd" : "Stop"
        send({ hook_event_name: hook, session_id: event.data.sessionID })
      }
    })().catch(() => {})
    return () => controller.abort()
  },
})

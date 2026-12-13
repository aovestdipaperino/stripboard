import { strict as assert } from "node:assert"
import { test } from "node:test"

import { toolFields } from "./mapping.ts"

test("todowrite becomes a TodoWrite payload and cancels are dropped", () => {
  const fields = toolFields("todowrite", {
    todos: [
      { content: "Write parser", status: "completed" },
      { content: "Drop this", status: "cancelled" },
    ],
  })
  assert.equal(fields.tool_name, "TodoWrite")
  assert.deepEqual(fields.tool_input, { todos: [{ content: "Write parser", status: "completed" }] })
})

test("path is mirrored to file_path so the board can summarize the call", () => {
  const fields = toolFields("read", { path: "/repo/src/main.rs" })
  assert.equal(fields.tool_name, "read")
  assert.deepEqual(fields.tool_input, { path: "/repo/src/main.rs", file_path: "/repo/src/main.rs" })
})

test("other tools pass through unchanged", () => {
  const input = { command: "cargo test" }
  assert.deepEqual(toolFields("bash", input), { tool_name: "bash", tool_input: input })
})

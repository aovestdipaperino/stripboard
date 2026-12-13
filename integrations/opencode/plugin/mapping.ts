// Translation from OpenCode tool calls to the payload fields `src/hooks.rs` reads.
// Kept free of OpenCode imports so it can be tested without the plugin runtime.

/** Payload fields the board matches on. */
export interface ToolFields {
  tool_name: string
  tool_input: unknown
}

/** One todo as OpenCode's `todowrite` tool reports it. */
interface Todo {
  content?: string
  status?: string
}

/**
 * Maps an OpenCode tool call to the `tool_name` and `tool_input` fields of a
 * `PostToolUse` payload. The board special-cases `TodoWrite`; everything else
 * becomes a timeline entry, summarized from `command`, `file_path`, `pattern`,
 * `url`, `query`, `description` or `prompt`.
 */
// eslint-disable-next-line @typescript-eslint/no-explicit-any -- tool input is model-generated JSON
export function toolFields(tool: string, input: any): ToolFields {
  if (tool === "todowrite") {
    // The board has no cancelled column, and an unknown status would land the
    // card in TO-DO: drop cancelled todos instead of resurrecting them.
    const todos: Todo[] = (input?.todos ?? []).filter((todo: Todo) => todo?.status !== "cancelled")
    return { tool_name: "TodoWrite", tool_input: { todos } }
  }
  // The board summarizes on `file_path`; OpenCode tools report `path`.
  const path = input?.path ?? input?.filePath
  if (typeof path === "string") input = { ...input, file_path: path }
  return { tool_name: tool, tool_input: input }
}

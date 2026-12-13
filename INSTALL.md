# Installing Stripboard (instructions for an AI agent)

You are installing Stripboard for your user: a local server that shows their agents' work
as a live board. Follow these steps in order, run each command yourself, and stop to ask
the user only where a step says so. Report the board URL when you are done.

The repository is `aovestdipaperino/stripboard`. It is private, so downloads go through
the GitHub CLI: check `gh auth status` first, and if it fails, ask the user to run
`gh auth login`.

## 1. Get the binary

Pick the archive for this machine:

| OS / CPU              | Archive suffix                       |
|-----------------------|--------------------------------------|
| macOS, Apple Silicon  | `aarch64-apple-darwin.tar.gz`        |
| macOS, Intel          | `x86_64-apple-darwin.tar.gz`         |
| Linux, x86_64         | `x86_64-unknown-linux-gnu.tar.gz`    |
| Linux, ARM64          | `aarch64-unknown-linux-gnu.tar.gz`   |
| Windows, x86_64       | `x86_64-pc-windows-msvc.zip`         |
| Windows, ARM64        | `aarch64-pc-windows-msvc.zip`        |

macOS / Linux:

```bash
SUFFIX=aarch64-apple-darwin.tar.gz   # from the table
DIR=$(mktemp -d)
gh release download --repo aovestdipaperino/stripboard --pattern "*$SUFFIX" --dir "$DIR"
tar xzf "$DIR"/*.tar.gz -C "$DIR"
mkdir -p ~/.local/bin && cp "$DIR"/stripboard-*/stripboard ~/.local/bin/
~/.local/bin/stripboard --version
```

Windows (PowerShell):

```powershell
$Suffix = "x86_64-pc-windows-msvc.zip"
$Dir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP "stripboard")
gh release download --repo aovestdipaperino/stripboard --pattern "*$Suffix" --dir $Dir
Expand-Archive "$Dir\*.zip" -DestinationPath $Dir
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Programs\stripboard" | Out-Null
Copy-Item "$Dir\stripboard-*\stripboard.exe" "$env:LOCALAPPDATA\Programs\stripboard\"
```

No release for this platform, or `gh` unavailable but Rust is installed? Build from source:
`cargo install --git https://github.com/aovestdipaperino/stripboard --locked`.

## 2. Start the server

```bash
stripboard --addr 127.0.0.1:7878 --db ~/.local/share/stripboard/stripboard.db
```

Create the database directory first. The server must keep running: start it in the
background, or ask the user whether they want it registered as a login service
(launchd on macOS, a systemd user unit on Linux, a scheduled task on Windows). Do not
register a service without asking. Verify with `curl -s http://127.0.0.1:7878/healthz`
(prints `ok`).

## 3. Connect Claude Code (if the user runs it)

1. **Hooks:** merge the `hooks` object from `integrations/claude-code/settings.json` (inside
   the archive) into `~/.claude/settings.json`. Merge, don't overwrite: keep every existing
   key and hook. Show the user the diff before writing.
2. **Skill:** copy `integrations/claude-code/skills/stripboard` to `~/.claude/skills/`.
3. If the server is not on `http://127.0.0.1:7878`, set `STRIPBOARD_URL` in the
   environment Claude Code runs in.

## 3b. Connect OpenCode (if the user runs it)

Follow `integrations/opencode/README.md`. It installs a global plugin that reports
prompts, tool calls and turn ends to `/api/hooks/opencode`, and a global skill that
teaches the agent the board API.

Other agents need no setup: they use the HTTP API described in the README.

## 4. Finish

Open `http://127.0.0.1:7878` for the user, and tell them where the binary, the database,
and any config changes are.

# Local agent runtimes

On the Mac, Kordi runs agent turns on an agent CLI installed on the Mac. The Mac app bundles no runtime of its own. Other desktop builds and the cloud runner keep Kordi's built-in OMP worker.

## Runtimes

| Runtime | How Kordi drives it | Model list in the composer |
|---|---|---|
| Claude Code | `claude -p --input-format stream-json --output-format stream-json` | Yes, from its `initialize` reply |
| Codex | `codex app-server` (JSON-RPC) | Yes, from `model/list` |
| OMP | `omp acp` (Agent Client Protocol) | No |
| Gemini CLI | `gemini --acp` | No |
| OpenCode and the Claude Code and Codex ACP adapters | Agent Client Protocol | No |

Each CLI uses its own sign-in, model, configuration and usage limits. Kordi's own tools reach it through a per-turn MCP server on loopback that requires a random bearer token. `agent_runtime_commands` in the global settings sets the command for a CLI outside the searched folders.

## Choosing a runtime

`auto` (the default) uses the first ready CLI: Claude Code, then Codex, then OMP, Gemini CLI and OpenCode. A chat can choose its own runtime and model in the composer.

In the Mac app, a turn that no CLI can take is not answered. The chat says why: no CLI is ready, or the chosen CLI is missing or signed out. Settings › Agent runtime and the composer show each CLI's official install command and install page:

- Claude Code: `curl -fsSL https://claude.ai/install.sh | bash` ([setup](https://code.claude.com/docs/en/setup)), then `claude` to sign in.
- Codex: `npm install -g @openai/codex` ([install](https://github.com/openai/codex)), then `codex` to sign in.

The list lives in `INSTALL_OPTIONS` in `agent/crates/cli/src/local_runtimes/selection.rs`.

## Requests from other people and read-only agents

A request from another person in a shared chat, and a read-only background agent, run on Claude Code with only Kordi's tools:

- `--tools ""` turns off Claude Code's own tools;
- `--strict-mcp-config` with only Kordi's MCP server leaves out the owner's other MCP servers;
- Kordi denies every permission question for anything other than its own tools, which keep their own policy checks.

Codex and ACP agents have no way to turn off their own shell and file tools, so they refuse these turns, and the chat says so. Kordi never widens such a turn's access.

## Browser and computer control

The Mac app no longer starts Kordi's OMP worker, so OMP's computer and browser preludes, which the worker turned on for owner turns, are gone. What remains:

| Runtime | Browser and computer control |
|---|---|
| Every runtime (owner turns) | Kordi's `local_app` (JavaScript for Automation in running Mac apps, including Safari and Chrome scripting) and `browser_fetch` (a fresh headless browser), over Kordi's MCP server |
| Claude Code | Claude in Chrome, which Claude Code turns on with `--chrome` or `/chrome`. Kordi does not pass `--chrome`. |
| Codex | No browser or computer control of its own beyond web search; MCP servers from the user's Codex configuration still load |
| OMP | The tools `omp acp` offers; Kordi does not turn on the computer and browser preludes |
| Gemini CLI, OpenCode | Their own web tools; no computer control |

Restricted turns (above) get none of these beyond the Kordi tools their policy allows.

## Building

`kordi-cli` has a default-on `omp-worker` feature for the built-in runtime. `kordi-desktop` on macOS and the Mac `kordi` sidecar build without it; `app/desktop/scripts/prepare-sidecars.mjs` builds no OMP sidecar for the Mac. The cloud runner does not use `kordi-cli`'s worker code; it runs OMP through `kordi-omp-runtime`.

# Learn & Play

An open-source groovebox that teaches music production. Rust core, TypeScript UI, GPL-3.0.

## Run it

```
cd web
pnpm install
pnpm dev          # the app at http://localhost:5173
```

Checks:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cd web && pnpm generate && pnpm typecheck && pnpm lint && pnpm test && pnpm build && pnpm e2e
```

## An agent beside you

An agent that speaks MCP (any MCP client) can work on the song you have open: it reads the song, edits it through the same checks as your own edits, and points the screen at what it is talking about. You see and hear every change, one undo takes back everything it did in a turn, and it has to ask you before it deletes or exports anything.

The agent reaches the app through a small bridge that runs on your machine. Give your MCP client this command, run from the repository root, over stdio: `node web/agent/main.ts` (`pnpm --silent agent` inside `web/` does the same; plain `pnpm agent` prints a banner that an MCP client cannot read).

Then:

1. Open the app from this machine (`pnpm dev` or `pnpm preview`). The link is offered only when the app is served from `localhost`.
2. Ask the agent for its status. It answers with a pairing code, which the bridge also prints to its stderr.
3. In the app, press **Agent** and enter the code. It works once, and nothing is remembered when the page reloads.

Settings of the bridge, as environment variables: `LP_AGENT_PORT` fixes its port (otherwise the system picks one, and the code carries it); `LP_AGENT_ORIGINS` is a comma-separated list of further page origins it accepts beside the dev (5173) and preview (4173) servers of this machine.

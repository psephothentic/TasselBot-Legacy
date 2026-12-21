# TasselBot

TasselBot is an independently engineered native AI teammate application under active development. Its product organization and teammate workflows take GrokBot as the primary public reference. TasselBot will use original branding, interface design, code and services. The initial implementation establishes a native macOS shell and a portable Rust runtime with durable local state.

## Repository structure

```text
crates/
  protocol/          Versioned JSON request and response contracts
  runtime/           SQLite state owner, runtime service and execution contracts
  cli/               Protocol test client (`tasselbotctl`)
desktop/macos/       SwiftUI application source and Swift Package project
docs/decisions/      Implementation decisions and tradeoffs
research/            Merged product and autonomous-agent research package
infrastructure/      Existing REA/Ghidra setup and documentation
scripts/             Native development packaging helpers
```

## Prerequisites

- Rust and Cargo 1.85 or newer. The SQLite library is built from the bundled `rusqlite` source; a C compiler and `make` are needed when the crate is not already cached.
- Linux or macOS for the portable runtime and Unix-socket test client.
- macOS 13 or newer and Xcode Command Line Tools with Swift 5.9 or newer for the native SwiftUI package and `.app` packaging script.

Build the portable workspace:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

## Start the runtime

In one terminal, start the local service with a private database and socket directory:

```sh
cargo run -p tasselbot-runtime -- \
  --data-dir /tmp/tasselbot-dev \
  --socket-path /tmp/tasselbot-dev/run/runtime.sock
```

The runtime creates `state.sqlite3`, versioned state, a random IPC authentication token, a permit-signing key and a controlled artifacts directory. On Unix, runtime directories are restricted to the current user (`0700`), and socket and secret files are restricted to the current user (`0600`). Set `TASSELBOT_DATA_DIR` or pass explicit paths to use another local data directory.

## Exercise the runtime with the test client

Use a second terminal with the same paths:

```sh
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev \
  --socket-path /tmp/tasselbot-dev/run/runtime.sock health
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev \
  --socket-path /tmp/tasselbot-dev/run/runtime.sock protocol-version
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev \
  --socket-path /tmp/tasselbot-dev/run/runtime.sock create \
  "Write a local marker" --success "A marker artifact exists"
```

The create response includes the durable `run.id`. Use that ID in the following commands:

```sh
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev start RUN_ID
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev grant-demo RUN_ID
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev demo-write RUN_ID \
  "TasselBot execution evidence" --step-id marker --call-id marker-1
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev pause RUN_ID
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev resume RUN_ID
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev complete RUN_ID
cargo run -p tasselbot-cli -- --data-dir /tmp/tasselbot-dev events RUN_ID
```

All client commands use the same data directory and derive the default socket from it. To test crash recovery, start a run, pause it, terminate the runtime process, start it again with the same paths, then retrieve and resume the run. `tasselbotctl shutdown` requests a graceful service shutdown; runs without explicit background authorization are checkpointed and paused.

## Automated tests

`cargo test --workspace` covers wire serialization and lifecycle rules, database migration and persistence, worker fencing, dispatch permit consumption and duplicate prevention, unknown-effect handling, malformed and unsupported IPC requests, and a process-level IPC workflow across an abrupt runtime restart. The end-to-end tests use only the controlled local marker provider; no external model or provider is involved.

`cargo clippy --workspace --all-targets -- -D warnings` checks all Rust targets. `cargo fmt --all -- --check` verifies formatting.

## Native macOS application

The SwiftUI client is in `desktop/macos`. It displays connection state, durable objectives, run controls and recorded activity from the runtime. Launch the runtime separately using its bundled path or a development build, then open the packaged app. Closing the last window leaves the desktop application open. Quitting the desktop app and shutting down the independently launched runtime are distinct operations.

On a Mac with Xcode Command Line Tools:

```sh
swift build --package-path desktop/macos
./scripts/package-macos.sh
open dist/TasselBot.app
```

The packaging script creates an unsigned development bundle with the desktop executable, runtime and CLI. It does not install a LaunchAgent, sign or notarize the application. Native compilation, Keychain integration, window lifecycle behavior, local socket permissions, sleep/shutdown handling and code signing have not been verified in this Linux environment.

## Implemented foundation

- Standalone Rust runtime with versioned Unix-domain IPC and authenticated local requests.
- SQLite schema version 1 with transactional objective, run, event, checkpoint, lease and dispatch records.
- Objective creation and retrieval, run lifecycle controls, event retrieval, restart recovery and typed errors.
- Scoped capability grants and approvals, signed single-use dispatch permits, worker fencing, duplicate-call protection and persisted unknown outcomes.
- A bounded marker-artifact provider with no shell, arbitrary host path or network access.
- Typed execution-provider and asynchronous model-provider contracts; no model is wired in yet.
- A SwiftUI client shell connected to actual runtime state.

## Known limitations

This slice is not yet the full autonomous agent. It does not provide model orchestration, planning, general computer use, connectors, MCP, long-term memory, reusable skills, multi-agent collaboration, recurring schedules or a background task scheduler. The demo provider is intentionally narrow. Event retrieval is request based rather than a streaming subscription. The runtime's global background setting is durable policy state; this foundation does not keep the runtime alive through application quit, computer sleep or shutdown.

Provider/model credentials and Keychain-backed credential management are deferred until a real provider is added. The Rust runtime is portable, but this implementation currently uses Unix-domain sockets and has no Windows transport.

## Research and infrastructure

- [GrokBot product research](research/grokbot/README.md)
- [Autonomous-agent research](research/autonomous-agents/README.md)
- [TasselBot product and architecture specifications](research/tasselbot/PRODUCT_REQUIREMENTS.md)
- [Foundation implementation decisions](docs/decisions/0001-foundation.md)
- [Existing REA/Ghidra infrastructure](infrastructure/reverse-engineering/README.md)

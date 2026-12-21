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

- Rust and Cargo 1.89 or newer. The SQLite library is built from the bundled `rusqlite` source; a C compiler and `make` are needed when the crate is not already cached.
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

The runtime creates `state.sqlite3`, versioned state, an OS-random 256-bit IPC token, a permit-signing key and a controlled artifacts directory. New application-managed directories are created with mode `0700`; existing directories must already be owned by the current user and private. Startup rejects symlinked or incorrectly permissioned managed paths and database files instead of changing unrelated directory permissions. Socket and secret files use mode `0600`.

### Runtime path configuration

The Rust service, Rust CLI and Swift client use the same path contract. Explicit CLI paths take precedence for their matching value. The canonical variables are `TASSELBOT_DATA_DIR`, `TASSELBOT_RUNTIME_DIR` and `TASSELBOT_SOCKET_PATH`. `TASSELBOT_RUNTIME_SOCKET` remains a lower-precedence compatibility alias for a full socket path.

| Setting | Resolution order |
| --- | --- |
| Data directory | `--data-dir` → `TASSELBOT_DATA_DIR` → macOS `~/Library/Application Support/TasselBot` or Linux `${XDG_DATA_HOME:-~/.local/share}/TasselBot` |
| Socket path | `--socket-path` → `TASSELBOT_SOCKET_PATH` → `TASSELBOT_RUNTIME_SOCKET` → selected runtime directory + `runtime.sock` |
| Runtime directory | `--runtime-dir` → `TASSELBOT_RUNTIME_DIR` → selected data directory + `run` |
| Auth token | `auth.token` beside the selected socket path |

For example, `--runtime-dir /tmp/tasselbot-runtime` selects `/tmp/tasselbot-runtime/runtime.sock`, `auth.token` and `permit.key`. A full socket override selects the directory used for both secret files. The runtime checks the socket path against the platform `sockaddr_un.sun_path` capacity, including the terminating NUL byte.

Before it opens or recovers the database, the runtime takes nonblocking kernel locks in both the data and IPC directories. The locks stay held until shutdown and disappear automatically after a process crash. Restart recovery runs only after the runtime has bound its socket while holding those locks.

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

All client commands use the same path contract and derive the token path from the selected socket directory. To test crash recovery, start a run, pause it, terminate the runtime process, start it again with the same paths, then retrieve and resume the run. `tasselbotctl shutdown` requests a graceful service shutdown; runs without explicit background authorization are checkpointed and paused.

## Automated tests

`cargo test --workspace` covers wire serialization and lifecycle rules, database migration and persistence, exclusive data/runtime ownership, simultaneous startup, worker fencing, single-use permit consumption, artifact content verification, unknown-effect handling, IPC limits and reconnection, pause/cancel interruption, and process-level recovery at injected dispatch boundaries. The process tests inspect durable SQLite records and real marker artifacts. They use only the controlled local marker provider; no external model or provider is involved.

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
- Exclusive data and runtime directory ownership acquired before database mutation and restart recovery; stale kernel locks clear after process death.
- SQLite opens the database without following symlinks, and rejects database files owned by another user.
- Bounded IPC with a 64-connection cap, 5-second frame and write deadlines, a 30-second request deadline, 1 MiB frame limits and a 2-second shutdown drain.
- SQLite schema version 2 with transactional objective, run, event, checkpoint, lease, dispatch and agent progress records.
- Objective creation and retrieval, run lifecycle controls, event retrieval, restart recovery and typed errors.
- Scoped capability grants and approvals, signed single-use dispatch permits, worker fencing, duplicate-call protection and conclusive reconciliation of persisted unknown outcomes.
- An asynchronous execution-provider contract and a controlled marker-artifact provider that independently verifies artifact content against the committed canonical digest. It uses atomic no-overwrite publication and has no shell, arbitrary host path or network access.
- A runtime authority boundary: the model-provider contract gets request/response data only; execution adapters get a scoped signed permit only. Neither receives the local IPC token, policy broker or state store.
- An opt-in [durable agent loop](docs/decisions/0003-agent-intelligence.md) and a [Rust model framework](docs/decisions/0004-rust-model-framework.md) for configured HTTP providers. The runtime defaults to a deterministic scripted model for local verification.
- A SwiftUI client shell connected to actual runtime state.

## Known limitations

The scripted model exercises structured decisions for marker objectives. Configured providers use the same marker workflow. General computer use, connectors, MCP, long-term memory, reusable skills, multi-agent collaboration and scheduling are deferred. Event retrieval is request based rather than a streaming subscription. The runtime's global background setting is durable policy state; this foundation does not keep the runtime alive through application quit, computer sleep or shutdown. A future worker must not receive the local IPC token or the user-control client surface; the token remains a local user-control credential.

HTTP model connections support operator-provided environment references for API keys. Keychain and provider OAuth are deferred. The Rust runtime remains portable at its domain and provider interfaces, but this implementation currently uses Unix-domain sockets and has no Windows transport.

## Research and infrastructure

- [GrokBot product research](research/grokbot/README.md)
- [Autonomous-agent research](research/autonomous-agents/README.md)
- [TasselBot product and architecture specifications](research/tasselbot/PRODUCT_REQUIREMENTS.md)
- [Foundation implementation decisions](docs/decisions/0001-foundation.md)
- [Existing REA/Ghidra infrastructure](infrastructure/reverse-engineering/README.md)

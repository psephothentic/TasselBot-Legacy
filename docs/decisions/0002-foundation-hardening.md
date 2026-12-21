# Foundation hardening decisions

This note records the Mission 00 corrections made before expanding the agent scheduler. It preserves the approved SwiftUI, Rust, SQLite and local IPC architecture.

## Runtime ownership and recovery order

`Runtime::open` securely prepares the data and IPC roots, then takes a nonblocking `flock` on `.tasselbot.runtime.lock` in each distinct directory. It holds both file descriptors for its lifetime. `flock` is released by the operating system when the process exits, so a stale lockfile does not require PID probing or lockfile deletion. If another runtime owns either directory, startup stops before loading secrets, opening/migrating SQLite or changing run state. The listener binds while those locks are held; only then does `Runtime::activate` reconcile interrupted dispatches and recover leases.

Managed directory preparation rejects symlinked components, non-directories, foreign ownership and existing group/world permissions. It creates missing directories privately and does not chmod existing paths. SQLite reserves new database files privately and opens them with `SQLITE_OPEN_NOFOLLOW`; database symlinks and foreign-owned database files are rejected before migration. Secret creation uses exclusive no-follow file creation and operating-system random bytes. Secret files with unsafe metadata are rejected rather than repaired.

## Path configuration contract

- Data directory: `--data-dir`, then `TASSELBOT_DATA_DIR`, then the platform default.
- Socket path: `--socket-path`, then `TASSELBOT_SOCKET_PATH`, then compatibility alias `TASSELBOT_RUNTIME_SOCKET`, then `runtime.sock` under the selected runtime directory.
- Runtime directory: `--runtime-dir`, then `TASSELBOT_RUNTIME_DIR`, then `<data-dir>/run`.
- Authentication and permit-signing files: beside the selected socket. Rust and Swift clients discover `auth.token` from the socket parent.
- The Unix socket path limit is derived from `sockaddr_un.sun_path` and includes the trailing NUL byte.

A full socket override takes precedence over a runtime-directory setting because it identifies both the connection endpoint and the secret directory. Explicit CLI options override their corresponding environment values. The old `TASSELBOT_RUNTIME_SOCKET` name remains accepted but is lower precedence than `TASSELBOT_SOCKET_PATH`.

## IPC limits

The server accepts at most 64 concurrent connections. It applies a 5-second frame-read deadline, 30-second request deadline, 5-second response-write deadline, 1 MiB request and response frame limits, and a 2-second shutdown drain. Frames must end with a newline; incomplete and malformed frames receive a typed `InvalidRequest` response when the peer remains writable. Requests use one fresh socket per call. Clients time out and discard a failed connection; they do not automatically replay mutations. A caller must inspect durable state after a timed-out mutating request.

## Dispatch and provider boundary

The Rust state store remains the authoritative owner of dispatch-intent creation, permit consumption, worker fencing and result persistence. A provider receives an `AuthorizedExecution` containing one intent and one scoped signed permit. It verifies that permit against the exact run, dispatch ID, digest, target, tool, capability and fence before its controlled effect. Model providers do not receive the local IPC token, runtime handler, policy broker or state store. The runtime's user-control operations remain on the authenticated local IPC surface.

The provider interface is asynchronous and exposes `execute`, `interrupt` and `reconcile`. The runtime does not hold a global request mutex across adapter work. Pause/cancel issue bounded interrupts and then fence the worker through the state transaction. A late conclusive result can replace a stored `unknown`; an inconclusive result stays `unknown`. Unknown external outcomes are never blindly replayed. No exactly-once effect guarantee is claimed.

The demo provider recomputes its canonical argument digest from the artifact's actual message during reconciliation. Invalid JSON, changed content, mismatched IDs, unsafe file metadata or symlinked paths produce `unknown`. Publication uses a same-directory temporary file and an atomic no-overwrite hard link; duplicate dispatches may confirm the same valid artifact but cannot replace it.

## Verification boundary

Linux automated tests cover runtime ownership, stale lock release, simultaneous startup, socket framing and shutdown, path precedence, database symlink rejection, scoped permit handling, artifact integrity, pause/cancel while provider work is pending and injected persisted dispatch states across process restart. The Swift source and packaging configuration are prepared but are not native-verified in this environment. macOS compilation, app launch, actual Darwin socket timeout behavior, AppKit window/quit behavior, Keychain integration, LaunchAgent supervision, sleep/shutdown behavior and signing/notarization require a Mac. Windows transport and frontend support remain outside this mission.

## Rust dependency audit

`cargo audit` 0.23.0 scanned the resolved 121-crate dependency set using the RustSec advisory database (1,667 advisories loaded successfully). The initial scan found `libsqlite3-sys 0.36.0` via `rusqlite 0.38.0`, affected by CVE-2026-119375 / RUSTSEC-2026-0459 because it bundles SQLite older than 3.54.0. The compatible patched line requires `rusqlite 0.41.1` / `libsqlite3-sys 0.39.1`; those versions are now pinned by `Cargo.lock`, and the workspace MSRV is 1.89 to match upstream. The final scan reports no known vulnerable dependencies.

The final audit retains one warning: `chrono 0.4.46` is marked unmaintained by RUSTSEC-2026-0543, with no fixed version published. This is an advisories-maintenance warning, not a reported vulnerability. The code still uses chrono for UTC timestamps; replacing it needs a separate focused compatibility review. Audit tooling and its database were available in this Linux environment.

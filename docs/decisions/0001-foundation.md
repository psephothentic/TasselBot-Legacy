# Foundation implementation decisions

The merged research specifications remain the product and architecture baseline. This document records implementation choices needed to turn that baseline into the first executable slice.

## Process and module boundaries

- `crates/protocol` owns version 1 wire types and the common run state machine. The Rust runtime and CLI depend on it. The Swift client mirrors only the v1 JSON envelope it needs and fails closed on malformed responses.
- `crates/runtime` is a library plus a standalone service. It owns lifecycle decisions, authorization, worker fencing, dispatch-intent transactions, SQLite migrations and result persistence.
- `model_provider.rs` defines provider-neutral asynchronous request/response contracts. No model vendor or credential is wired into the foundation.
- `crates/cli` is an independent protocol client so service behavior can be exercised without the native UI.
- `desktop/macos` is a native SwiftUI executable. Its first shell reads runtime state through the local socket and does not simulate the run list.

## Local persistence and IPC

SQLite is embedded with the `rusqlite` bundled build. One connection is guarded by a mutex and each multi-record lifecycle operation uses a SQLite transaction. This favors a small, auditable local state owner over a second database service. Schema version 1 is applied transactionally with `PRAGMA user_version`; future changes must add forward-only numbered migrations.

The first transport is a newline-delimited JSON request/response over a Unix-domain socket. It is versioned, limited to 1 MiB per frame, authenticated with an OS-random 256-bit local token and placed in a user-owned directory with mode `0700`; the socket and secret files use `0600`. Frames, requests and responses have deadlines; concurrent connections and shutdown draining are bounded. The runtime holds kernel ownership locks in the data and socket directories before database open, migration or recovery. Locks are released automatically after process termination. This is a local-only transport, not a network listener. The protocol deliberately returns an error for unsupported versions. A later macOS launch and privilege model must verify filesystem and process identity behavior on supported macOS releases.

## Dependency choices

The first dependency set follows the capabilities the foundation needs: Tokio for local async IPC and signal handling; `rusqlite` with bundled SQLite for transactional local storage; Serde and JSON for the versioned protocol; HMAC-SHA256, `subtle` and `sha2` for scoped permit authentication and canonical request digests; UUIDs and `chrono` for durable IDs and UTC timestamps; `clap` for the test client; and `tracing` for structured service logs. No third-party Swift package is added.

The selected crates are established, widely used libraries and the resolved versions are recorded in `Cargo.lock`. `cargo metadata` reports permissive MIT/Apache-2.0 family licenses for the direct Rust dependencies, with `subtle` under BSD-3-Clause. The `r-efi` crate appears in all-target metadata through a target-specific random-number dependency but is absent from Linux and Apple target dependency trees. Bundled SQLite gives a reproducible SQLite version at the cost of a larger compile and native C build prerequisites. The workspace does not declare TasselBot's distribution license because the repository has no `LICENSE` file; that remains a project-owner decision. The latest dependency audit and its remaining unmaintained-crate warning are recorded in [0002-foundation-hardening.md](0002-foundation-hardening.md).

## Runtime behavior

Objective creation transactionally creates its initial queued run, event history and checkpoint. The foundation uses a controlled `demo.write_marker` provider to prove authorization and dispatch mechanics without allowing shell commands, arbitrary paths or network access. The adapter writes an atomic JSON artifact below the application-managed data directory.

Capability grants are run and resource scoped. The runtime persists a signed, short-lived permit with a durable intent before invoking an adapter. The adapter checks the permit against the exact intent; the runtime atomically consumes it while checking the current grant, worker lease and fencing token. A repeated call ID returns its existing record and cannot create a second intent. External effects are not claimed to execute exactly once. Interruption after dispatch becomes an unknown outcome until provider reconciliation or review.

The runtime does not hold a global request lock across adapter work. Provider calls use an asynchronous contract, allowing pause, cancellation and read requests to remain responsive while an adapter is in flight. The service uses a bounded local adapter and is not yet a general agent scheduler. The runtime atomically persists and consumes scoped permits before adapter calls; adapters independently validate their signed permit and verify the artifact against the intent digest. Reconciliation can resolve an earlier `unknown` only with conclusive evidence. External effects are not claimed to execute exactly once.

## Lifecycle and credentials

The executable is a separately launched process, so closing the SwiftUI window does not stop it. The app delegate keeps the app open after the last window closes. Runtime shutdown pauses runs that lack explicit background authorization. Turning off the global background setting pauses background-authorized runs. Current portable behavior records this policy and supports restart recovery; it does not install a LaunchAgent or promise execution through app quit, sleep or shutdown.

The portable runtime uses a mode-restricted local IPC bootstrap token. It is a user-control credential and is not exposed through the `Runtime` API or passed to model or execution providers. Model providers receive only model request/response data; execution adapters receive one scoped signed dispatch permit and no Store or policy broker. Provider credentials and model API keys are not part of this foundation; the native Keychain-backed credential flow is deferred to the first provider integration and must be verified on macOS.

## Native packaging

Swift Package Manager is used as the initial native source project to keep the SwiftUI shell buildable with the system toolchain. `scripts/package-macos.sh` assembles a development `.app` bundle with the runtime and CLI binaries. It does not sign, notarize, register a launch agent or establish store distribution requirements.

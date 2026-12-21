# Technology evaluation

## Recommendation

**[INF] Recommend SwiftUI + Rust for a macOS-first TasselBot.** Use SwiftUI for the native desktop shell and a user-scoped Rust runtime service for durable task execution, policy, scheduling, state and adapters. Connect them with a versioned local IPC protocol instead of in-process FFI in the first milestone. This keeps the service alive independently of a window, gives the runtime a portable core and avoids coupling long-running task state to SwiftUI view lifecycle.

This recommendation is conditional on a short packaging/Keychain/IPC spike. If signing and background-service integration create disproportionate risk, use Swift for the first runtime and retain the same protocol boundaries. Do not adopt cross-platform UI scope until the product target is explicit.

## Options

| Option | Strengths | Costs and risks | Fit |
|---|---|---|---|
| Swift + SwiftUI | Direct native UI, OS permissions, notifications, Keychain, accessibility and app packaging. One language across shell and service. | Apple-only core; concurrency and task orchestration must be engineered carefully; sharing runtime with future Windows/Linux requires a rewrite or service boundary. | Best if macOS-only and local tasks are the long-term scope. |
| Rust-only | Strong type/state modeling, concurrency, memory safety and portable core; well-suited to worker, schedulers and adapters. | Native UI and macOS permission flows need additional frameworks or a non-native web UI. Apple integration has FFI/platform surface. | Best for portable headless runtime or a server-first product. |
| SwiftUI + Rust hybrid | Native interface and OS hooks with a portable, typed runtime. Process boundary supports independent worker lifetime and later other clients. | Two build/signing toolchains, IPC versioning, Keychain sharing, debugging and release automation. Separate language boundary increases change cost. | Best balance for a Mac-first native teammate with durable worker and future runtime portability. |

## Boundary design

- SwiftUI owns views, accessibility, user interactions, file selection and local notifications.
- Rust owns objective/run state, event log, plan validation, budgets, broker decisions, tool registry, environment adapters and scheduler.
- Shared SQLite database is opened only by the runtime service. The UI reads snapshots/events through IPC.
- Use a local socket protected by OS user permissions and an authenticated handshake. Validate protocol version and caller identity. Consider XPC if the spike shows stronger macOS lifecycle/security advantages without making Rust integration brittle.
- Rust accesses Keychain through Apple Security APIs in the signed service with a shared access group. The UI can create/delete items through the same access-control group. Never pass provider secrets over ordinary view-model state.
- Package runtime as an embedded, code-signed service/LaunchAgent under an explicit “run in background” setting. The UI can start it on demand. macOS sleep/off means execution pauses unless a future remote worker is added.

## Why not make language choice wait indefinitely

The recommendation is a testable architecture decision, not a finished dependency audit. The user has asked for a final recommendation after research. A small first milestone should measure the real integration risks and can revise the decision before broad runtime work begins.

## Technical risks to spike

1. Code signing and notarization of the app plus Rust worker.
2. LaunchAgent installation, upgrade, removal and background toggle behavior.
3. Keychain access from the Rust service and revocation semantics.
4. Local IPC authentication, app restart and worker upgrade compatibility.
5. SQLite backup, file protection and database migration from the service.
6. User-driven Accessibility/Screen Recording permissions for future native computer control.
7. Whether packaged local execution can provide required filesystem/network isolation without an external VM/container.

## Evidence and constraints

- **[DOC]** Hermes publicly documents desktop on macOS/Windows/Linux and multiple execution backends; **[SC]** its code uses explicit runtime and backend modules.
- **[DOC]** OpenAI’s Codex README distinguishes local CLI, desktop entry and cloud agent; it is product-surface evidence, not an architecture blueprint for TasselBot.
- **[UNK]** GrokBot’s native platform requirements and internal service architecture remain unverified.
- The hybrid recommendation is **[INF]** based on TasselBot’s stated desktop/native needs and persistent execution requirement, not on claimed competitor implementation.

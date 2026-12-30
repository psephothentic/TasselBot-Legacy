# Mission 04.8 — Frontend recovery and integration

**Review status:** Engineering verification is recorded. Founder visual and functional acceptance is still pending. This report does not classify Mission 04.8 as accepted.

## Repository reconciliation and preservation

- Development checkout: `/Users/robin/Documents/Development/TasselBot/repository`
- Branch: `codex/04.8-frontend-recovery`
- HEAD / source checkpoint: `87a0bc529efd29acdf74ff9ae010a41d0b433c51` (`Checkpoint Tauri frontend before Rakazo migration`)
- Remote: `origin https://github.com/psephothentic/TasselBot.git`
- The local `origin/main` ref is `1dff6ad161c4ba0f4f0fecadaaef3fcdb5bf002a`; local `main` is `5096384db11f9afc23f797a6a4f4d642dce7acb2`. This session did not fetch the remote.
- No local or remote-tracking Mission 04.7 branch/ref was present. Therefore Mission 04.7-specific changes and verification records could not be reconciled from Git history. The checkout's current integration record is based on the Tauri checkpoint above.
- Existing uncommitted and untracked frontend work was retained. Before this pass, a recoverable checkpoint was written to [pre-04.8 checkpoint](/Users/robin/Documents/Development/TasselBot/repository/builds/mission-04.8/checkpoints/pre-04.8/). It contains the HEAD, tracked patch, untracked archive, and working-tree status. No commit or merge was made.
- The project-local toolchain remains under `/Users/robin/Documents/Development/TasselBot/.toolchain`; no global installation or shell startup change was made.

## Failure investigation

| Symptom | Evidence and current finding | Remaining uncertainty |
| --- | --- | --- |
| Blank or black window | The exact Mission 04.8 bundle opened through LaunchServices. The current rendered window and accessibility tree expose the sidebar, empty-conversation content, composer, Settings, Activity, and “Runtime connected.” The black center in the current dark screenshot is the rendered dark conversation canvas with visible empty-state text, not a blank webview. A visible React error/retry boundary and a missing-mount fallback are present. | The earlier all-black failure was not reproduced with a crash or renderer trace. Its original cause is not established, and no injected React-renderer failure test was run. |
| Runtime connection failure | Tauri host startup locates the runtime bundled at `Contents/Resources/tasselbot-runtime`, serializes startup, and verifies the authenticated Health request before the frontend reports connected. The current packaged UI reports connected. The exit handler stops the runtime child owned by this app. | A runtime kill/reconnect failure-injection run was not performed in this pass. |
| Failed chat submissions | The runtime is connected, but the review profile has no configured provider credential and no selected main model route. The composer Send action is disabled while empty; no real response was generated. No provider was invoked and no paid inference occurred. | Streaming, cancellation, provider error recovery, and route changes still need a test against an explicitly verified zero-cost route or deterministic provider fixture through the packaged host. |
| Clipped dialogs and controls | The final screenshot shows the primary composer and bottom Activity/Settings controls in the window. Earlier integration checks exercised a compact window, but current CUA capture did not reliably render modal pixels even when the accessibility tree exposed dialog elements. | Dialog clipping/focus is not accepted as verified from this pass; the accessibility/pixel capture mismatch needs hands-on review. |
| Avatar rendering | The prior approximate avatar path is replaced by the Old Tassel avatar component and its original geometry/animation source, with supported runtime avatar identifiers passed through an adapter. Rakazo UI components and status-aware avatar infrastructure are also retained where compatible. | The current screenshot only shows roster avatars. This pass did not visually inspect every avatar shape or exercise every activity state. |
| Inconsistent styling and motion | Adopted shared UI primitives and centralized semantic theme/motion styles are used. A final theme selector binds active roster rows to semantic selection tokens. The primary workspace renders in dark appearance. | No screenshot-diff score against Grok references, frame-time profile, or complete light/dark component-state review is available. Visual acceptance remains open. |

The detailed source/adaptation boundaries and runtime contract are in [Rakazo frontend integration](/Users/robin/Documents/Development/TasselBot/repository/docs/verification/rakazo-frontend-integration.md). Its earlier package-specific numbers refer to an earlier review build; the exact current package identity below supersedes them.

## Source adoption and provenance

- Rakazo repository: `https://github.com/elie222/rakazo`
- Pinned source revision: `bc27b42d7e90795f964dedb69f84bbfe762c6af0`
- Rakazo Apache-2.0 `LICENSE` and `NOTICE` are retained under `desktop/tauri-prototype/src/vendor/rakazo/`. No Grok Bot or other proprietary visual assets were copied.
- Adopted Rakazo source includes its Base UI primitives (sidebar, buttons, dialogs, menus, popovers, tooltips, tabs, form/text-area controls), avatar renderer and shared geometry/status utilities, and rich chat Markdown renderer with GFM tables, code rendering, math, and lazy Mermaid support. Semantic token mappings connect those pieces to TasselBot's approved palette.
- Upstream shell pages were inspected but not wholesale imported: their account/space RPC, query cache, meetings, uploads, computer and server services do not exist in TasselBot. TasselBot data is supplied through typed adapters and named Tauri commands to the authenticated Rust `IpcClient`; the webview does not receive a generic arbitrary-runtime request bridge.
- Old Tassel avatar rendering and motion source is retained under `src/vendor/old-tassel/`, with per-file source hashes and notices. The Old Tassel directory was only read. No upstream commit hash is claimed because that checkout has no Git metadata.
- The npm dependency and license inventory is in [rakazo-dependency-licenses.md](/Users/robin/Documents/Development/TasselBot/repository/docs/verification/rakazo-dependency-licenses.md). The lock graph includes MIT, Apache-2.0, ISC, BSD, MPL and other listed packages. KaTeX is overridden to the patched `0.19.1` version; no proprietary font or image package was added.

## Implementation and runtime boundary

The production frontend remains Tauri 2 + React + TypeScript. Rust remains authoritative for teammate and conversation records, provider credentials/routes, execution state, approvals and durable persistence. The frontend uses named typed operations over the existing authenticated IPC. No Electron host, replacement runtime, second authoritative teammate store, or fabricated execution feature was introduced.

The app-owned runtime start/health/exit lifecycle is implemented in `src-tauri/src/runtime_startup.rs` and the Tauri host. The packaging script now explicitly exports its selected `CARGO_TARGET_DIR`, preventing it from packaging a stale Cargo artifact. Existing runtime/provider authorization is unchanged. Unsupported computer, routine and integration features remain unavailable.

## Verification performed

- Runtime workspace formatting: `cargo fmt --all -- --check` — passed.
- Runtime workspace strict Clippy: `cargo clippy --locked --workspace --all-targets -- -D warnings` — passed.
- Runtime workspace tests: `cargo test --locked --workspace` — 98 passed. The first test attempt used the system temporary directory rejected by deliberate runtime path-validation tests; rerunning with `TMPDIR=/private/tmp` passed all 98.
- Tauri host formatting and strict Clippy — passed.
- Tauri host tests — 3 passed.
- Frontend tests: `npm test` — 29 passed.
- TypeScript and Vite release build: `npm run build` — passed.
- macOS release packaging: `scripts/package-tauri-macos.sh` — passed; the app contains the built runtime.
- `codesign --verify --deep --strict` — passed. The bundle is ad-hoc signed and not notarized; no Apple signing identity was available.
- No paid inference was requested or performed. No new provider credential was accessed.

The Vite build reports sizeable lazy Markdown/Mermaid chunks (approximately 501 KB for the Markdown entry and 655–675 KB for Mermaid core/parser before gzip). They are lazy-loaded, but bundle splitting remains a performance follow-up.

## Exact packaged application

- Bundle: [/Users/robin/Documents/Development/TasselBot/repository/builds/mission-04.8/TasselBot.app](/Users/robin/Documents/Development/TasselBot/repository/builds/mission-04.8/TasselBot.app)
- Bundle ID: `com.tasselbot.desktop.prototype`
- Version: `0.1.0`
- Executable: `Contents/MacOS/tasselbot-desktop-prototype`
- Runtime: `Contents/Resources/tasselbot-runtime`
- Architecture: arm64
- Build/executable modification time: `2026-12-26 16:28:00 IST`
- Executable SHA-256: `94bde7517a3b63eda05ca485f73cd6dfc765422da0b34722d0b22e84c966a48c`
- Runtime SHA-256: `e702f16866b6d44d5f417f21f754003beab206b29a2b0a27221282660c4a8d48`
- The absolute bundle path above was opened through LaunchServices. CUA resolved that exact bundle and reported the TasselBot window; the live UI displayed “Runtime connected.” The shell process-list request was denied by the current sandbox, so no PID is asserted.

## Visual and performance evidence

The live native screenshot captured for this report is shown inline in the Mission 04.8 review conversation. It shows the current dark workspace, two runtime-backed teammates, an empty conversation, composer and bottom navigation. Earlier packaged-app screenshots and interaction observations are documented in the linked integration record. The capture interface did not provide a supported export path to save the current CUA screenshot as a repository image; no screenshot file is claimed here.

The current light/dark surface appearance and primary workspace are not founder-approved. Modal pixel capture did not consistently agree with the accessibility tree. The required full set of screenshots (workspace, empty and active conversation, creation, avatar customization, inspector, provider settings, disconnected state in both appearances) is not complete. No screenshot is represented as a fake fixture or a live model response.

One prior aggregate RSS observation from the integration session was 224,048 KiB (about 218.8 MiB) across the app, WebKit GPU/WebContent/Networking helpers and runtime. It is one idle snapshot, not peak memory. The prior approximate 2.2 second value was LaunchServices open-to-first accessibility observation, not an instrumented first-frame measurement. This pass did not measure peak memory, visible first-frame latency, frame pacing, interaction-only latency, or resize/long-transcript performance.

## Acceptance still required

1. Founder visual review of the exact package and current dark render; review light appearance and dialog pixel behavior.
2. Packaged-app end-to-end teammate create/edit, avatar persistence, conversation send/stream/cancel and restart using a deterministic provider fixture or an explicitly verified zero-cost route.
3. Runtime interruption/reconnection, dialog focus/overflow, reduced motion, keyboard and VoiceOver checks.
4. Complete actual screenshot evidence for the requested states and appearances.
5. Instrumented first-frame and peak-memory measurements if performance acceptance requires them.

The current package is ready to open at the exact path above. Engineering checks pass, but the product acceptance gate remains open. No merge, production replacement, or checkpoint deletion was performed.


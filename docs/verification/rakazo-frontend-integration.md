# Rakazo frontend integration review

## Source and checkpoint

- Frontend branch: `codex/04.6-rakazo-frontend-integration`.
- Recoverable pre-migration checkpoint: `87a0bc5` (`Checkpoint Tauri frontend before Rakazo migration`). The SwiftUI app and pre-migration Tauri frontend remain in that commit.
- Rakazo source: `elie222/rakazo`, revision `bc27b42d7e90795f964dedb69f84bbfe762c6af0`.
- License record: [dependency and license inventory](./rakazo-dependency-licenses.md); source notices remain under `desktop/tauri-prototype/src/vendor/rakazo/`.

This branch keeps the Tauri 2 host, React/TypeScript, and Rust runtime. It does not transplant Rakazo's Electron host, backend, account system, agent runtime, or persistent store.

## Source adoption and compatibility boundary

| Rakazo source area | TasselBot use | Boundary |
| --- | --- | --- |
| `packages/ui-web` avatar components and hooks | Direct `BotAvatar` and `BotShapePreview` rendering; direct Base UI sidebar, menu, dialog, button, text-area, popover, tooltip, tab, and form primitives | TasselBot props are adapters over runtime records; component identity and motion remain Rakazo's |
| `packages/core` and `packages/contracts` avatar modules | Shape paths, eye geometry, deterministic identity, phase timing, status interpretation, parsing and shared message helpers | Avatar IDs still come from TasselBot's Rust profile contract |
| `packages/chat-ui` | `ChatMarkdown`, GFM tables, streaming fence handling, code-copy controls, KaTeX and lazy Mermaid rendering | Durable `MessagePart` records are converted at the view boundary; the renderer does not create message state |
| `packages/ui-tokens` | Shared semantic names and layout helpers | A small adapter maps its semantic slots to the approved TasselBot light/dark palette |
| `apps/web/src/pages/shell/**` orchestration | Not imported wholesale | Those pages depend on Rakazo accounts, spaces, RPC/query services, meetings, computers, and backend capabilities that do not exist in TasselBot |
| Rakazo provider, agent and execution services | Not imported | Rust remains authoritative for providers, credentials, teammates, conversations, objectives and authorization |

The local runtime compatibility layer is `src/runtime/client.ts` and `src/runtime/useRuntimeWorkspace.ts`, with named Tauri commands in `src-tauri/src/lib.rs`. Each named command maps to an existing `tasselbot_protocol::Request`; the host uses the authenticated Rust `IpcClient`. There is no generic command accepting arbitrary runtime requests. Durable records, credentials, authorization, and objective state remain owned by Rust.

The page-level source was checked at the pinned revision. Rakazo's `apps/web/src/pages/shell/sidebar/shell-sidebar.tsx` couples the sidebar to account, billing, feedback, usage, and its server RPC; `sidebar/sidebar-roster.tsx` couples roster actions to `Space`, thread snapshots, query caches, and space RPC. `chat/chat-column.tsx` also installs Rakazo-specific cart, attachment, message-pin, and point-ask contexts. `composer/composer.tsx` depends on Rakazo draft persistence, call sessions, file-drop handling, model catalogs, and mention/action services. `bots/create-bot-dialog.tsx`, `bots/avatar-studio-popover.tsx`, and `bots/bot-panel.tsx` depend on space policy, avatar upload/pack services, bot profile APIs, email, pages, and computer controls. Their data orchestration cannot be connected directly to TasselBot without importing Rakazo's backend or inventing matching services. The reusable component packages above were adopted directly; TasselBot's runtime records drive the adapters.

The Avatar Studio source supports uploaded images, avatar packs, wardrobes, and arbitrary model looks. TasselBot's durable teammate protocol currently persists only its seven validated avatar identifiers. The integration therefore uses Rakazo's actual renderer and shape preview over those supported values; it does not present Rakazo's unsupported upload or pack actions as working TasselBot functionality.

## Functional mapping

| Experience | Authoritative path | Status |
| --- | --- | --- |
| Teammate profile, role, instructions, supported avatar ID, archive | `save_teammate`, `archive_teammate` | Runtime-backed; the avatar editor does not persist its preview state |
| Conversation create, rename, archive, page history | `create_conversation`, `rename_conversation`, `archive_conversation`, `read_conversation` | Runtime-backed; selection epochs and runtime instance IDs guard stale pages |
| Send, stream, stop, retry/regenerate, attribution | `send_message`, `watch_message`, `stop_message`, `repeat_message` | Runtime-backed through existing provider routing; no response is fabricated |
| Provider connection, credential, model discovery and role routing | Existing provider/model IPC commands | Rust and native credential store remain authoritative; routes are explicit |
| Activity, approvals, artifacts and objective controls | Persisted objective/run/event/approval IPC | Shows the existing marker-based execution scope; no invented progress or tool activity |
| Computer use, routines, general integrations | No matching runtime feature | Clearly labeled unavailable; no simulated operation |

Ordinary conversation text remains separate from objective creation. The UI does not invoke a tool, create an approval, or imply unsupported general execution for ordinary chat.

## Runtime lifecycle and error behavior

The Tauri host resolves `Contents/Resources/tasselbot-runtime` before any development fallback. Before a typed request it probes the authenticated `Health` operation, serializes startup, and starts an app-owned runtime child if one is not already healthy. It accepts the runtime only after the same authenticated health check. If the managed child becomes unresponsive, it stops only the child it owns and starts one replacement; the original mutation is not repeated. The Tauri `RunEvent::Exit` handler now explicitly stops that managed child. This was verified in the packaged app: after Cmd-Q, neither the frontend nor runtime process remained; reopening through LaunchServices started a connected runtime and restored the persisted workspace.

The React root has a visible retry screen for render exceptions and a separate missing-mount message. Runtime disconnection remains a recoverable state inside the workspace. Teammate and message data remain in Rust across window refresh and app restart. Keychain and IPC authorization boundaries are unchanged.

## Current verification evidence

### Packaged application identity

- Build artifact used for review: `/Users/robin/Documents/ChatGPT/TasselBot/repository/builds/TasselBot.app`. The final source changes were then synced into the user's Development checkout on the same branch and checkpoint; the installed executable hash matches this package.
- Installed review application: `/Users/robin/Applications/TasselBot.app`.
- Bundle ID: `com.tasselbot.desktop.prototype`.
- Executable: `tasselbot-desktop-prototype`.
- Executable modification time: `2026-12-26 11:26:28 IST`.
- Executable SHA-256: `2977697a58086f7fccb7b5f4bd20fe83e2430a1b9013e6a28b8dda97d0d1b8a3`.
- `codesign --verify --deep --strict` passed. This is an ad-hoc signature, not a notarized distribution signature.
- The exact installed bundle was opened with `open /Users/robin/Applications/TasselBot.app` (LaunchServices), without separately starting the runtime. The workspace reported `Runtime connected`.

### Packaged interaction checks

- The new teammate dialog opens centered, its field region scrolls, and its action footer remains reachable. The live avatar preview updates between the supported Compass and Book shapes.
- Created the runtime-backed teammate `Rakazo integration check` with role, description, instructions, and Compass avatar; edited the avatar to Book. Created and renamed a durable conversation to `Workspace review`.
- Quit the app with Cmd-Q and relaunched the same installed bundle. The teammate, Book avatar, and conversation were still present, confirming persistence through application and managed-runtime restart. The test teammate is intentionally left in the review profile so the founder can inspect it; it can be archived from the UI.
- Light and dark appearances, provider settings, the teammate inspector, conversation menu, sidebar navigation, and the creation dialog were exercised. The light/dark workspace and settings plus the creation dialog were captured from the packaged app in the desktop UI session. Those captures are inline review evidence; this environment did not expose a supported path to save them as standalone image files.
- The bottom sidebar navigation remains visible and the conversation composer is present in both appearance captures. No generated model response is shown because no provider is configured.
- Used the native half-screen window placement and inspected the same workspace, teammate inspector, and creation dialog at compact width. Activity, Settings, the composer, dialog action footer, and model-override control remained reachable. The long test teammate name truncates in the compact roster; the inspector overlays part of the conversation canvas at that width and exposes a close control.

### Reference comparison

| Area | Implemented comparison | Remaining difference or limit |
| --- | --- | --- |
| Shell and navigation | Rakazo's compact shell and roster primitives are reused. The installed app shows a single teammate/conversation roster beside the conversation canvas, with Activity and Settings anchored below. | TasselBot runtime state and approved neutral colors replace Rakazo's account/space state; no pixel-diff score was produced against the 20 Grok captures. |
| Avatars | Rakazo's renderer, shared geometry, gaze/blink/motion hooks, visibility scheduling, and reduced-motion handling drive TasselBot's seven supported avatar IDs. | Runtime activity state is limited to persisted TasselBot states; Rakazo upload packs and looks are not included. |
| Conversation and composer | Rakazo's rich Markdown renderer and shared UI primitives are used with TasselBot's durable transcript, streaming contracts, and typed runtime actions. The packaged workspace screenshot shows the real empty state and composer. | A real answer cannot be shown until the review profile has a selected, explicitly zero-cost provider route. |
| Dialogs and settings | Rakazo Base UI primitives are adapted for teammate creation, model override, and provider settings; the compact-width dialog footer stays visible and its model selector opens. | Provider inventory/credentials remain runtime-specific, and Rakazo account, billing, uploads, and server-managed settings are excluded. |

The screenshot evidence is from the installed package and illustrates the actual layout at full and half-screen widths in light and dark appearances. It does not claim exact pixel parity with Grok Bot or an exhaustive capture of all 20 reference screens.

### Automated checks

- Frontend: `npm test` — 27 passed, 0 failed.
- Frontend: `npm run build` — TypeScript and Vite production build passed. The build reports large lazy Markdown/Mermaid chunks (roughly 501 KB for the Markdown entry and 655–675 KB Mermaid parser/core chunks before gzip); they remain lazy-loaded, but further chunk splitting is a performance follow-up.
- Rust runtime: `cargo fmt --all -- --check`, strict workspace Clippy, and `cargo test --locked --workspace` — passed; 98 tests passed.
- Tauri host: formatting, strict Clippy, and `cargo test --locked --manifest-path desktop/tauri-prototype/src-tauri/Cargo.toml` — passed; 3 tests passed.
- Release packaging completed with `scripts/package-tauri-macos.sh`; it embedded the matching release runtime, and the installed app executable hash above matches the built app.
- Dependency and license review is recorded in [rakazo-dependency-licenses.md](./rakazo-dependency-licenses.md). `katex` is pinned through the package override to 0.19.1.
- The target Development checkout's direct Vite rebuild could not write Vite's transient config file under its sandboxed `node_modules/.vite-temp`. The release package was built from the writable validation checkout; the final source tree was synced to the Development checkout and its frontend tests plus Rust formatting, Clippy, and all workspace tests were rerun there.

### Measured observations and limits

- LaunchServices-to-visible-window observation was approximately 2.2 seconds in the manual UI session. This is wall time from the `open` call through first accessibility/screenshot observation, not an instrumented first-frame metric.
- One aggregate resident-memory snapshot of the app, WebKit GPU/WebContent/Networking helpers, and runtime was 224,048 KiB (about 218.8 MiB). This is a single-process-tree snapshot, not a sustained or peak-memory profile; no peak-memory claim is made.
- CUA interaction round trips included automation/accessibility overhead and are not reported as app-only latency. No display-refresh-rate frame-time profile was available.
- No live inference was requested or sent. OpenRouter is listed as a supported provider, but the review profile has no configured credentials or selected model. Therefore the UI's real-provider streaming, cancellation, and provider-failure recovery were not exercised live; no provider price or zero-cost status is inferred.

## Remaining acceptance boundaries

- Manual founder review is still required before merge.
- This environment has not supplied a configured, explicitly zero-cost provider for live inference. Streaming, cancellation, and provider failure need a live zero-cost run before those paths can be accepted end to end.
- The packaged app uses an ad-hoc signature and is not notarized; signing credentials are not present in this workspace.
- No manual runtime kill/reconnect failure-injection, VoiceOver walkthrough, reduced-motion walkthrough, sustained long-transcript render profile, or peak-memory run is included in this evidence. The packaged app was checked for ordinary launch, teammate/conversation persistence, settings navigation, light/dark appearance, and a native half-screen layout.
- Screenshots are available inline in the desktop interaction evidence but not as standalone files in the repository. No screen recording was produced in this environment.

# Mission 04.6 — Tauri frontend transition evidence

> Historical first-prototype evidence. The current Mission 04.6B package and verification state are recorded in [mission-04.6b.md](mission-04.6b.md). The screenshots and startup/memory values below describe the earlier prototype build and are not acceptance evidence for the 04.6B refactor.

**State:** isolated packaged prototype ready for visual and architectural review. This is not a production frontend replacement. The founder acceptance gate remains open.

## Branch and preservation

- Branch: `codex/04.6-tauri-frontend-transition`
- SwiftUI checkpoint at branch base: `05d8804 Redesign the native teammate workspace shell`
- Existing Rust runtime, protocol, persistence, and SwiftUI source were left unchanged by this prototype.
- Old Tassel was inspected read-only and not modified.
- The fixture app has no runtime connection and makes no inference requests.

## Prototype

The implementation is under [desktop/tauri-prototype](../../desktop/tauri-prototype/README.md). It is a standalone Tauri 2 host with a React/TypeScript frontend and semantic CSS variables. It includes three local fictional teammates, five conversations, representative multi-part messages, a roster search, teammate/conversation navigation, a contextual teammate inspector, a theme switch, and an ephemeral local composer. The composer cannot invoke a model; fixture messages and submitted text disappear when the app exits.

The shell uses a 264-point sidebar and an optional 320-point inspector around the conversation canvas. The configured Tauri window is resizable, starts at 1260 × 820 points, and has a 900 × 620 point minimum. The actual screenshots below are 2520 × 1642 pixels, captured from the packaged app at the configured 2× display scale.

## Packaged app identity

- Bundle: `/Users/robin/Documents/Development/TasselBot/builds/mission-04.6-tauri/cargo/release/bundle/macos/TasselBot Prototype.app`
- Bundle identifier: `com.tasselbot.desktop.prototype`
- Executable: `tasselbot-desktop-prototype` (arm64)
- Executable SHA-256: `e371f838010050c0f56246bd1d317338365958657ab158a93dfae88f62f97798`
- Bundle size reported by the Tauri packaging run: 9.67 MiB.

The captures were made from that packaged bundle, not from Vite, an old SwiftUI app, or an unbundled debug executable. The title bar identifies the window as “TasselBot Prototype.” The app is not connected to the production runtime.

## Packaged screenshots

### Light appearance

![TasselBot packaged Tauri prototype in light appearance](mission-04.6/screenshots/tauri-prototype-light.jpg)

### Dark appearance

![TasselBot packaged Tauri prototype in dark appearance](mission-04.6/screenshots/tauri-prototype-dark.jpg)

The light capture exposes a visual acceptance blocker. Pixel samples in the selected navigation and teammate rows are `#333333` (for example at screenshot coordinates `(480,230)` and `(480,600)`), although the light semantic token is `#E1E1E1` with dark foreground. The selected row labels appear light on charcoal, the selected role is subdued on charcoal, and unselected teammate names appear close to the light sidebar background. The CSS declares the intended light token, but the capture does not render it. The cause has not been established; inspect the WebKit button appearance and computed styles, then rebuild and recapture before claiming light-mode acceptance. The dark selected row is consistent with the approved charcoal surface.

## Reference comparison

### Grok Bot visual reference

The prototype uses the approved sampled neutral palette from [the color specification](../design/color-palette.md): light canvas `#FCFCFC`, sidebar `#F7F7F7`, selection `#E1E1E1`, and message surface `#EEEEEE`; dark canvas `#070707`, sidebar `#111111`, selection `#333333`, and message surface `#262626`. Apple system typography is used. Blue `#3B82F6` is reserved for focus. Teammate identity colors remain limited to avatars. No Grok marks, mascot, copy, or assets are used.

The three-pane messaging composition, restrained separators, neutral surfaces, circular identity marks, and open conversation canvas fit the reference direction. The inspected light selected-row state is a clear mismatch with the approved palette. Hover and focus treatments were not compared against captured reference states because the archive does not include reliable hover samples.

### Old Tassel engineering reference

Old Tassel is the engineering reference for component boundaries and interaction patterns:

- `apps/web/src/pages/shell/sidebar/sidebar-layout.tsx` owns sidebar provider state, dynamic width, and a focusable resize edge; its transition honors reduced motion.
- `apps/web/src/pages/shell/sidebar/sidebar-roster.tsx` composes grouped, keyboard-focusable roster rows with hover/focus affordances and row-specific controls.
- `apps/web/src/pages/shell/sidebar/shell-sidebar.tsx` composes the sidebar header, search, roster, activity, and account areas.
- `apps/web/src/pages/shell/chat/chat-column.tsx`, `chat-header.tsx`, `transcript.tsx`, and `../composer/composer.tsx` keep conversation header, transcript, and composer responsibilities separate.

The prototype adapts these ideas in native web components and keeps fixture types/data separate. It does not import Old Tassel packages or copy its source/assets. Old Tassel's root license is Apache-2.0, but its shell directly uses internal workspace packages such as `@tassel/ui-web` and `@tassel/core`, plus app-level localization and state. Pulling those components in would add coupling and dependency weight without making them a portable frontend library. The selective adaptation avoids that coupling and preserves independent TasselBot branding.

### Latest SwiftUI checkpoint

The saved 04.5B light/dark captures in [docs/design/screenshots](../design/screenshots/) show the latest native SwiftUI workspace. The SwiftUI capture has a two-pane composition with larger roster rows, square rounded avatar containers, and a native runtime-connected footer. The Tauri capture has a denser 264-point roster and an open contextual inspector beside the conversation, which brings the first-milestone composition closer to the requested Old Tassel/Grok reference. The Tauri prototype has no runtime state, while the SwiftUI app still owns the working production contracts.

These source screenshots have different encoded dimensions (SwiftUI 1800 × 1144; Tauri 2520 × 1642). The comparison above is qualitative and structural, not a same-size pixel comparison. A same-size review should use the founder-selected window size.

## Measured evidence and verification

| Measure/check | Evidence |
|---|---|
| First React frame | **671 ms** in the visible prototype footer during one package launch. Rust records the process start epoch; the frontend invokes the command, commits its initial React view, and records the next animation-frame callback. This is process-start-to-first-React-frame, not LaunchServices-to-visible-window latency. It is one run, not a benchmark. |
| App process memory | A 30-second `footprint` sample at 0.5-second intervals measured process 42814. Current `phys_footprint` settled at **33,490,000 bytes (31.94 MiB)**; the process-reported lifetime peak was **35,750,992 bytes (34.09 MiB)**. This was an idle fixture screen. It covers the Tauri process only and excludes WebKit helper processes; it is not a workload or aggregate-app peak. |
| Frontend build | `npm run build` passed before the session interruption. |
| Rust/package build | The Tauri release app package completed before the interruption. The packaged bundle metadata, executable path, architecture, and hash were checked again. |
| Dependency audit | The previous `npm audit` run reported zero known vulnerabilities. |
| Runtime and network | No production runtime, provider, or model connection exists in the prototype. No paid inference was attempted. |
| Navigation | Selecting Mina and switching to Conversations were manually exercised in the packaged app. The selected teammate and conversation content changed; the screenshot shows the inspector associated with Avery. |
| Window resizing | Resizable/minimum-size configuration is present; interactive resizing was not manually checked. |
| Keyboard and accessibility | Semantic labels, buttons, focus styles, Escape, and roster ArrowUp/ArrowDown/Home/End handlers are present. Full keyboard traversal and VoiceOver were not manually verified. |
| Reduced motion | A `prefers-reduced-motion: reduce` rule removes transitions. It was not manually verified with the OS accessibility setting enabled. |

A resumed offline `cargo metadata` attempt could not complete because `async-channel v2.5.0` was not present in the local registry cache. No network fetch was attempted. The packaged Tauri build had already completed; this only limits the fresh transitive Rust metadata/license audit in this session.

## Dependency and licensing inventory

### Direct npm dependencies

| Package | Version | License |
|---|---:|---|
| `@tauri-apps/api` | 2.13.0 | Apache-2.0 OR MIT |
| `lucide-react` | 1.96.0 | ISC |
| `react` | 19.3.1 | MIT |
| `react-dom` | 19.3.1 | MIT |
| `@tauri-apps/cli` | 2.13.1 | Apache-2.0 OR MIT |
| `@types/react` | 19.3.4 | MIT |
| `@types/react-dom` | 19.3.0 | MIT |
| `@vitejs/plugin-react` | 6.4.0 | MIT |
| `typescript` | 7.1.2 | Apache-2.0 |
| `vite` | 8.4.5 | MIT |

The installed npm tree contains 29 package manifests: 18 MIT, 3 Apache-2.0, 3 Apache-2.0 OR MIT, 2 ISC, 2 MPL-2.0, and 1 BSD-3-Clause. Exact package versions are locked in `package-lock.json`. The MPL-2.0 packages are `lightningcss` and its Darwin arm64 binding; they are build tooling.

### Direct Rust dependencies

| Package | Version | License |
|---|---:|---|
| `tauri` | 2.13.1 | Apache-2.0 OR MIT |
| `tauri-build` | 2.8.1 | Apache-2.0 OR MIT |

The Tauri Rust lockfile pins the transitive graph. A complete transitive Cargo license report remains outstanding because the local cache did not contain `async-channel v2.5.0`; do not infer a complete Rust license clearance from the direct-dependency table.

## Security and isolation

The Tauri capability file grants the single `main` window no plugin permissions. The app registers only `prototype_startup_epoch_ms`. The content security policy restricts scripts, styles, images, fonts, connections, and embedded objects. There is no filesystem, shell, credential, or runtime plugin bridge. Fixture records live in `src/fixtures.ts`, not production data files.

## Proposed production runtime integration

1. Keep the current runtime process, SQLite database, provider framework, authorization, and SwiftUI checkpoint intact until the frontend is separately accepted.
2. Add a small Rust Tauri adapter that calls the existing versioned local IPC protocol. The runtime already exposes an authenticated Unix-domain socket, protocol version 1, a 1 MiB frame limit, request IDs, and a local 256-bit token. The token remains in the Rust host/runtime path; it is never exposed to React.
3. Reuse the typed protocol operations already present for teammates, conversations, messages, retry/regeneration, stop, and per-message watch/revision. The existing Rust `IpcClient` in `crates/runtime/src/client.rs` implements the token-authenticated request path. Prefer extracting that client and its protocol dependency into a small reusable crate if linking the full runtime crate would bring backend/provider coupling into the Tauri binary. The Tauri process remains a client; it does not instantiate a second runtime or own durable state.
4. Expose only typed, bounded Tauri commands for the UI actions approved by the runtime contract. Bridge message revisions to scoped Tauri events and reload persisted state after reconnect; never create a parallel JS source of truth. The runtime remains responsible for durable message state and authorization decisions.
5. Route provider credential updates only through the existing typed runtime operations and Keychain-backed path. Redact request data and avoid logging secret-bearing command arguments. Do not add filesystem or shell capabilities to the webview.
6. Integrate objective/activity operations only through the already-supported runtime protocol, displaying actual runtime events and persisted evidence. Keep unsupported general-purpose execution visibly unavailable.
7. Add bridge contract and process-level tests before production frontend cutover; verify cancellation, reconnect/recovery, concurrent conversations, provider errors, and authorization boundaries against an isolated runtime.

## Remaining acceptance items

- Investigate the light selected-row rendering mismatch.
- Review both screenshots at the same selected window dimensions.
- Manually verify resizing, keyboard navigation, and reduced-motion behavior; complete a VoiceOver pass.
- Complete the transitive Cargo license inventory when the offline crate cache is available.
- No production frontend cutover, merge, or runtime integration has been performed.

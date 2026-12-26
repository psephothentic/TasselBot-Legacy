# Mission 04.6B — Runtime integration and interaction update

**State:** runtime-backed frontend implementation is packaged and launched for manual review. Visual and interaction acceptance remains open. No merge or production cutover was made.

## Current packaged application

- Branch: `codex/04.6-tauri-frontend-transition`
- Source base: `05d8804` (`Redesign the native teammate workspace shell`), with uncommitted Mission 04.6B work.
- Bundle: `/Users/robin/Documents/Development/TasselBot/builds/mission-04.6-tauri/cargo/release/bundle/macos/TasselBot.app`
- Bundle ID: `com.tasselbot.desktop.prototype` (kept separate from the SwiftUI checkpoint).
- Executable: `Contents/MacOS/tasselbot-desktop-prototype`, arm64.
- Bundle modified: 2026-12-24 05:54:04 IST.
- Executable SHA-256: `71f036e7c11a201bcdcb1f4797cfc2333fb51cd040ab40e356c7c3e90b07ef4b`.
- Sorted bundle-tree manifest SHA-256: `4eca59f85dca405a19a4c19af632357c7f779f19a51c61a9ea39ecbf7293a847`.
- Tauri-reported bundle size: 11.85 MiB.
- `codesign --verify --deep --strict` passed. The bundle uses the local ad-hoc identity and is not notarized.
- The embedded runtime paths resolve to the existing `runtime-data` and `runtime-data/run/runtime.sock` paths.

The exact packaged bundle was sent to LaunchServices by absolute path. `open` returned 0, and read-only process inspection showed a live process executing this bundle’s exact executable. An older process for `TasselBot Prototype.app` was also present from an earlier build; it was not used as current evidence.

## Implementation changes

### Avatar geometry and motion

Old Tassel’s `packages/core/src/avatars/tassel-avatar.ts` defines an optical eye center per silhouette. Its `tassel-avatar.tsx` uses symmetric rounded-pill eyes with 6.5 × 17 units and a 7.5-unit half-spacing in a 100-unit shape coordinate space. TasselBot retains its seven current silhouettes and palette, maps optical centers per silhouette, and scales that geometry into its 64-unit view box: 4.2 × 10.9 eye pills and 4.8-unit half-spacing. The asymmetric twin silhouette receives a small horizontal optical adjustment. The mouth is outside the blink transform so idle blinking only affects the eyes.

Idle blink and subtle float, thinking gaze, working motion, waiting cue, speaking expression, and state crossfade use CSS animations and transitions. The existing shared `IntersectionObserver`, document visibility listener, and reduced-motion preference handling pause motion offscreen, while hidden, and when reduced motion is selected. Runtime activity labels continue to derive from persisted teammate and conversation state; only the editor’s labeled preview uses preview state.

### Conversation rendering and scroll behavior

- Transcript rows render persisted `MessageRecord` values with selectable text, safe Markdown for completed responses, status, model attribution, retry/regeneration lineage, and contextual Copy/Stop/Retry/Regenerate actions.
- During streaming, the response is rendered as selectable plain text with a small caret and “Responding” status. Markdown parsing runs after terminal status, avoiding repeated full-document parsing for every streamed revision.
- Fixed the message entrance selector to match the `data-arrival` attribute emitted by `MessageItem`. Older-page inserts do not receive arrival motion.
- A single transcript container owns scrolling. It saves per-conversation offsets, follows new content only when the reader was already near the end, and preserves the viewport anchor while older pages are prepended.
- The transcript `ResizeObserver` now attaches when the first `.message-stack` appears. Before this change, an empty transcript caused the effect to return permanently and streamed growth could not maintain the bottom anchor.
- Composer drafts remain editable while a response streams; the stop control is separate, and Command-period stops the current response as in SwiftUI. The stop slot expands to its actual button width to avoid overlap.
- Selection/page epochs and message revisions reject late results. On runtime-instance change, even a read initiated by pagination refreshes the newest authoritative page and discards prior-instance messages. A regression test covers restart during pagination.

### Runtime boundary

The Tauri host exposes named commands that call the existing Rust `IpcClient` and authenticated local IPC protocol. Credential handling, provider routing, durable records, teammate authorization, objective state, and execution boundaries remain in Rust. React has no generic IPC endpoint and no filesystem, shell, or credential plugin.

The disconnected fixture message/teammate store is removed. Conversation, teammate profile/avatar, per-teammate model override, provider, and supported marker-objective/activity actions use runtime records. Computer use, routines, and integrations remain visibly marked “Not implemented.” No runtime capability is presented as operational without a supporting protocol operation.

## Verification evidence

| Check | Evidence |
|---|---|
| Frontend tests | `npm test`: 25 passed, 0 failed, including authoritative refresh, runtime restart during pagination, scroll anchor, avatar mapping, guarded message actions, and explicit unsupported capability tests. |
| TypeScript and production frontend build | Tauri `beforeBuildCommand` ran `tsc --noEmit` and Vite production build successfully. 2,267 modules transformed; JS 304.45 kB (91.73 kB gzip), CSS 54.75 kB (9.85 kB gzip). |
| Rust formatting | `cargo fmt --all --check` passed. |
| Rust tests | `cargo test --workspace`: 98 passed, 0 failed (2 protocol, 85 runtime unit, 1 IPC integration, 10 process-level end-to-end). The end-to-end set includes stream, cancellation, retry, and runtime recovery. |
| Strict Clippy | `cargo clippy --workspace --all-targets -- -D warnings` passed; the isolated Tauri host also passed `cargo clippy --all-targets -- -D warnings`. |
| Runtime health / authenticated IPC | Read-only IPC smoke check returned protocol 1, database schema 3, and 0 persisted teammates. No names or credentials were printed. |
| Free-only route | Runtime reported 0 connected free-only connections and no explicit free-only main route. No model request or paid inference was made. |
| Package signature | Deep strict code-signature verification passed. |
| LaunchServices | Exact absolute bundle path opened successfully; the process table identified the current executable path. |

## Manual acceptance limits

The current runtime has no persisted teammates, so this package opens against a real empty workspace. No test teammate or conversation was added directly to the user’s durable database. Teammate creation/customization, conversation persistence, cancellation, and streaming are connected to the runtime through the UI and typed host, while persistence/stream/cancel/restart behavior is covered by Rust end-to-end tests. The visible UI flows could not be operated in this environment.

`/usr/sbin/screencapture -x` returned `could not create image from display`. A System Events window query returned macOS error `-10827`. No security setting was changed, and neither capture nor launch was retried. No current screenshot or visual GUI interaction result is claimed. For manual review, open this exact path through Finder:

`/Users/robin/Documents/Development/TasselBot/builds/mission-04.6-tauri/cargo/release/bundle/macos/TasselBot.app`

No free-only model route is connected, so live streaming inference could not be exercised without changing provider setup. The deterministic runtime end-to-end tests passed without paid inference. Visual comparison, VoiceOver interaction, appearance switching, avatar state transitions in the packaged window, resize/fullscreen, composer operation, teammate creation, persistence after app restart, and live runtime-backed inference remain founder/manual acceptance items.

No screenshot, startup latency, frame-rate, or memory result is claimed from this run. No runtime Rust implementation or SwiftUI checkpoint was modified; no paid inference, merge, or production frontend cutover occurred.

# Mission 04.6B — Motion, Interaction and Performance

> **Current status:** The implementation and verification below were superseded by the runtime-backed update in [mission-04.6b-runtime-integration.md](mission-04.6b-runtime-integration.md). This original report describes the earlier fixture-only package; its package hash, screenshots, interaction claims, and statements that no runtime integration occurred do not describe the latest build.

**Review state:** the isolated Tauri frontend has been rebuilt around screenshot 07 as the single current visual target. Founder visual acceptance remains open because this session cannot capture the packaged app display. The other 19 archive images remain deferred targets. No production frontend cutover or runtime integration was performed.

## Source and package

- Branch: `codex/04.6-tauri-frontend-transition`
- Branch base: `05d8804` (`Redesign the native teammate workspace shell`)
- App source: [desktop/tauri-prototype](../../desktop/tauri-prototype/README.md)
- Package: [TasselBot Prototype.app](</Users/robin/Documents/Development/TasselBot/builds/mission-04.6-tauri/cargo/release/bundle/macos/TasselBot Prototype.app>)
- Bundle ID: `com.tasselbot.desktop.prototype`
- Executable: `tasselbot-desktop-prototype` (arm64)
- Bundle and executable filesystem modification time: 2026-12-24 03:20:18 IST (filesystem metadata, not a signed build-provenance timestamp).
- Executable SHA-256: 45714d0990724f60f136b8e15ca9bcbfaff45239705d5e4efd5d034d7850d035
- Bundle size reported by Tauri: 9.64 MiB.
- Signing: Tauri ad-hoc identity “-”; deep strict code-signature verification passed. No Apple Developer identity or notarization credentials were configured.
- The branch contains uncommitted Mission 04.6B work; no commit or merge was made.

The frontend separates shell state, sidebar and roster rows, conversation header/canvas, message presentation, composer, teammate avatar/context panel, dialogs, reducer-owned fixture state, semantic tokens, and CSS motion. The default window is 1388 × 976 px to match the visible desktop window in screenshot 07. Its target composition is a 378 px sidebar, 575 px conversation column, and 435 px context panel. The exact primary target measurement is in [the screenshot-driven reconstruction brief](../design/mission-04.6b-primary-workspace-reconstruction.md); the earlier [layout proposal](../design/mission-04.6b-layout-proposal.md) is explicitly marked as superseded. Old Tassel source and assets were not copied or modified.

Nine visible teammate rows, their distinct authored SVG avatar silhouettes, the primary conversation, attachment card, illustrative calendar preview, and routine rows are local fixture data. The calendar/routine content is visibly labelled illustrative. Composer submissions are labeled local previews, exist only in memory, and do not trigger replies. Creation, attachments, voice, sharing, settings, computer access, and routines are disabled or absent. No model inference, provider, objective, credential, or production IPC is connected. Appearance choice is local and resets on restart.

## Verification evidence

| Check | Result |
|---|---|
| `npm test` | **18 passed, 0 failed** (11 design/security/motion contracts, 5 fixture-state checks, and 2 scroll-anchor checks). |
| Tauri release package | **Passed.** Tauri ran `tsc --noEmit`, Vite 8.4.5 production build, Rust release compilation, and macOS `.app` bundling using the existing project-local toolchain. |
| Frontend output | index-D4rfuXy5.js 255.21 kB (79.64 kB gzip); index-B_wqghSZ.css 29.23 kB (6.28 kB gzip). |
| `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | **Passed.** |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **Passed; 0 tests are defined** in the isolated Tauri host crate. |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | **Passed.** |
| Capability/CSP source review | Single `main-window` capability has `permissions: []`; CSP restricts scripts, styles, images, fonts, connections, objects, base URI, and form actions. No inline style attributes were found in the frontend source. |
| Package identity | Read-only bundle inspection confirmed the expected Tauri bundle ID and executable hash above. |

The app registers one prototype-only command, `prototype_startup_epoch_ms`, which returns a process-start timestamp. There are no Tauri plugins or filesystem, shell, network, credential, or TasselBot-runtime permissions. Startup errors are rendered as React text nodes.

## Launch, motion, interaction, and performance evidence

### LaunchServices and packaged bundle

The final bundle is at:

/Users/robin/Documents/Development/TasselBot/builds/mission-04.6-tauri/cargo/release/bundle/macos/TasselBot Prototype.app

Its Info.plist points to the existing arm64 executable named tasselbot-desktop-prototype. The bundle identifier is com.tasselbot.desktop.prototype. The executable is present and executable, and codesign --verify --deep --strict reports the bundle valid on disk and satisfying its designated requirement.

LaunchServices lists this exact bundle path and identifier. A read-only `lsregister -lint` check exited successfully. One exact-path `/usr/bin/open -n` launch returned exit code 0 and created PID 77338 at 2026-12-24 03:21:51 IST. That process uses the bundle executable named above and remained alive with WebKit GPU, WebContent, and Networking processes during the memory sample. The older pre-rebuild PID 70048 was excluded from the sample and then closed; PID 77338 remained. No old process or old screenshot is counted as verification of this build.

The package was signed with Tauri’s ad-hoc identity. Deep strict signature verification passed. The signature is for local integrity checking; it does not provide distribution notarization. Tauri skipped notarization because no Apple signing credentials were configured. No LaunchServices database reset, Gatekeeper override, quarantine removal, macOS preference change, sandbox disablement, crash-reporting change, or Chrome launch was performed. The earlier LaunchServices errors did not reproduce after this rebuild; their original cause was not established. Tauri documents local signing mode in its [macOS code signing guide](https://v2.tauri.app/distribute/sign/macos/).

The packaged app process and WebKit helpers were verified, but a display capture could not be created: `/usr/sbin/screencapture -x` returned `could not create image from display`. No screenshot, video, visible-state inspection, or GUI interaction result is claimed. The exact app path above is available for manual review.

### Attached-footage analysis and motion reference map

| Source | Verified observation | Mission 04.6B mapping |
|---|---|---|
| Official “Point Grok Bot at anything on your screen” video (44.8s, 1920×1080, 30fps) | At 12.5–14.5s, sampled at 10fps, the floating panel is already open. Its assistant status changes from “Working in Origin” to “Working in Linear” around 12.9s. A complete response is visible by 13.2s and remains unchanged through 14.5s; sampled frames show no incremental text reveal. The shell has close and overflow controls, centered bot identity, a right-aligned user message, status row, and bottom composer. | Use the activity label as a status hierarchy reference. Do not copy the floating panel geometry into TasselBot’s workspace or infer streaming cadence from this edited clip. |
| Official “Introducing Grok Bot 1.0” video (79.25s, 1280×720, 30fps) | At 7.5–8.75s, sampled at 4fps, a voice control pill grows slightly while a blue avatar, dotted waveform, settings, chat, microphone, and red end control are shown. At 9s it cuts to oversized title typography. The voice panel returns at 10.25s with a complete outgoing text message. The avatar mark changes appearance between samples. | The voice pill and avatar/waveform are visual language references only. The title cut and composited scene break continuity, so no exact easing, product trigger, or control-entry duration is claimed. |
| Official “Grok Bot can now build and deploy apps…” video (23.4s, 1920×1080, 30fps) | Branded montage with build/coding imagery, product shots, result imagery, and an outro. | Promotional edits establish broad feature themes; they are not evidence for UI transition or response timing. |
| Official “Introducing Grok Bot” video (106.0s, 1280×720, 24fps) | Predominantly cinematic and promotional footage. No continuous, inspectable app interaction sequence was found in sampled scenes. | No motion behavior is derived from this video. |
| Charlie Chang “The ONLY Grok Bot Tutorial You Need 2026” (840.66s, 854×480, 23.976fps) | Third-party walkthrough footage shows a dark interface, roster and conversation. At about 180s a Settings panel has General, Computer, Usage & Billing, and Updates tabs; sampled integration choices change to a Gmail-added card around 204.25s. Around 589s, a Marketplace detail panel for `dr eggbot` shows Instructions, Memories, Skills, Routines, Integrations, and Import Bot. These states are separated by cuts; no dependable avatar-editing or easing sequence is shown. | Useful for real interface hierarchy and content relationships, not an official source for Grok’s motion details. No precise animation timing is inferred. |
| Grok Bot official product page | Supported page integration still exposes “Watch the film” at 0:00 / 0:00. | The supplied clips were inspected instead; website playback is no longer a blocker. |
| GrokBot_UI.zip | Archive contains 20 still images; screenshot 07 remains the current workspace target. | Still references establish geometry and state placement, not interaction timing. |
| Old Tassel source | Apache-2.0 project. `tassel-avatar.css` uses distinct idle/thinking/working/speaking/waiting cues; `logo-avatar.css` keeps idle still, layers state changes, and fades those layers over 180ms. `use-avatar-motion-visibility.ts` shares one IntersectionObserver and responds to document visibility and reduced-motion changes. `sync-avatar-animations.ts` aligns infinite CSS loops to a shared clock. | Preserve TasselBot’s independently authored silhouettes. Keep motion in CSS and use shared visibility/reduced-motion observation; no Old Tassel assets or components were copied. |

The video tool returned sampled timestamped stills, not continuous source-rate playback or audio analysis. Sampling reached 10fps on the key floating-panel interval and 4fps on the voice-control interval; it did not decode every 24–30fps source frame. Promotional editing, title cards, zooms, and compositing prevent assigning observed changes to native interaction animation. Audio was not analyzed. Exact Grok easing, interruption behavior, natural avatar blink cadence, teammate editing, settings transitions, and native inspector motion remain unknown.

Old Tassel’s avatar families differ by design: the Tassel avatar can blink and float at idle, while the Rakazo logo avatar intentionally holds idle still. Those are engineering examples, not claims about Grok’s proprietary motion.

| Interaction concern | Footage evidence | Engineering decision |
|---|---|---|
| Avatar shape/expression | Promo frames show a small blue rounded mascot with two white vertical marks in the voice pill; other title-card mascots include rounded, cloud-like, heart, and drop silhouettes. The blue mark changes subtly between samples, but no natural idle blink can be isolated from compositing. | Keep the original TasselBot silhouettes and state cues. Treat any local movement as an authored fixture animation, not a traced Grok motion. |
| Sidebar selection/hover | The screen-target clip shows a blue outline around a selected Slack message before the Grok overlay appears. The purple sidebar belongs to Slack, not Grok Bot. | Do not reuse the target-app row or selection styling as evidence for Grok’s own sidebar. |
| Pending and response | A three-dot cue accompanies the “Working in …” status; a fully composed answer appears at 13.2s and does not change in sampled frames through 14.5s. | Keep activity state distinct from message content. Do not call the promo clip proof of streamed response text. |
| Composer and voice controls | The voice pill displays an avatar, dotted waveform, settings, chat, mic and end controls. The message composer remains at the panel bottom. The user text is fully present when the panel is shown again. | Use control hierarchy as a reference only. Attachment, voice, streaming and runtime activity are not implemented in this isolated fixture. |
| Menus, dialogs and inspector | The footage shows close and overflow buttons but does not open the overflow menu. The tutorial shows settings and Marketplace detail panels as static/cut states; it does not provide a reliable native inspector animation. | Keep timing and easing sourced from TasselBot’s own tokens and Old Tassel engineering patterns. |
| Teammate creation/customization | The tutorial exposes a Marketplace detail panel with configuration sections and an Import Bot control, but does not show avatar creation or editing as a continuous sequence. | No creation or customization animation is inferred from the clips. |
| Scroll and message arrival | The screen-target and tutorial footage use reframing and cuts; no continuous transcript scroll or streaming sequence is visible. | Preserve source-level scroll anchoring and avoid fabricated streaming motion. |

The primary workspace fixture explicitly assigns idle, thinking, working, speaking, waiting, and complete states. Each avatar is tagged as fixture activity, and its roster accessible name says “fixture only.” No state is sourced from Rust or presented as runtime-derived. No artificial model streaming, tool calls, approvals, or completed work were added.

| Implemented state or interaction | Motion mapping |
|---|---|
| Idle avatar | Identity-seeded CSS blink periods and sub-pixel idle float. |
| Thinking | Small gaze shift with a restrained opacity/scale cue. |
| Working | Small body bob and a low-contrast rotating outline. |
| Speaking | Small mouth stroke with subtle scale motion. |
| Waiting | Slow pulse cue. |
| Complete | Single check-mark entrance. |
| Roster, buttons, composer actions | Existing background and focus changes remain; send/mic controls now crossfade and scale in a stable slot. |
| Inspector | Reuses the intended 180 ms opacity/translate entry and exit. Grid-track animation was removed. |
| Menu and dialogs | Existing menu is now reachable in the header. Menus and dialogs retain their nodes through a 150–180 ms exit, then unmount. |
| Message | Only a locally submitted fixture message receives an entrance transition. There is no streaming backend, so no simulated stream animation is shown. |
| Attachment | The fixture attachment remains static; attachment upload is disabled and receives no fake interaction feedback. |

The 150–180 ms durations and easing values are TasselBot interaction choices, not measurements copied from Grok Bot. The supplied official footage shows broad voice-overlay and pending/answer states, but does not establish reliable native easing or interruption behavior.

### Glitch root causes and source-level resolutions

| Surface | Source evidence / reproduction route | Resolution | Live packaged check |
|---|---|---|---|
| Teammate/conversation switching | ConversationCanvas retained one Composer instance while its conversation prop changed, so local draft state survived the switch. | Key the Composer by conversation ID; returning to a conversation starts with its own draft. | Regression covered by source structure and reducer tests; not exercised in the visible app. |
| Transcript scroll and anchoring | A passive effect assigned scrollTop = scrollHeight after every message-count or conversation change. This jumped a reader away from older messages and could flash the prior scroll position before the effect. | Use a layout effect, restore a per-conversation scroll offset, and follow new messages only when the reader was already near the end. | Pure scroll-anchor regression tests pass; live scrolling remains unverified. |
| Sidebar scroll/search | Source has a bounded, min-height-zero overflow container and keyboard navigation over the filtered rows. No reproducible code defect was found in those paths. | Memoized sidebar and stable state handlers reduce unrelated render work. | No GUI interaction pass. |
| Resize/fullscreen and inspector | Workspace transitioned grid-template-columns, forcing layout throughout the panel animation. At wide sizes the inspector insertion also moved the conversation column. | Remove the per-frame grid-track transition. Keep the 1220 px overlay breakpoint and animate the inspector with opacity/transform; collapse the reserved column once after exit. | No live resize/frame-capture pass. |
| Inspector animation/focus | The CSS referenced context-panel-enter, but no such keyframe existed. React removed the panel immediately on close, and focus could remain on a removed control. | Correct the keyframe name, retain the inspector through its exit, and return focus to the header toggle on close. | Source and build checks pass; visible behavior unverified. |
| Composer typing/expansion | Draft stayed across selections; the send/mic control switched by unmounting one button and mounting the other. | Key the draft by conversation; keep both controls in one slot and transition visibility, opacity, and transform. The textarea still grows through CSS field-sizing rather than synchronous JavaScript layout reads. | Build check passes; typed and multiline interaction not manually exercised. |
| Menu/popover | ActionMenu existed but was not mounted anywhere. Its close path removed the menu immediately. Tab handling then filtered out the trigger before using it as the focus-order anchor, so focus could fall to the document body. | Mount Conversation options in the existing header actions, retain the menu through exit, include the trigger in tab-order calculation, and skip inert/hidden controls. Escape and outside-pointer close return focus to the trigger. | Regression contract passes; menu position and key interaction remain visually unverified in the packaged window. |
| Dialog exit and focus | Dialog used `useExitPresence` plus a second close timer. Close notification could race panel unmount and focus restoration. | Use the exit-presence hook as the only timer, notify close after exit, and set the closing dialog inert and aria-hidden. Reduced-motion exits immediately. | Regression contract passes; live focus cycling and dialog transition remain unverified. |
| Appearance | Theme is selected locally and applied to the root in a layout effect. No source cause for theme flicker was established. | Keep the immediate semantic palette swap rather than animate the whole surface tree. | Light/dark was not visibly checked in the packaged app. |
| React rerenders | Root state updates recreated the message list/set and callbacks; roster/message children could be revisited on unrelated state changes. | Memoize local message derivations, callbacks, sidebar, roster rows, avatar, and message items. Avatar motion has no timer or requestAnimationFrame loop; one shared IntersectionObserver pauses offscreen or hidden-page motion. | No React Profiler/WebKit timeline was available, so reduced render counts and frame pacing are not numerically measured. |

The project exposes a two-requestAnimationFrame data attribute named `data-webview-first-frame-ms`. It is a WebView frame proxy measured from the Rust process-start timestamp, not a native AppKit window-visible or compositor-presented frame. LaunchServices opened the package, but this value could not be read because display capture and GUI automation are unavailable in this environment. The prior one-RAF callback was removed because it ran before a guaranteed rendered frame.

### Measured build evidence and limits

| Measurement | Result |
|---|---:|
| Vite production build time in the final Tauri build | 131 ms |
| Transformed frontend modules | 2,261 |
| JavaScript asset | 255.21 kB; 79.64 kB gzip |
| CSS asset | 29.23 kB; 6.28 kB gzip |
| Signed .app bundle | 9.64 MiB |
| Deep strict bundle signature verification | Passed |
| LaunchServices process startup | Exact bundle opened successfully; PID 77338 created at 03:21:51 IST |
| 15-second idle RSS sample, app plus three WebKit helpers | 159.3 MiB min / mean / max across 15 one-second samples |
| Visible startup / first frame | Not measured; display capture returned `could not create image from display` |
| React commit-duration profile / WebKit frame pacing | Not measured; no usable app or inspector session |
| Active peak memory | Not measured; the idle RSS sample is not an interaction peak |
| Long conversation rendering and resize drops | Not measured in a visible window |
| Fullscreen, VoiceOver, reduced-motion, theme, menu, and inspector interactions | Source changes and unit contracts only; live accessibility/interaction checks remain open |

The launch and idle RSS figures measure this packaged process after startup, not interaction performance. They do not establish visible first-frame latency, active peak memory, frame rate, or memory during resize or long conversations. No performance claim is inferred from bundle size.

## Dependencies and licensing

No npm dependency or Cargo dependency was added for Mission 04.6B. Versions remain pinned in the existing lockfiles.

| Direct npm package | Version | License |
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

The existing npm tree has 29 package manifests: 18 MIT, 3 Apache-2.0, 3 Apache-2.0 OR MIT, 2 ISC, 2 MPL-2.0, and 1 BSD-3-Clause. The MPL-2.0 packages are `lightningcss` and its Darwin arm64 binding, used by the build tooling. The isolated host's direct Rust packages remain `tauri` 2.13.1 and `tauri-build` 2.8.1 (Apache-2.0 OR MIT). The prior Mission 04.6 note about a missing cached crate and incomplete transitive Cargo license report remains applicable; no full transitive Rust license clearance is claimed here. Old Tassel's root project license is Apache-2.0; only its architecture was referenced.

## Reference maps

- [Dimensioned layout and screen map](../design/mission-04.6b-layout-proposal.md)
- [Old Tassel-to-TasselBot component and motion matrix](../design/mission-04.6b-component-matrix.md)
- [Grok Bot capability matrix and current TasselBot roadmap mapping](../design/mission-04.6b-capability-matrix.md)

## Remaining acceptance items

- Capture the displayed workspace and interaction sequences in a GUI session that permits screen capture. The exact package is running, but the current environment’s `screencapture` command could not create an image.
- Run interactive VoiceOver and reduced-motion checks, and inspect popover placement, light/dark switching, resize/fullscreen, composer and inspector transitions in the packaged WebKit window.
- Measure visible first WebView/AppKit frame, React commits, frame pacing, resize behavior, long-conversation scrolling, and active peak app-plus-WebKit-helper memory. The available 15-second idle RSS sample does not cover interaction peaks.
- Founder visual and interaction review remains open before runtime integration or production frontend replacement.

No paid inference, production Rust runtime connection, backend modification, merge, or Mission 04.7 work occurred.

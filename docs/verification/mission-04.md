# Mission 04 acceptance evidence

The baseline was `5096384db11f9afc23f797a6a4f4d642dce7acb2`, the merge commit for [PR #9](https://github.com/psephothentic/TasselBot/pull/9). Follow-up work is on `codex/04-native-teammate-experience` and remains part of draft PR #10. Native runs used arm64 macOS 27.3 and Swift 6.4.4. The final UI evidence comes from the packaged release configuration opened by exact bundle path through LaunchServices, with an isolated runtime/socket under `/private/tmp/t4verify2`. Follow-up UI requests used a local loopback model fixture only.

## Automated verification

- Rust formatting, strict workspace Clippy with all targets, and all 98 Rust tests pass. This preserves the previous 97-test suite and adds the paged conversation process regression.
- The process conversation test drives concurrent authenticated Unix socket clients through real HTTP SSE parsing. It verifies streaming persistence, model attribution, changes during inference, durable cancellation, retry lineage, interrupted stream recovery, runtime restart and preserved history.
- The process test now reads bounded pages from two interleaved conversations and checks runtime-instance snapshots, page boundaries and archive state. Swift state tests cover stale selection/page rejection, authoritative empty refresh, pagination cursor advancement across duplicate rows, archival, cancellation, and restart replacing a higher local revision with the persisted interrupted state.
- Schema 1 and 2 upgrades preserve existing data. An injected schema 3 DDL collision rolls back the upgrade and preserves the prior schema version. A database with a future version is rejected.
- Provider recovery injects a credential write that takes effect and then reports failure, followed by failure restoring the old credential. The pending journal blocks route activation while recovery fails. Reopening after faults clear restores both prior configuration and credential and removes the journal. Recovery evidence comes from a fault-injected credential store. Native Keychain CRUD is covered separately.
- Swift Testing passes 10 tests across conversation snapshots and Markdown parsing. The native app builds in debug and release and the repository packaging script produces an unsigned development bundle.

## Conversation consistency

- Each paged Rust read returns the conversation, runtime instance ID, current transcript page and `has_older` from one serialized store read. Swift rejects a page when its conversation, runtime instance, request token or cursor no longer matches the active window.
- Passive transcript refresh keeps older pages only while the authoritative latest page remains an exact suffix. An authoritative empty response or runtime change clears stale messages. A changed authority accepts lower persisted revisions after restart.
- Pagination requests are cancelled logically by advancing the request token when selection or authority changes. Older rows are deduplicated by ID, and a server page advances the cursor even when every row is already present locally.
- The native fixture presented 1,000 durable benchmark messages as 32-message pages. A switch from an active response to another conversation did not expose the response in that other transcript. Returning to the original conversation restored its stream. Cancelling it persisted `cancelled` at revision 78; SQLite showed the partial assistant body remained. A separate selected fixture conversation was archived, showed its archived state in the refreshed list, and became read-only in the transcript.
- Restart recovery is verified in the Rust process fixture with a real runtime exit and restart. The new runtime instance ID invalidates prior page tokens; history and interrupted message state load from the durable store.
- Loading an older page now defers scroll-anchor restoration until SwiftUI has inserted the prepended lazy rows. The request token is rechecked before restoring the anchor. In the packaged app, loading an older page near scrollbar value 0.002 kept “Benchmark request 485” and “Benchmark reply 485” at the same visible anchor after the 32 older messages were inserted; the scrollbar then reported 0.527.

## Native appearance and rendering

The packaged conversation displays nested ordered and unordered lists, a Markdown table with column alignment, and a fenced Swift code block. The accessibility tree exposes table columns and cells, the language label and code contents; the code copy control is separately named. Links are parsed as text only for web destinations.

The final packaged release configuration was captured in both system appearances at 1800 × 1144 pixels. Dark appearance was restored after capture:

![TasselBot conversation in Dark appearance](mission-04/conversation-dark.jpg)

![TasselBot conversation in Light appearance](mission-04/conversation-light.jpg)

Reduced Motion was enabled during a packaged interaction. Instrumented presentation events reported `reduce_motion=true`, and the latest-message action recorded the immediate-scroll branch. With Reduce Motion off, the same action recorded the animated branch. The OS setting is now restored to off.

VoiceOver was enabled while navigating the native workspace, focusing the composer, starting a real incremental loopback response, switching conversation, archiving through the keyboard menu action, returning to the stream and cancelling it. Semantic roles and accessible names were inspected. The screen-reader announcement hook posts completion and cancellation status through AppKit. Audible speech and exhaustive rotor traversal were not verified: the computer audio recorder reports that this session's model does not support audio input. VoiceOver is restored to off.

## Measurements

| Measurement | Observation |
| --- | --- |
| First window-backed draw | 118.95 ms median across 4 successful instrumented cold-run samples; range 118.19–120.56 ms |
| First-frame milestone | AppKit `will_finish_launching` to the first non-empty `NSView.draw` attached to the window |
| Native app peak resident set | 183,074,816 bytes (174.5 MiB) in one run after opening the 1,000-message history and paging through the benchmark transcript |
| Runtime process start to first successful health response | 108 ms in the final debug process fixture; 39.4 ms in a packaged live check |
| Runtime recovery after forced process exit | 28 ms to successful health response in the process fixture |
| Four-message transcript read | 0.760 ms over IPC in the process fixture |
| First 32 messages from a 1,000-message transcript | 0.26 ms median and 0.38 ms p95 across 25 IPC requests |
| Concurrent first persisted deltas | Both visible within 48 ms when two short loopback fixture turns were submitted |
| Persisted stop round trip | 3 ms in the process fixture |

The draw measurement excludes process creation and compositor presentation; no WindowServer-presented-frame timing is claimed. `xcrun --find xctrace` reports that Instruments' `xctrace` utility is not installed. The memory value is a process peak, not a claim about whole-machine memory. The runs use a deterministic fixture, not paid inference. No paid inference was used during follow-up verification.

## App launch investigation

Three direct-child starts of `TasselBot.app/Contents/MacOS/TasselBotDesktop` crashed on 22 December. All three reports show `SIGABRT` in `HIServices` at `___RegisterApplication_block_invoke` / `_RegisterApplication`, reached through `GetCurrentProcess` during AppKit menu-bar initialization, before the first SwiftUI window. Each report marks the process `procRole=Unspecified`, has an exited transient parent, and lists ChatGPT as the responsible process. The GUI bootstrap domain itself is present as an Aqua session. The reports contain only `abort()` and omit the process environment, so they do not expose the underlying HIServices error or identify a missing environment variable.

The root cause was the UI verification harness: it used Python `subprocess.Popen` to start the GUI Mach-O directly from the transient sandboxed Codex execution context, bypassing LaunchServices. The child therefore ran in that restricted process context with an unspecified application role. After the app was quit and CUA reported that the bundle had no eligible running process, a path-specific cold LaunchServices launch opened the same bundle and reached “Runtime connected” without another crash report. This confirms the failure was in the harness launch context, not the packaged app's normal launch path. A lower-level sandbox denial cannot be claimed: the crash report has no such detail, and unified-log inspection is unavailable inside the sandbox. Native UI verification now uses the exact bundle path through LaunchServices only.

The bundle declares `com.tasselbot.desktop`, `TasselBotDesktop`, macOS 13 minimum, and the isolated fixture socket in `TasselBotRuntimeSocketPath`. It has no quarantine attribute and uses an ad-hoc signature without a Team ID. `codesign --verify --deep --strict` reported a missing sealed resource record and `spctl --assess` returned a Code Signing subsystem error. These checks did not prevent the successful LaunchServices launch and do not explain the `_RegisterApplication` crashes. No security controls were disabled. A matching persistent entry was not visible in `lsregister -dump`; the cold path-targeted LaunchServices open is verified, but persistent registration is not claimed.

The GUI app inventory contains three copies with the same bundle ID, so bundle-ID-only automation is ambiguous. Native verification used the exact app path.

## Remaining limits

- VoiceOver keyboard interaction, names and roles were checked, but spoken output could not be heard or exhaustively checked in this session because loopback audio capture is unsupported by the active model.
- The app was verified as an unsigned development bundle. A valid developer-signed distribution package and its Gatekeeper acceptance were not established in this environment; security checks were not bypassed.
- First-frame timing ends at the instrumented AppKit draw callback. Compositor presentation timing was not measured because `xctrace` is unavailable.
- The native Settings workspace accurately labels providers and routes that lack a consumer. Approval-model and media routes are configurable, while marker approvals use the deterministic broker and native chat has no media-generation consumer.
- Old Tassel source was unavailable in the supplied Development workspace. The Mission 04 architecture record documents the verified reference material used.

## Security and scope

Teammate, transcript, routing and objective operations use authenticated local IPC. Conversation reads validate IDs and bounded cursors and return only the requested page. Chat has no tools and can create an objective only through an explicit separate operation. Linked marker runs use a fixed call scope, broker approval and artifact verification before completion. SwiftUI holds API keys in a secure field during submission and Rust owns durable storage. The provider rollback journal records settings and transaction metadata; credential backups live in Keychain. These independent stores converge through ordered, recoverable writes rather than claimed cross-store atomicity.

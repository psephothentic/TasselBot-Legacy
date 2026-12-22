# Mission 04 acceptance evidence

The baseline was `5096384db11f9afc23f797a6a4f4d642dce7acb2`, the merge commit for [PR #9](https://github.com/psephothentic/TasselBot/pull/9). The application was built on arm64 macOS 27.3 with Swift 6.4.4. Packaged UI checks used the repository-generated unsigned development bundle and a separate private runtime directory.

## Automated verification

- Rust formatting, strict workspace Clippy with all targets, and all 97 Rust tests passed. The suite includes protocol, macOS Keychain, authenticated IPC, objective, process restart, migration, and provider transport coverage.
- The process conversation test drives two concurrent threads through real HTTP SSE parsing and authenticated Unix socket IPC. It verifies early text, explicit model attribution, settings changes during inference, durable cancellation, retry lineage, truncated streams, abrupt process loss, restart, and persisted history.
- Schema 1 and 2 upgrades preserve existing data. An injected schema 3 DDL collision rolls back the upgrade and preserves the prior schema version. A database with a future version is rejected.
- The provider recovery test injects a write that changes the credential and reports failure, then injects failure restoring the prior credential. The pending journal blocks route activation while recovery fails. Reopening after the fault clears restores both the previous configuration and credential and removes the journal. Recovery evidence comes from a fault-injected credential store. Native Keychain CRUD is covered separately.
- The packaged SwiftUI binary compiled in debug and release. The Package.swift target has no Swift test suite. Native verification used the accessibility tree and actual application interactions.

## Packaged application

- Created **Release Reviewer**, configured its role and instructions, enabled marker objectives, and started a durable conversation.
- Observed incremental text in SwiftUI through the controlled loopback provider and then the final Markdown, code block and usage attribution. The keyboard Stop command left the partial reply visible with a Cancelled state.
- Connected a second loopback provider in Settings, loaded its catalog, and saved a selected model. The existing main route stayed selected after discovery.
- Saved a per-teammate override in the app and sent another message. The transcript attributed the completed reply to `fixture/override` while the main route remained `fixture/native`.
- Quit and relaunched the application. The original six messages, cancelled partial reply, and override attribution remained visible. With a separate 1,000-message benchmark transcript, loaded the first page and navigated to an older page through the native controls.
- Created a linked marker objective. Started, paused and resumed the run. Activity displayed the pending approval, then the persisted approval decision, confirmed local artifact, verification result and completed status.
- Launched the package while the isolated runtime was unavailable. The app showed a disconnected state and recovered its teammate list after restarting the runtime.
- Inspected native accessibility names, roles, keyboard shortcuts, and transcript pagination. Captured screenshots of the conversation, teammate editor, Activity and model routing from the packaged app. The screenshots were captured in the working session. A full VoiceOver, light appearance and reduced-motion interaction pass remains outstanding.

## Measurements

| Measurement | Observation |
| --- | --- |
| Packaged app launch to a connected window | 752 ms in one cold launch, including accessibility observation |
| Runtime process start to first successful health response | 108 ms in the final debug process fixture, 39.4 ms in the packaged live check |
| Runtime recovery after forced process exit | 28 ms to successful health response in the process fixture |
| Four-message transcript load | 0.760 ms over IPC in the process fixture |
| Initial page from a 1,000-message transcript | 0.26 ms median and 0.38 ms p95 over 25 IPC requests, 32 messages per page |
| Native benchmark interaction | 582 ms from teammate selection through accessibility observation of the 1,000-message transcript, 418 ms through observation of the next older page |
| Resident memory after opening the benchmark | 150,672 KiB native app, 13,008 KiB runtime in one process sample |
| Two concurrent first persisted deltas | Both visible within 48 ms from submitting two short loopback fixture turns |
| Stop round trip | 3 ms to the persisted cancelled response in the process fixture |
| Live free-only stream | 5.844 s to first persisted text while streaming, 10.210 s to completion. OpenRouter attributed 57 input and 759 output tokens to `nvidia/nemotron-3.5-super-vl:free`. |

Native interaction times include accessibility tool overhead. The packaged live run used the previously authorized OpenRouter credential reference, an explicit free-only selection, and live zero-price verification. The loopback provider evidence uses deterministic fixture replies. No paid inference was used. Peak memory and instrumented first-frame traces remain outstanding.

## Security and scope

Teammate, transcript, routing and objective operations use the existing authenticated local socket. Chat has no tools and can create an objective only through an explicit separate operation. Linked marker runs use a fixed call scope, broker approval, and artifact verification before completion. SwiftUI holds API keys in a secure field during submission and Rust owns durable storage. The provider rollback journal contains settings and transaction metadata. Credential backups live in Keychain. The two stores converge through ordered, recoverable writes.

Approval-model and media routes are configurable. Marker approvals use the deterministic broker, and native chat has no media generation consumer. Provider authentication methods needing an external client or operator setup remain labeled accordingly. Direct Old Tassel source was unavailable in the supplied Development workspace. The architecture record documents the verified product and implementation references used.

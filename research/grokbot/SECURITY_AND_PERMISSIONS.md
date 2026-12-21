# Security and permissions

## Reference-product evidence

- **[S]** The unofficial clone README describes an app sign-in check-in and says its own API key can be stored in browser settings or server `.env`. It also says its simulated computer has no real external actions. This only describes the clone and the author's claims about the reference.
- **[P]** The xAI SDK README demonstrates loading `XAI_API_KEY` from an environment variable for SDK/API calls. This is public API guidance, not evidence of Grok Bot's secret storage.
- **[U]** Grok Bot's credential vault, OAuth scopes, approval policy, browser isolation, network egress, encryption, data retention, deletion/export and audit mechanisms are not verified.
- **[O]** No permission screen or authorized product session was observed.

## TasselBot trust boundaries

**[I]** Treat these as separate boundaries with separate data grants:

1. Desktop UI and the local coordinator.
2. Local durable store and OS credential store.
3. Model provider receiving prompt/context/tool results.
4. Connector receiving an external action or query.
5. Computer environment with browser cookies, selected files or terminal access.
6. Other Bots receiving handoff context.
7. Optional backup/sync destination.

Record which boundary received data for each run. Redact credentials and secrets from prompts, tool results, events, crash reports and telemetry.

## Tool policy and approvals

**[I]** Enforce permission checks in the broker, not in the model prompt. Start with capability grants such as `read_selected_files`, `write_selected_files`, `browser_read`, `browser_submit`, `connector_read`, `connector_write` and `terminal_run`.

For a protected action, display the resolved target, operation, material payload and external recipient before the user approves it. Bind approval to a digest of the canonical action, the grant revision and a short validity window. Revalidate all three at execution. Any meaningful payload or destination change requires a new approval.

Keep “connection needed” separate from “action approval needed.” A sign-in, password, MFA or CAPTCHA checkpoint should pause the run and let the user take control; the model should not be given the credential. Where a result is uncertain, show the uncertainty and reconcile before retrying an external write.

## Computer and filesystem isolation

**[I]** For the first local provider, require the user to choose a workspace and restrict file operations to it. Resolve symlinks and canonical paths at the broker boundary. Use separate browser profiles per user/workspace and do not expose raw cookie stores to the model. Put terminal execution behind a dedicated process supervisor with resource limits, output caps, cancellation and an explicit command/argument policy. Keep network egress deny-by-default for computer sessions where feasible.

**[U]** No evidence establishes the reference product's isolation level. Do not use a product feature description as proof of a VM, container or security guarantee.

## Credentials, storage and privacy

**[I]** Store provider and connector secrets in the platform credential store (Keychain on macOS); persist only opaque references and encrypted metadata in the app database. Never render secret values after save. Offer scoped revocation and explain which provider receives each request.

**[I]** Make memory opt-in at the level where it is created or extracted. Display source and scope, provide edit/forget actions, and define a retention policy for transcripts and run logs. Backup and sync must state whether content is encrypted before upload and who can recover keys.

**[U]** Whether Grok Bot stores chats, files, memory or computer profiles in a remote account, and how users export/delete them, remains unknown.

## Native macOS requirements to validate

**[I]** Before enabling desktop control, map each capability to its macOS entitlement or user prompt: selected-file access, full-disk access if ever required, Accessibility, Apple Events/Automation, Screen Recording, notifications, login items and background execution. Request only the permission needed for a concrete action and explain it in the product UI. Validate sandboxed and unsandboxed distribution paths before deciding architecture.

## Threats to design against

**[I]** Key threats include prompt injection in web pages/files, a model proposing a different tool payload after approval, a connector write being retried after an ambiguous timeout, cross-Bot context leakage, stale browser sessions, path traversal/symlinks, secret leakage through logs, schedule duplication after restart and untrusted tool-server output.

Mitigations include broker-side policy, action digests, idempotency/reconciliation, explicit handoff scope, profile isolation, canonical filesystem checks, redaction, unique routine occurrence IDs and output treated as untrusted data.

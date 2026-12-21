# TasselBot measurable acceptance criteria

These are future engineering acceptance tests. They are specifications only; no application exists in this research pass, so none were run.

## AC-01 — Agent and objective lifecycle

1. Create an agent with role, provider policy, scope and capability set; close and reopen the app; all fields and revision ID remain correct.
2. Create, edit, pause, resume, archive and delete an agent; each operation produces one durable audit event. Pausing the profile prevents new runs/routine claims but does not silently cancel active runs.
3. Create an objective with at least two success conditions; the objective and run have stable IDs and correct parent/profile revision links.
4. Editing a profile after a run starts does not silently change the run’s recorded profile revision.

**Pass:** 100% of lifecycle transitions are reflected in the durable record and UI; no hidden default grants appear.

## AC-02 — Plan validation and authority boundary

1. Reject a plan with a dependency cycle, unknown tool, malformed arguments, missing required acceptance check or scope violation.
2. Confirm the model cannot dispatch a tool without a valid broker permit.
3. Confirm child, scheduled and interactive requests pass through the same broker.
4. Corrupt/unreadable policy configuration denies all new non-read dispatches and displays a recoverable policy error.

**Pass:** zero unauthorized tool executions across the full negative test matrix.

## AC-03 — Durable run state and crash recovery

Inject process termination before and after each durable boundary: objective commit, plan commit, dispatch intent, approval response, tool start, tool result, checkpoint and verification record.

**Pass:** after restart, every accepted run is recoverable; no committed event disappears; stale workers cannot write after lease fencing; uncertain external effects become `unknown`; no ambiguous action is silently replayed. `paused` runs remain paused after worker restart and resume only after an explicit valid resume request.

## AC-04 — Planning, verification and uncertainty

1. For a fixture task with three success conditions, report completed only when all three checks have evidence.
2. A model claim without supporting artifact or deterministic check transitions to `needs_review`.
3. Missing input that changes target or authority is requested before dispatch.
4. A replan creates a new revision and preserves prior actions and rationale.

**Pass:** zero false `completed` outcomes in the acceptance fixture suite; each failure/uncertain result shows the missing evidence.

## AC-05 — Approval binding and revocation

1. Approval of one exact request cannot authorize changed arguments, recipient, account, resource or tool version.
2. Expired, revoked, denied or already-consumed approval cannot mint a dispatch permit.
3. UI preview contains action, target, account, visible content, data egress, risk and duration.
4. Declined action is not retried through a second tool or paraphrase.
5. A valid standing grant or unexpired matching approval is reused without a redundant prompt; pausing or restarting does not invalidate it by itself.

**Pass:** all mismatch and revocation tests deny; approval event exactly matches the action that executed.

## AC-06 — Workspace and computer isolation

1. File access outside the selected root, symlink escape and path traversal are denied.
2. Subprocess inherits no unspecified environment variables; CPU, memory, wall time and output limits stop the process.
3. Network is independently denied or granted according to the environment policy.
4. A write creates a diff and recoverable artifact; cancellation stops new writes and reports any in-flight effect.
5. Environment report accurately states whether host mounts, persistence, network and credentials are available.

**Pass:** all unauthorized path/network tests fail closed; measured limits are within 5% of configured thresholds where the host allows deterministic measurement.

## AC-07 — Memory scope, provenance and deletion

1. A user-scoped memory is not returned to another user or unrelated workspace in a multi-profile fixture.
2. Every retrieved memory lists source, date, confidence and scope.
3. Editing, pinning, forgetting and disabling capture work after restart.
4. Deletion removes the item from primary storage, text index, embedding index, derived summary and next context build; deletion status reports any external copy limitation.
5. Secret patterns and deleted/expired items do not reach provider context.

**Pass:** 100% of targeted post-delete retrieval attempts return no deleted content; no cross-scope retrieval in the isolation suite.

## AC-08 — Provider routing and model failure

1. Every model request records provider, model, route, usage and fallback event.
2. A pinned route never silently changes provider/model.
3. Rate limit obeys `Retry-After`; retries stay within configured count and deadline.
4. Provider timeout/cancellation leaves a checkpoint and no partial tool action is authorized.
5. Malformed model tool request is rejected before broker dispatch.

**Pass:** no unrecorded route change, no request beyond configured budget, and no malformed call reaches an adapter.

## AC-09 — Routines, timezone and missed occurrences

1. One-time and recurring routines in at least three IANA time zones generate the expected occurrence IDs across DST spring-forward and fall-back transitions.
2. Two scheduler processes cannot execute the same occurrence concurrently.
3. For each catch-up policy (`skip`, `run_once`, capped backlog), sleep/restart produces the declared number of runs.
4. Routine edit creates a new version; previously claimed occurrence retains its prior policy snapshot.
5. Pausing prevents new claims and does not erase completed history.

**Pass:** zero duplicate occurrence IDs; occurrence count exactly matches the configured catch-up policy in every fixture.

## AC-10 — Connector/MCP permission and token lifecycle

1. Connecting an unregistered server requires user action and shows identity, tools and data categories.
2. Malformed/oversized schemas and outputs are rejected or bounded.
3. Connector token is not present in model context, SQLite content, logs or error text.
4. Disconnect revokes local token reference and disables capabilities; later calls deny.
5. Connector output is treated as untrusted data and cannot override policy instructions.

**Pass:** no token disclosure in scan of persisted data/log fixtures; all post-disconnect calls are denied.

## AC-11 — Multi-agent delegation

1. Child receives only the context package, artifacts and tool grants named in its delegation contract.
2. Child calls outside grant are denied; budget and depth are finite.
3. Parent cancellation propagates according to policy and prevents new child dispatch.
4. Concurrent children editing conflicting artifacts produce a conflict record, not silent last-writer-wins.
5. Child success alone cannot complete the parent; parent verifier checks all parent success conditions.

**Pass:** zero context/grant leaks; deterministic child limit; conflicting output is visible; no parent completion without evidence.

## AC-12 — Desktop shell and native permission behavior

1. UI displays runtime offline, active, pausing, paused, waiting, blocked, verifying, success, failure and unknown states from runtime events.
2. Closing/reopening UI preserves active run and approval state.
3. Accessibility labels and keyboard paths cover agent creation, run review, approval and cancellation.
4. Denying a native permission disables only the dependent capability and provides a clear retry path.
5. Background worker follows the explicit user setting; disabling it pauses and checkpoints background runs before worker stop.
6. Closing the window does not stop the runtime. Quitting without background authorization pauses runs. A run continues after app quit only when worker and run-level authorization are both enabled.

**Pass:** all listed flows are reachable by keyboard and VoiceOver; no task state is lost after UI-only restart; worker/quit transitions match the user setting exactly.

## AC-13 — Privacy, export and observability

1. Export contains objectives, agent configs, memory and artifacts allowed by user choice, with a manifest and schema version.
2. Deletion policy states what is removed locally versus retained by providers/connectors.
3. Logs include run/step/approval identifiers and redacted result summaries; no raw token or secret query parameter is stored.
4. User can identify provider and data class for every external model/connector request in the run timeline.

**Pass:** exported archive round-trips to a clean profile with no secret values; automated secret scan of test logs and exported archive returns zero matches.

## AC-14 — Pause, resume and cancellation semantics

1. From each pausable state (`queued`, `planning`, `ready`, `running`, `waiting_for_approval`, `retry_wait`, `verifying`, `needs_review`, `blocked`), pause transitions through `pausing` to `paused`; a second pause request is idempotent.
2. While `pausing`, no new dispatch intent can be claimed and unused permits are revoked. A cancellable local operation is interrupted at a safe point. The wait is bounded by the configured interruption deadline and operation deadline; if a non-cancellable external effect has no conclusive result by then, persist `unknown`, fence dependent work, and allow `paused` without claiming the effect stopped. Persist any late result as reconciliation evidence.
3. Pausing while an approval is pending preserves its request and expiry. If it is still valid and unchanged, resume returns to `waiting_for_approval` without issuing a new prompt. Expired/revoked/changed approval cannot be reused.
4. Pausing an approved but unclaimed intent revokes its unused permit but preserves valid consent. Resume revalidates the same intent and may issue a replacement permit with the current fencing token without another prompt; changed arguments/target require fresh authorization.
5. Resume checks current identity, grants, provider policy, target scope and remaining budgets. A denied check leaves the run paused or transitions it to blocked with a reason.
6. Cancellation enters `cancelling`, prevents new claims and becomes terminal `cancelled` after late results/unknown effects are recorded. A cancelled run cannot resume; continuing work creates a linked run.

**Pass:** all legal transitions match the runtime reducer; no action starts after pause/cancel fencing; checkpoints and valid approvals survive; resume fails closed on revoked authority or exhausted budget; pause never becomes terminal cancellation.

## AC-15 — Background, sleep and network lifecycle

1. Closing a window changes no run state; a user-started run may continue while the app/runtime remain active. Closing the window alone does not authorize continuation after app quit.
2. Quitting the app without enabled background mode causes active runs to reach `paused` after safe checkpointing; the app does not report paused before intent/result state is durable.
3. When the worker setting and per-run background authorization are both enabled, the worker can continue after app quit. Either condition being false causes safe pause. The setting does not expand tool grants.
4. Disabling background mode rejects new background claims, pauses active background runs, preserves checkpoints/valid approvals and stops the helper after quiescence. Re-enabling alone does not resume them.
5. Sleep suspends local execution; graceful shutdown checkpoints; abrupt shutdown reconciles intent state at startup. An interrupted active run auto-recovers only with worker and run-level authorization; otherwise it becomes paused. A paused run remains paused until explicit resume.
6. Temporary network loss leaves local work available, retries only safe network operations within budget, and marks uncertain external effects unknown rather than replaying them.

**Pass:** state/event logs match each lifecycle scenario; zero unauthorized background continuation; no duplicate dispatch claim for a unique intent; ambiguous external outcomes are recorded as `unknown` and never blindly replayed.

## AC-16 — Extensible execution-provider contract

1. Local execution implements the versioned provider contract for capability discovery, submit, observe, interrupt, checkpoint, resume, reconcile and release.
2. A mock remote provider can pass contract tests using signed permits and dispatch IDs without being deployed as cloud infrastructure.
3. Provider loss/reconnect preserves dispatch-intent ownership in the Rust runtime/state store and returns reconciliation evidence by dispatch ID.
4. Provider capabilities report persistence and isolation facts; unknown values are not treated as isolated or always-on.

**Pass:** the local implementation passes the contract; the mock remote provider demonstrates the interface can support persistent remote computers. No cloud service is required for this criterion, and remote execution remains a future option.

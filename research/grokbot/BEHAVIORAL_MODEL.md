# Behavioral model

This document has two tracks. **[S]/[U]** records what the current reference evidence can and cannot establish. **[I]** describes an independent TasselBot model.

## Reference evidence

- **[S]** The unofficial clone describes a Bot moving through typing, Working, activity steps, a streamed report, Done and Idle. It says its computer steps are simulated and deterministic in that clone.
- **[S]** The same author describes app sign-in check-ins, scheduled Routines and a Bot handoff.
- **[U]** These do not verify Grok Bot's event model, persistence guarantees, retries, task concurrency, schedule semantics or permission gates.
- **[O]** No target execution was observed.

## TasselBot entities

**[I]** Keep durable domain records distinct:

| Entity | Purpose |
|---|---|
| `AgentProfile` | Stable identity, role instructions, model policy, tool grants and profile revision. |
| `Objective` | User-owned outcome with current status, owner Bot, priority, deadline and linked runs. |
| `TaskRun` | One execution attempt for an objective or user request, including checkpoint, cancellation and final result. |
| `Event` | Append-only record of state changes, tool activity, model output references and approvals. |
| `MemoryItem` | A scoped, revisable fact or preference with source, confidence, retention and deletion state. |
| `Routine` / `Occurrence` | Schedule definition and separately identified execution occurrence. |
| `ToolGrant` / `Approval` | Policy scope and a user decision bound to a specific proposed action. |
| `Handoff` | A directed delegation from one run/Bot to another with explicit context and return state. |

## Run state machine

**[I]** Use durable states that distinguish waiting on the model from waiting on a person or an external action.

```mermaid
stateDiagram-v2
    [*] --> queued
    queued --> running: worker claims run
    running --> waiting_approval: effect needs approval
    waiting_approval --> running: approved and action revalidated
    waiting_approval --> cancelled: denied or cancelled
    running --> waiting_user: sign-in, question or takeover needed
    waiting_user --> running: user resumes
    running --> paused: user or policy pause
    paused --> queued: resume
    running --> succeeded: validated result
    running --> failed: terminal failure
    queued --> cancelled: user cancels
    running --> cancelling: cancellation requested
    cancelling --> cancelled: workers and tools settled
    cancelling --> failed: cancellation deadline exceeded
```

`running` should be backed by a lease and heartbeat. A worker crash should allow a later worker to resume from a committed checkpoint, not repeat an external write blindly. **[I]** Use idempotency keys for effectful tools and reconcile uncertain outcomes before retrying.

## Objective and run lifecycle

**[I]** Creating an objective records the requested outcome and acceptance criteria. Starting it creates a `TaskRun`. The run plans through allowed tools, yields events, records outputs and either finishes with evidence or waits for a human. A user can edit the objective; edits after work starts should create an explicit revision and state which run uses which revision.

**[I]** “Done” should mean the completion check passed and the result is attached, not merely that the model stopped generating text. A run without evidence should be marked incomplete or failed rather than reported as completed.

## Approval and tool invocation lifecycle

**[I]** Model output is an untrusted proposal. The tool broker should validate its schema, resolve the tool identity and current grant, classify the action and produce a canonical action digest. If approval is required, persist the proposal and show the exact target, effect and data scope. On approval, revalidate the digest, grant and target before execution. A changed payload requires a new approval.

Tool states: `proposed → validated → denied | awaiting_approval | ready → executing → succeeded | failed | outcome_unknown`. `outcome_unknown` is important for a timed-out email/API call or a computer action whose result could not be read back. **[I]** Do not retry such an action until it is reconciled or the user chooses.

## Routine lifecycle

**[I]** A Routine stores a recurrence rule, time zone, Bot/agent revision, objective template, enabled flag and missed-run policy. Scheduler ticks create at most one `Occurrence` for each scheduled instant, protected by a unique idempotency key. Each occurrence creates a normal durable run and follows the same approval and completion logic as manual work.

## Memory and context lifecycle

**[I]** Construct context from explicit scopes: current conversation, objective revision, selected files, Bot profile and approved memory items. Store memory with its origin and last confirmation. Allow users to edit, expire and delete it. Do not infer that a long transcript is the same thing as a persistent memory store.

## Handoff lifecycle

**[I]** A handoff records the sender run, recipient Bot and revision, the delegated goal, attached context IDs, returned result and parent-run state. Context is minimized and visible before transfer. The receiving Bot returns a result or a further explicit handoff; the parent retains ownership unless the user changes it.

## Event contract

**[I]** Events should be append-only and replayable for the UI, for example `run.queued`, `run.started`, `tool.proposed`, `approval.requested`, `approval.decided`, `tool.started`, `tool.finished`, `run.waiting_user`, `handoff.started`, `handoff.returned` and `run.finished`. Store structured fields and redact secrets from event payloads. UI events are a projection of the run log, not the durable source of truth.

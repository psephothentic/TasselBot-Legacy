# Autonomous runtime design

This is an independent TasselBot design proposal, not a description of a proprietary reference implementation. Supporting evidence is cited where a source-backed pattern exists.

## Runtime goals

**[INF]** The runtime must take a user objective through planning, bounded execution, monitoring, verification and recovery while keeping authority outside the model. It should expose uncertainty and progress in plain language. Durable state must survive UI restart and worker restart; execution while the machine is off requires a separate remote execution product and is out of scope for the desktop baseline.

## Execution lifecycle

Use a durable run state machine. Persist transitions before performing external effects.

```text
draft → queued → planning → ready → running
  │       │         │        │        ├→ verifying → completed
  │       │         │        │        ├→ waiting_for_approval
  │       │         │        │        ├→ retry_wait
  └───────┴─────────┴────────┴────────┴→ pausing → paused
                                              └→ cancelling → cancelled
```

| State | Meaning | Allowed next transitions |
|---|---|---|
| `draft` | Objective and success conditions are editable; no run has begun. | `queued`, `cancelled` |
| `queued` | Execution record is durable and waiting for a worker lease. | `planning`, `pausing`, `cancelling` |
| `planning` | Plan proposal is built and checked against tools, budget and risk. | `ready`, `blocked`, `pausing`, `cancelling`, `failed` |
| `ready` | Current plan revision passes static checks. | `running`, `waiting_for_approval`, `pausing`, `cancelling` |
| `running` | A worker owns a lease and may execute approved steps. | `verifying`, `retry_wait`, `waiting_for_approval`, `blocked`, `pausing`, `cancelling`, `failed` |
| `waiting_for_approval` | A specific request is waiting for user approval. | `running`, `blocked`, `pausing`, `cancelling` |
| `retry_wait` | A transient failure qualifies for bounded retry. | `running`, `blocked`, `pausing`, `cancelling` |
| `verifying` | Deterministic and model-assisted acceptance checks are running. | `completed`, `running`, `needs_review`, `pausing`, `cancelling`, `failed` |
| `needs_review` | Evidence is incomplete or conflicts with a success condition. | `planning`, `running`, `completed`, `pausing`, `cancelling` |
| `blocked` | Policy, missing information or unavailable capability prevents progress. | `planning`, `running`, `pausing`, `cancelling` |
| `pausing` | Pause requested; no new dispatch may start while active work reaches a safe interruption point and state is checkpointed. | `paused`, `cancelling`, `failed` |
| `paused` | Nonterminal control-plane quiescence: no new dispatch can start, a durable checkpoint exists, and each in-flight operation is settled or recorded as `unknown` before dependent work is fenced. | Checkpoint-derived `planning`, `ready`, `running`, `waiting_for_approval`, `retry_wait`, `verifying`, `blocked`, `needs_review`; or `cancelling` |
| `cancelling` | Cancellation requested; no new dispatch may start while current effects are settled or recorded as unknown. | `cancelled`, `failed` |
| `completed` / `failed` / `cancelled` | Terminal outcomes. | No transitions; a new run is linked to the previous run and checkpoint. |

Pause is accepted from `queued`, `planning`, `ready`, `running`, `waiting_for_approval`, `retry_wait`, `verifying`, `needs_review` and `blocked`. Repeated pause requests while `pausing` or `paused` are idempotent. `draft` and terminal/cancelling states are not pausable. `paused` is reversible; `cancelled` is terminal. Resuming a paused run continues that run; a terminal run cannot resume, and continuation after a terminal outcome creates a linked run.

**[INF]** A terminal record is immutable; a resumed objective creates a child run with a parent link and checkpoint reference. **[SC]** Hermes’ cron ledger makes terminal statuses immutable and records ambiguous interrupted attempts as `unknown`; TasselBot should apply that caution to all external effects, not just schedules.

## Objective, plan and dependency model

Store objective as a stable record with: owner, agent profile revision, user request, explicit success conditions, allowed capabilities, deadline, priority, current status and timestamps. An objective can have multiple run revisions.

Each plan revision contains typed steps with:

- stable step ID and dependency IDs;
- action category (`reason`, `read`, `write`, `external_effect`, `delegate`, `verify`);
- intended resource and required capability;
- preconditions, outputs and acceptance check;
- estimated and remaining budget;
- idempotency/reconciliation policy;
- provenance for generated content and any user edit.

**[INF]** Start with a constrained DAG/checklist model, not an unconstrained planner API. The model may propose a plan; deterministic validation checks cycles, missing dependencies, unsupported tools, scope, budget and approval requirements. Replanning creates a new immutable revision and explains why previous steps changed.

**[SC]** Hermes demonstrates iterative model/tool rounds and scoped subagent calls, but the inspected evidence does not establish a universal plan graph or acceptance engine. The richer graph above is a TasselBot requirement.

## Planning, execution and replanning loop

1. Normalize the request and identify missing success conditions; ask before acting when ambiguity changes the target or permission scope.
2. Retrieve only context allowed for the current agent/objective.
3. Select a provider/model under a declared policy and per-run budget.
4. Generate a short plan with dependencies and a measurable verification for each material result.
5. Validate plan against available tools, policy, environment, user grants and budget.
6. Persist the plan revision and checkpoint.
7. Run one step at a time or parallelize only steps proven independent by resource and dependency rules.
8. Broker each tool call, capture result/evidence, and update the run event log.
9. On error, classify it. Retry only if the action is safe to repeat and the retry budget allows it. Otherwise reconcile or ask.
10. Replan only from observed results and a new plan revision; keep prior actions and rationale in the record.
11. Run acceptance checks. Mark completed only when every required condition has evidence or the user explicitly accepts a documented limitation.

**[DOC]** OpenAI’s Agents SDK documents tool calls, guardrails, handoffs, sessions and tracing. **[SC]** Hermes’ agent loop has retries, fallback and compression. These are patterns for pieces of the loop, not evidence of the complete proposed lifecycle in either system.

## Context and model selection

Build a context package from the current objective, relevant transcript, selected memories, plan revision, tool schemas and recent action results. Record what was included and why. Enforce token limits before calling the model. Compress old context into sourced summaries while retaining a link to original events.

Model routing must be declarative: capability requirements, provider allowlist, data sensitivity, cost/latency preference, fallback rules and user-selected pins. A fallback to a different provider/model is a visible run event. Secret values never enter the context package.

**[DOC]/[SC]** Hermes documents multiple API modes and provider resolution; **[DOC]** OpenAI’s Agents SDK describes a provider-agnostic SDK. **[UNK]** None of this proves the private model routing of the named proprietary products.

## Budgets, progress and uncertainty

Every run gets finite limits: model calls, tool calls, wall clock, estimated tokens/cost, bytes read/written, child-agent count/depth, retries, and approval wait time. Each child inherits a capped fraction and cannot reset the parent budget. Warn at thresholds and stop deterministically at exhaustion.

Progress is an event-derived view: current step, completed/blocked steps, last checkpoint, elapsed time, budget use and next expected action. Do not fabricate percentage-complete values from model prose; if the plan has no measurable weights, show step counts.

Track confidence and evidence separately. If user data is missing or provider output is uncertain, the runtime must either gather allowed evidence, narrow the claim, or transition to `needs_review`. Model confidence scores are advisory and must not suppress required approval or verification.

**[SC]** Hermes has model-call budget logic and repetition monitoring, but its call cap is documented as unlimited by default. TasselBot should enforce finite defaults and user-adjustable upper bounds.

## Checkpointing, pause, resume and cancellation

Checkpoint after objective creation, every accepted plan revision, before durable dispatch intent, after result persistence, after approval, at subagent handoff and after verification. Each checkpoint includes schema version, plan revision, owner lease/fencing token, last completed event sequence, pending approval IDs and expiry, budget remaining and unresolved external-effect IDs.

**Pause:** the request moves the run to `pausing`, fences new dispatch claims and revokes unused permits. The underlying still-valid grant/approval is retained. A committed `authorized` intent that has never been claimed can receive a replacement permit for the same intent after resume revalidation; its arguments and scope cannot change. It signals cancellable local work and waits for a provider/adapter safe-point acknowledgement, bounded by the configured interruption deadline and remaining operation deadline. If the deadline expires without a conclusive result, the runtime records the effect as `unknown`, fences dependent work and may reach `paused`; it does not claim the external operation stopped. A late result is durably recorded as reconciliation evidence. The paused run retains its checkpoint and any still-valid pending approval. Pause is nonterminal and does not require another user approval merely because execution was interrupted.

**Resume:** `paused` is durable and does not auto-resume after service restart. Resume first revalidates identity, capability grants, target scope, provider policy, pending approval validity and remaining budgets. If checks pass, the run returns to the checkpoint-derived state. An unanswered, unexpired approval for the unchanged canonical request returns to `waiting_for_approval`; an expired, revoked or changed approval requires a new decision. A previously approved but unclaimed intent may receive a replacement permit under the same intent ID without another prompt if its approval/grant is still valid and the request is unchanged. If permission or budget checks fail, remain paused or transition to `blocked` with a specific reason. Reconcile unresolved external effects before dependent work resumes; if unresolved, transition to `needs_review`.

**Cancellation:** cancellation is a distinct, terminal request. It transitions to `cancelling`, prevents new dispatch, revokes unused permits and asks active operations to stop safely. The runtime persists late results or an `unknown` effect outcome, then transitions to `cancelled`. A cancelled run cannot resume; continuing the objective requires a linked new run after review. This does not claim that a remote side effect was undone.

**[SC]** Hermes uses explicit cron attempt states and subagent heartbeats. These patterns support checkpoint and owner-liveness tracking; TasselBot’s checkpoint schema and user-facing status remain independent design choices.

## Background execution lifecycle

- **Close a window:** closes only that window. A run the user already started may continue while the desktop app/runtime remain active. Window close alone does not authorize a worker to continue after app quit.
- **Quit the desktop app:** without an enabled background worker, request safe pause for active runs and exit after they are checkpointed. With background enabled, only runs individually authorized for background execution continue after app quit.
- **Enable background execution:** an explicit user setting allows the signed per-user Rust worker to survive app quit and, if separately selected, start at login. It does not expand tool grants. Each run or routine must also be eligible for background execution.
- **Disable background execution:** reject new background claims, move active background runs through `pausing` to `paused`, preserve checkpoints and valid approvals, then stop the helper after quiescence. Re-enabling does not itself resume paused runs.
- **Computer sleep or shutdown:** sleep suspends local work; graceful shutdown requests checkpoint/pause. After wake or startup, reconcile outstanding intents first. An interrupted active run auto-recovers only if background execution and that run’s background authorization are still enabled; otherwise it reaches `paused`. Already-paused runs never auto-resume. Abrupt power loss may leave an outcome unknown. Scheduled occurrences use their declared catch-up policy.
- **Temporary network loss:** local work may continue. Network-dependent work enters bounded `retry_wait` or `blocked`; a request whose effect may have reached a provider is reconciled and never blindly replayed. On reconnect, permission and budget checks run before continuing.

An extensible `ExecutionProvider` interface supports the local worker now and can later support persistent remote computers or always-on execution. A future remote provider is not implemented here or excluded by this interface; the Rust runtime/state store remains the dispatch authority. If TasselBot later needs execution while the local machine is off, a Rust runtime/state-store service must be placed with the remote provider so it can own dispatch intents while the local app is unavailable.

## Scheduling and event triggers

Represent a routine as a versioned schedule definition plus occurrence records. Each occurrence captures timezone, nominal time, trigger, catch-up rule, execution policy snapshot and an idempotency key. A scheduler claims due occurrences with a lease; only the occurrence record can spawn the run.

Support one-time, calendar and interval schedules first. Later add connector event triggers through the same occurrence/queue interface. Require a bounded catch-up policy (`skip`, `run_once`, or a capped backlog). DST ambiguities must be resolved using an IANA timezone and explicit policy.

**[SC]** Hermes `cron/missed_runs.py` supports an explicit catch-up/skip behavior, while `cron/executions.py` separates an execution audit ledger from retry. TasselBot should make this behavior visible in routine settings.

## Execution authority

The orchestrator can request actions but cannot execute them directly. A local authority broker authenticates the current user and agent, checks grants and risk policy, canonicalizes arguments, applies quotas and either denies, asks, or issues a short-lived dispatch permit. The environment adapter accepts only a permit and a matching request digest. The event log records the final decision.

There is no “model says it is safe” bypass. Background and delegated work use the same policy engine. A routine’s authorization must be reviewed when its tool scope or target resource changes.

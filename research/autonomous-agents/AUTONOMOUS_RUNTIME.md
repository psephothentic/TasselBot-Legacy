# Autonomous runtime design

This is an independent TasselBot design proposal, not a description of a proprietary reference implementation. Supporting evidence is cited where a source-backed pattern exists.

## Runtime goals

**[INF]** The runtime must take a user objective through planning, bounded execution, monitoring, verification and recovery while keeping authority outside the model. It should expose uncertainty and progress in plain language. Durable state must survive UI restart and worker restart; execution while the machine is off requires a separate remote execution product and is out of scope for the desktop baseline.

## Execution lifecycle

Use a durable run state machine. Persist transitions before performing external effects.

```text
draft → queued → planning → ready → running
                              ↘ waiting_for_approval
running → verifying → completed
   ↘ retry_wait       ↘ needs_review
   ↘ blocked          ↘ failed
   ↘ cancelling → cancelled
```

| State | Meaning | Allowed next transitions |
|---|---|---|
| `draft` | Objective and success conditions are editable. | `queued`, `cancelled` |
| `queued` | Execution record is durable and waiting for a worker lease. | `planning`, `cancelled` |
| `planning` | Plan proposal is built and checked against tools, budget and risk. | `ready`, `blocked`, `cancelled` |
| `ready` | Current plan revision passes static checks. | `running`, `waiting_for_approval`, `cancelled` |
| `running` | A worker owns a lease and may execute approved steps. | `verifying`, `retry_wait`, `waiting_for_approval`, `blocked`, `cancelling`, `failed` |
| `waiting_for_approval` | A specific operation is paused for user decision. | `running`, `blocked`, `cancelled` |
| `retry_wait` | A transient failure qualifies for bounded retry. | `running`, `blocked`, `cancelled` |
| `verifying` | Deterministic and model-assisted acceptance checks are running. | `completed`, `running`, `needs_review`, `failed` |
| `needs_review` | Evidence is incomplete or conflicts with a success condition. | `running`, `completed`, `cancelled` |
| `blocked` | Policy, missing information, unavailable capability or unrecoverable dependency prevents progress. | `planning`, `running`, `cancelled` |
| `cancelling` | Cancellation requested; current safe interruption point is being reached. | `cancelled`, `needs_review`, `failed` |
| `completed` / `failed` / `cancelled` | Terminal outcomes. | New run or explicit resume creates a linked run revision. |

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

## Checkpointing, interruption and cancellation

Checkpoint after objective creation, every accepted plan revision, before dispatching an external effect, after tool result persistence, after approval, at subagent handoff and after verification. Each checkpoint includes schema version, plan revision, owner lease, last completed event sequence, outstanding approvals and unresolved external-effect IDs.

Cancellation is cooperative and idempotent. It prevents new actions immediately, signals the active provider/tool, records the cancellation request, then waits for a safe point. Do not report `cancelled` when an external side effect may already have completed; use `needs_review` or an action outcome of `unknown`.

**[SC]** Hermes uses explicit cron attempt states and subagent heartbeats. These patterns support checkpoint and owner-liveness tracking; TasselBot’s checkpoint schema and user-facing status remain independent design choices.

## Scheduling and event triggers

Represent a routine as a versioned schedule definition plus occurrence records. Each occurrence captures timezone, nominal time, trigger, catch-up rule, execution policy snapshot and an idempotency key. A scheduler claims due occurrences with a lease; only the occurrence record can spawn the run.

Support one-time, calendar and interval schedules first. Later add connector event triggers through the same occurrence/queue interface. Require a bounded catch-up policy (`skip`, `run_once`, or a capped backlog). DST ambiguities must be resolved using an IANA timezone and explicit policy.

**[SC]** Hermes `cron/missed_runs.py` supports an explicit catch-up/skip behavior, while `cron/executions.py` separates an execution audit ledger from retry. TasselBot should make this behavior visible in routine settings.

## Execution authority

The orchestrator can request actions but cannot execute them directly. A local authority broker authenticates the current user and agent, checks grants and risk policy, canonicalizes arguments, applies quotas and either denies, asks, or issues a short-lived dispatch permit. The environment adapter accepts only a permit and a matching request digest. The event log records the final decision.

There is no “model says it is safe” bypass. Background and delegated work use the same policy engine. A routine’s authorization must be reviewed when its tool scope or target resource changes.

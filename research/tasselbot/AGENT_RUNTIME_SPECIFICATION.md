# TasselBot agent runtime specification

**Status:** design specification. No application code is implemented by this document.

## Runtime components

1. **Objective API:** creates and edits objectives, success conditions and run requests.
2. **Planner:** builds a typed plan from scoped context; validates dependencies and capabilities.
3. **Run orchestrator:** applies the state machine, schedules steps, invokes providers and checkpoints.
4. **Policy broker:** authorizes every tool request and mints short-lived dispatch permits.
5. **Tool executor:** runs a permitted call through the declared environment/connector adapter.
6. **Verifier:** checks deterministic predicates, artifact integrity and model-assisted semantic checks.
7. **Memory service:** retrieves and proposes scoped memory; handles user edits and deletion.
8. **Worker supervisor:** claims durable runs, leases, resumes checkpoints and enforces budgets.

The model is a replaceable planning/response component. It is not a scheduler, database, permission authority or source of truth for action outcomes.

## Core data contracts

```text
Objective {
  id, owner_id, agent_id, agent_revision, request, success_conditions[],
  capabilities[], created_at, updated_at, status, current_run_id
}

Run {
  id, objective_id, parent_run_id?, created_at, status, plan_revision,
  model_route, environment_id?, budget, deadline, lease, checkpoint_id,
  outcome, evidence_refs[], error_class?
}

PlanStep {
  id, run_id, revision, dependencies[], action_kind, intent,
  required_capability?, target_resource?, preconditions[], expected_output,
  acceptance_check, idempotency_class, state, attempt_count
}
```

All timestamps use UTC internally and preserve source timezone for calendar schedules. IDs are stable random identifiers. Model-generated free text is not used as a database key or policy rule.

## State machine

Use the lifecycle defined in [AUTONOMOUS_RUNTIME.md](../autonomous-agents/AUTONOMOUS_RUNTIME.md), including explicit `pausing` and `paused` states. Enforce legal transitions with a reducer. State transition and event append occur transactionally. A stale worker must present the current fencing token before writing. `paused` is nonterminal and resumes the same run from its checkpoint after revalidation. Terminal states are immutable; continuation after terminal cancellation/failure creates a linked run.

`waiting_for_approval` records the exact tool request digest, target, requester, policy rule, scope, expiry and approval answer. A still-valid approval for unchanged arguments survives pause/restart and can be reused without another prompt. Expired, revoked or mismatched approvals cannot be replayed. A valid standing user grant is also reused within its declared scope; the runtime does not ask again for an action already covered by that grant.

`unknown` is an action outcome and may coexist with a run that is waiting for user review. It means the runtime cannot prove whether an external effect occurred. It must not be translated into failure or safe-to-retry.

## Plan generation and validation

The planner receives an objective, allowed context package, provider policy, available tool manifests and budgets. It returns schema-validated JSON for a plan. Validation rejects:

- cyclic or missing dependencies;
- unknown tool IDs or tool versions;
- actions outside granted scopes;
- missing acceptance checks for material outputs;
- finite budgets exceeded by estimates;
- direct external effect without appropriate approval class;
- delegation with overbroad context/capabilities or no output schema.

The runtime persists each accepted plan revision. It may batch parallel steps only when resource sets do not conflict. A change in objective, grant, target resource or relevant evidence requires revalidation and possibly user review.

## Model calls and context

`ModelRequest` includes conversation context, objective, current plan revision, tool manifests, retrieved-memory IDs, output schema, provider route and budget. Context assembly excludes secret values, expired/deleted memory and records outside the user/agent scope.

`ModelResult` includes normalized content, tool requests, provider/model identifiers, usage, stop reason and raw-provider reference when retained by policy. The runtime records route changes and fallback. A provider refusal or malformed response does not authorize a tool action.

## Tool request protocol

```text
ToolRequest(run_id, step_id, tool_id, manifest_version,
            canonical_arguments, requested_resource, call_id)
PolicyDecision = Deny(reason) | Ask(approval_id, preview)
                | Permit(permit_id, signed_token, expiry)
DispatchIntent(dispatch_id, run_id, step_id, call_id, args_digest,
               target, grant_or_approval_id, permit_id, status,
               fencing_token, idempotency_key, created_at)
ToolResult(dispatch_id, status, outputs, artifacts, evidence_refs,
           side_effect_state, duration, redactions)
```

The runtime, not the model, assigns `call_id`. The Rust runtime/state store is the authoritative owner of dispatch intent. It persists every `call_requested` and policy decision. For `ask`, it persists the approval request but creates no dispatch intent until a valid approval exists; for `deny`, it records denial and creates no intent. For `allow`, it commits the unique dispatch intent before calling an adapter. Intent states are `authorized`, `dispatching`, then terminal `completed`, `failed`, `not_started` or `unknown`. Intent creation and claim verify that the run is dispatchable and the worker fencing token is current. A unique `(run_id, step_id, call_id)` key and transactional compare-and-set prevent duplicate claims. The broker-issued permit is signed and bound to the intent ID, canonical argument digest, target/scope, expiry and current worker fencing token. The runtime consumes the permit once when it atomically claims the intent for dispatch.

Before acting, an adapter validates the permit signature, dispatch ID, digest, target, scope, expiry and fencing/claim token. Adapters do not create or own the authoritative intent. They receive the stable dispatch ID/idempotency key and return typed output and effect state. The Rust runtime persists the result and intent transition in one transaction before continuing the model loop. Side-effect status is one of `none`, `not_started`, `in_flight`, `confirmed`, `failed` or `unknown`.

After interruption, reconcile a claimed intent by dispatch ID with the adapter/provider before retry. Reuse a provider idempotency key when supported; otherwise do not replay an ambiguous external effect. An unknown effect remains `unknown` and blocks dependent steps until reconciliation or user review. This design prevents duplicate intent claims but does not guarantee exactly-once network/UI effects.

## Verification and completion

Each objective has user-readable success conditions. A condition is verified by a deterministic check, trusted external response, artifact inspection or explicit human acceptance. Model semantic assessment can help but must link to evidence and cannot waive a required deterministic check.

Completion requires all required conditions verified and no unresolved high-impact side effect. Partial work or unsupported claims transition to `needs_review`. User approval of an artifact does not rewrite the historical run; it adds a human acceptance event.

## Resource limits and loop prevention

Initial policy requires finite defaults for:

- model calls per run;
- tool calls per run and per step;
- elapsed time per run and per tool;
- estimated provider cost/tokens;
- output bytes and captured terminal output;
- concurrent child agents and delegation depth;
- retries per failure class;
- approval wait time.

At budget exhaustion, stop new work, checkpoint and report partial state. Detect repeated identical tool calls, repeated error cycles, no-progress intervals and repeated model text. A loop guard may interrupt but must preserve a recovery checkpoint. The user may resume with a changed plan or budget.

## Pause, resume and cancellation

Pause is accepted from `queued`, `planning`, `ready`, `running`, `waiting_for_approval`, `retry_wait`, `verifying`, `needs_review` and `blocked`; each transitions through `pausing` to `paused` after safe quiescence. Repeated requests in `pausing`/`paused` are idempotent. `paused` resumes to a checkpoint-derived state or becomes `blocked`/`needs_review`; cancellation goes through `cancelling` to terminal `cancelled` and cannot resume.

Pause enters `pausing`, blocks new dispatch claims, revokes unused permits and signals cancellable in-flight operations. Wait for a safe-point acknowledgement only until the configured interruption deadline, bounded by the operation deadline. If no conclusive result arrives, persist `unknown`, fence dependent work and reach `paused` without claiming the external operation stopped; persist any late result as reconciliation evidence. Keep the durable checkpoint and any unexpired approval whose request is unchanged. An approved but unclaimed intent may receive a replacement permit for that same intent after resume revalidation; it cannot be changed or dispatched under a stale fencing token.

Resume keeps the same run and checkpoint. Before new dispatch, revalidate current user identity, permissions/grants, target scope, provider policy, valid pending approvals and remaining budgets. A valid grant or approval is reused without an extra prompt. If a grant was revoked or budget is exhausted, remain paused or become `blocked` with a reason. An unresolved side effect must be reconciled; unresolved outcomes move to `needs_review` before dependent work.

Cancellation is terminal and distinct from pause: enter `cancelling`, prevent new claims, revoke unused permits, interrupt active work safely and persist late results/unknown effects before `cancelled`. A cancelled run cannot resume; continuing work requires a linked new run after review.

Routine occurrences create new run IDs. Child runs are linked to parent and cannot outlive parent cancellation unless policy allows an independent continuation and the user has approved it.

Background and process restart behavior follow [AUTONOMOUS_RUNTIME.md](../autonomous-agents/AUTONOMOUS_RUNTIME.md): closing a window does not pause; quitting without an explicitly enabled/authorized background worker safely pauses runs; a paused run never auto-resumes on restart; sleep/shutdown and network recovery reconcile intents before continuation.

## Persistence and observability

Store run, plan, step, attempt, policy, approval, event, checkpoint, child run, artifact and verification records in the local database. Use an append-only sequence for events. Minimize stored content; avoid raw credentials, secret query parameters or unnecessary connector payloads.

Emit structured events: objective created/edited, plan proposed/accepted/revised, run claimed, step started/finished, policy decision, approval requested/answered, dispatch intent committed, dispatch claimed, permit consumed, tool result persisted, checkpoint written, child started/finished, retry scheduled, verification passed/failed, pause requested/completed, resume revalidated, cancellation requested/completed and unknown effect identified.

## Research basis

**[SC]** Hermes source has an iterative `AIAgent` loop, budget and repetition mechanisms, delegated child agents and durable cron ledger. **[DOC]** OpenAI and Anthropic SDK docs expose agent, tool, handoff, permission and session concepts. The typed state machine and completion rules here are TasselBot specifications, not claimed features of those references.

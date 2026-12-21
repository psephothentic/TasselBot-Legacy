# Reliability and recovery design

## Durable state and event log

Use a transactional local database for objective state, run state, plan revisions, occurrence records, grants, approvals, checkpoints and artifact metadata. Append a sequence-numbered event for each state change. Materialize current state from events in the same transaction or by a replayable reducer.

Persist a dispatch intent before tool execution and persist the result before model continuation. Use a worker lease with owner ID, heartbeat, lease expiry and fencing token. A stale worker cannot mutate state after a newer worker acquires the run.

**[SC]** Hermes separates cron job definitions from an execution audit ledger; **[SC]** the ledger retains an `unknown` terminal state for cases where owner death is proven but an attempt’s outcome is not. TasselBot generalizes this principle to all side effects.

## Idempotency and exactly-once limits

Use idempotency keys for internally controlled records and safe read operations. For external writes, use the provider’s idempotency key if it offers one and store the request/response identifier. When a process crashes after dispatch but before receipt persistence, reconcile by querying the provider if supported. If no query or idempotency mechanism exists, surface an ambiguous result and ask the user before repeating.

Do not claim exactly-once execution for actions that cross a network or user interface. The system can provide exactly-once record creation inside one database transaction, at-least-once attempts for safe operations, and explicit `unknown` handling for uncertain external effects.

## Retry policy

Classify failures as:

- **Transient:** connection reset, rate limit with retry-after, provider temporary error. Retry with bounded exponential backoff and jitter if action is safe.
- **Permanent:** invalid input, unsupported capability, authentication revoked. Do not retry without a state change.
- **Policy:** denied or approval declined. Stop; do not rephrase to evade policy.
- **Deadline/budget:** stop at the bound and checkpoint partial state.
- **Ambiguous effect:** do not replay; reconcile or request user review.
- **Internal invariant:** fail closed and retain diagnostic event.

Every retry consumes budget and creates a new attempt record. Fallback provider is explicit, has compatible data policy and is recorded in the run. A pinned provider/model policy must not silently fall through to an unapproved provider.

**[SC]** Hermes code includes provider fallback and capped reconnect backoff. Its cron execution ledger is explicitly not a retry queue. TasselBot should preserve those distinctions.

## Deadlines and resource budgets

Set separate deadlines for planning, provider requests, each tool, approvals, child runs, full objectives and scheduled delivery. A deadline expiry requests cancellation, then waits for a safe adapter acknowledgement. Enforce model-call, tool-call, output-byte, memory, concurrency and estimated-cost limits. Persist a clear reason when a limit ends execution.

**[SC]** Hermes has a per-agent iteration budget, repetition guard, and configurable child timeout/heartbeat mechanisms. Its iteration budget allows unlimited default configuration at the inspected revision, so it is an example of mechanism rather than a recommended default.

## Crash recovery

On startup, the worker scans durable nonterminal runs and leases. For each run:

1. Verify the previous owner’s lease/fencing state.
2. Load the latest checkpoint and outstanding dispatch intents.
3. Reconcile each intent with the adapter or external provider when possible.
4. Mark confirmed, not-started or `unknown`; never infer “not happened” solely from a missing response.
5. Re-evaluate current permission grants and configuration before resuming.
6. Resume only from a valid checkpoint with remaining budget and a nonexpired objective.
7. Notify the UI with the recovered state and unresolved effects.

Schema migrations are versioned and transactional. Corrupt or incompatible state opens in read-only diagnostics mode where possible; do not auto-repair by dropping records.

## Observability

Maintain a structured event stream with run/step/attempt IDs, timestamps, state transition, provider/model, tool manifest version, environment, policy result, budget delta, duration and redacted result summary. Keep detailed traces separate from user-visible summaries; do not store raw secrets or entire connector payloads by default.

UI must expose: queued, active, waiting for approval, retrying, blocked, verifying, completed, failed, cancelled and outcome unknown. Show last progress event, next step, time and resource use. Notifications should be actionable and link to the exact run or approval.

**[DOC]** OpenAI’s Agents SDK advertises tracing; this supports tracing as a recognized engineering concern, not the exact TasselBot event schema.

## Security boundary and policy failures

If identity, grant, tool schema, environment capability or policy state cannot be established, deny dispatch. A broken configuration must not degrade into allow. Keep audit writes append-only for the life of a run; separate user deletion of content from integrity of an approval/action record according to the published retention policy.

## Acceptance-test themes

Measurable acceptance criteria are in [../tasselbot/ACCEPTANCE_CRITERIA.md](../tasselbot/ACCEPTANCE_CRITERIA.md). Required scenarios include process crash at each persistence boundary, concurrent worker lease recovery, DST/missed schedule behavior, exact-argument approval binding, idempotent tool retry, ambiguous external effects, budget exhaustion, child cancellation and memory deletion.

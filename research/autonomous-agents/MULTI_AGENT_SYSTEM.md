# Multi-agent collaboration design

## Independent identities and roles

Represent an agent profile with a stable ID, display name, role instructions, preferred provider/model policy, enabled capabilities, memory scope, delegation policy and version history. Roles are templates for task framing; they are not permission boundaries. Only the broker grants capabilities.

**[SC]** Hermes’ child agents are `AIAgent` instances with a fresh conversation and reduced tool sets. **[DOC]** OpenAI’s Agents SDK documents handoffs and agent-as-tool patterns. These are implementation patterns, not evidence about proprietary teamwork internals.

## Delegation contract

A parent can delegate only through a durable request:

```text
child_run_id, parent_run_id, agent_profile_revision,
goal, required_output_schema, context_package_ids,
artifact_scope, tool_grants, budget, deadline,
dependency_ids, cancellation_policy
```

The child receives no unrestricted parent transcript. It gets only selected context, necessary evidence and user-approved resources. It cannot widen its tool list or delegate further unless the parent policy explicitly allows depth and budget.

## Lifecycle and handoffs

Child lifecycle: `proposed → queued → running → waiting_for_approval | blocked | completed | failed | cancelled | unknown`. Parent owns the delegation relationship and receives a completion summary with evidence links, artifacts, unresolved assumptions and resource usage. Child run events remain inspectable, subject to privacy filters.

Every handoff specifies what control moves, what data moves, how completion returns, and who may cancel. If the parent is cancelled, child cancellation is propagated unless the user selected “finish independent work” and that work has its own authorization.

## Parallel execution

Parallelize only steps whose read/write resources do not conflict and whose results can be independently validated. Limit concurrency per account, provider and environment. Reserve workspace write sets or use separate worktrees/working directories. Apply separate budgets and deadlines to children, with an aggregate parent cap.

**[SC]** Hermes supports parallel batch delegation with a configurable child concurrency cap and flat depth by default. TasselBot should also have finite per-child deadlines and token/cost budgets by default.

## Controlled shared context

Context sharing is explicit and immutable per child run. Store the parent revision ID plus selected event/document IDs. Child additions appear as artifacts or result records, not invisible edits to shared context. Sensitive items require a scoped grant and are excluded from summaries by default.

The parent’s summary model must cite child evidence. If a child result depends on an unverified claim or an external side effect, the parent should verify it independently or surface the limitation.

## Conflict resolution and aggregation

- Assign one owner to each output artifact or make edits in isolated branches/workspaces.
- Detect conflicts from resource IDs, file path overlap and version hashes.
- Do not resolve factual disagreement by majority vote. Compare evidence and provenance.
- Aggregate outputs using a typed schema and preserve child source links.
- Parent performs integration and acceptance checks; a successful child does not complete the parent objective by itself.
- If outputs conflict or required evidence is missing, move parent to `needs_review`.

## Failure and recovery

Child heartbeat and lease state should distinguish idle, waiting on approval, active tool, provider call and stalled. A timeout cancels new actions and waits for the adapter’s safe stop. After worker loss, resume only from the child checkpoint. A side effect whose outcome cannot be established becomes `unknown`.

**[SC]** Hermes `agent/subagents/child_run.py` tracks child heartbeat/progress with different stale bounds for idle and in-tool work. **[INF]** TasselBot should not treat a heartbeat timeout as proof that an external action did not happen.

## Security and execution authority

Children inherit only explicitly narrowed grants. The same broker checks child calls, scheduled calls and direct user-facing calls. A child cannot impersonate a user approval, make its own policy change or inherit raw connector tokens. All approvals bind to the exact request and target.

## Verification strategy

Acceptance checks for delegation are specified in [../tasselbot/ACCEPTANCE_CRITERIA.md](../tasselbot/ACCEPTANCE_CRITERIA.md): isolation of child context, grant narrowing, deterministic concurrency limits, cancellation propagation, conflict reporting and parent-level evidence verification.

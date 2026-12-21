# Tool execution and authority

## Tool contract

Every callable capability is a versioned manifest entry:

```text
tool_id, version, input_schema, output_schema, effect_class,
resource_types, required_permissions, environment_requirements,
idempotency_class, timeout, data_sensitivity, availability_check
```

Effect class should distinguish `read`, `local_write`, `external_write`, `communication`, `financial`, `destructive` and `system_control`. The model may only request a registered tool. An argument validator rejects unknown fields, invalid paths and unsupported targets.

**[SC]** Hermes uses `tools/registry.py` for schema, handler, toolset and availability registration. **[SC]** `tools/mcp/manager.py` separates connection/discovery and registration. These are concrete registry patterns; TasselBot’s manifest and security labels are an independent design.

## Dispatch sequence

1. Model emits a structured call with tool ID and typed arguments.
2. Runtime resolves the manifest version and validates the JSON schema.
3. Scope engine checks user, workspace, agent, run, resource and environment grants.
4. Risk engine computes the action class. A valid user grant that covers this exact scope may authorize the action without another prompt; the broker asks only when policy requires fresh consent.
5. If approval is required, the broker persists the request and displays a redacted, legible preview. The user response binds to the canonical request digest, target, capability, agent/run and expiry.
6. Broker issues a short-lived signed permit binding the dispatch ID, arguments digest, target/resource scope, grant or approval record, expiry and worker fencing token.
7. For `ask`, persist the approval request but create no dispatch intent until approval is valid. For `allow`, the **Rust runtime/state store** commits the durable dispatch intent in a transaction before any adapter call. The transaction verifies the run is in a dispatchable state and the worker lease/fencing token is current. A unique `(run_id, step_id, call_id)` key and compare-and-set prevent another worker from creating the same intent.
8. The runtime atomically claims the recorded intent and consumes the single-use permit. Only that committed, claimed intent may be sent to an adapter.
9. Adapter validates the permit signature, intent ID, digest, target/scope, expiry and claim/fencing token before acting. It receives a stable idempotency key and returns typed result/evidence; it does not own the authoritative dispatch-intent record.
10. Rust runtime/state store persists the typed result and side-effect status in a transaction before another model call or dependent step.

## Dispatch intent ownership and recovery

The Rust runtime/state store is the authoritative owner of the durable dispatch-intent transaction. Intent states are `authorized` (committed, permit unconsumed), `dispatching` (one atomic claim consumed the permit), and terminal `completed`, `failed`, `not_started` or `unknown`. Both creation and the `authorized` → `dispatching` transition are guarded by the current run state, unique key and fencing token; a run in `pausing`, `paused` or `cancelling` cannot claim a new dispatch. After resume, the same unclaimed `authorized` intent may receive a replacement permit under a fresh fencing token only after the unchanged request and grant/approval are revalidated. A duplicate request with the same key returns the stored state/result or is rejected; it cannot create a second action attempt. A changed payload needs a new authorization and a new intent.

If the worker stops after intent commit but before it can prove whether the adapter began, recovery reconciles by dispatch ID with the adapter/provider. If the provider supports idempotency, pass the stable idempotency key on all transport retries. If it does not, do not replay an ambiguous external effect. Persist `confirmed`, `not_started`, `failed` or `unknown` and require review when the outcome cannot be established.

Permit consumption prevents duplicate authorization, not duplicate external effects. TasselBot does not claim exactly-once effects across a network or computer UI. Result persistence belongs to the Rust runtime/state store; adapters can provide reconciliation evidence but cannot replace the authoritative record. No new user approval is required when a still-valid grant already covers the action and its arguments have not changed.

**[SC]** Hermes `approval/tool_policy.py` uses strictest-match allow/ask/deny and binds approval to a canonical invocation digest. **[DOC]** Anthropic’s SDK README states that its allowlist auto-approves a tool but does not remove that tool from the model’s toolset. TasselBot’s UI should make both availability and permission state visible.

## Approval levels

| Tier | Example | Default |
|---|---|---|
| A: read-only scoped | Search files inside the selected project, read a user-selected web page. | Allowed when capability was explicitly granted. |
| B: bounded local write | Create or edit files inside the task workspace. | Ask on first task or show a diff/preview; allow session-scoped grant if user chooses. |
| C: external communication | Send a message, publish a post, create a ticket. | Ask for each exact recipient/content/target unless user configures a narrow repeat rule. |
| D: sensitive/destructive | Delete data, spend money, change account/security settings, install software, run privileged command. | Ask with effect summary and target; some operations may be denied by policy. |
| E: prohibited | Exfiltrate credentials, bypass controls, use untrusted approval state, modify protected system areas without a grant. | Deny. |

Approval UI must identify the effect, application/account, exact target, visible content, data leaving the device, and whether the approval is one-time or recurring. Redact secrets without hiding the action’s meaning.

## Computer environment abstraction

```text
EnvironmentProvider
  discover_capabilities() -> CapabilitySnapshot
  start(EnvironmentSpec, RunGrant) -> EnvironmentHandle
  execute(ToolRequest, DispatchPermit) -> ToolResult
  observe() -> Progress/Artifact events
  interrupt(Handle, CancellationToken)
  checkpoint() / resume(Checkpoint)
  close() -> CleanupReport
```

Implement local workspace, container/VM, browser and native macOS UI adapters separately. Each adapter advertises isolation facts such as host mount access, network policy, credential profile, persistence, resource limit and user visibility. Missing facts are `unknown`, not silently interpreted as isolation.

**[SC]** Hermes `terminal_backends/backends.py` routes to several execution backends; `terminal_backends/docker.py` includes Docker hardening and mount guards. **[DOC]** OpenAI’s Agents SDK README describes sandbox agents. Neither proves that a particular environment is safe for every action.

## Filesystem and terminal rules

- Canonicalize roots and resolve symlinks before access; deny traversal and protected paths.
- Use task-specific workspaces with explicit import/export actions.
- Run subprocesses with separate process groups, finite wall/CPU/memory/output limits and a cancellation channel.
- Do not inherit the whole host environment. Inject only specific credentials at the point of use.
- Record command, working directory, exit code, duration and output hashes; redact output before model context.
- Gate network access independently from filesystem access.
- Show file diffs and created artifacts in the UI; never silently overwrite a user file.

## Browser and native application automation

Browser adapter should use isolated profiles per user or task, expose the current origin and active identity, and present sign-in as a user-owned interaction. Authentication cookies stay in the browser profile and never enter model context. Before irreversible site actions, preview content and target and request approval.

Native macOS automation may require Accessibility, Screen Recording and/or Automation permissions based on the capability. Request only when the user starts that feature, explain what the permission enables, and degrade gracefully if denied. **[UNK]** No proprietary reference’s exact native permission requirement was verified.

## MCP and connector architecture

Treat each MCP server/connector as an untrusted capability provider. Registration requires a server identity, transport, tool schema, declared data categories, authentication boundary and owner scope. User approval is required before connecting a server or granting tools. Validate schemas and output size; apply per-tool risk policy; isolate tokens in the platform keychain and inject them only at dispatch.

On disconnect, revoke local tokens, disable derived capabilities, preserve audit records and explain whether remote grants need separate revocation. Connector discovery is not authorization.

**[SC]** Hermes `tools/mcp/manager.py` manages connection and discovery; that source does not imply TasselBot should trust server-provided descriptions or schemas without validation.

## Failure handling and observability

Tool results need typed outcomes: `success`, `rejected`, `timeout`, `cancelled`, `permission_required`, `environment_unavailable`, `transient_failure`, `permanent_failure`, `unknown_effect`. Retry only outcomes and effect classes declared safe. An external effect with unknown result must be reconciled, not replayed.

Record `tool.requested`, `tool.validated`, `approval.requested`, `approval.decided`, `dispatch.intent_committed`, `dispatch.claimed`, `permit.consumed`, `tool.started`, `dispatch.result_persisted`, `tool.completed`, `tool.failed`, `tool.effect_unknown` and artifact events. Each event includes run/step/dispatch IDs, manifest version, environment, resource, digest and redacted evidence.

## Execution authority

The model has no direct access to host processes, filesystem APIs, secrets, browser profile or connector token. The policy broker is the only component that can mint dispatch permits. The adapter rejects a permit whose digest, scope or expiry does not match the request. UI approval is an input to the broker, not a direct call to the tool.

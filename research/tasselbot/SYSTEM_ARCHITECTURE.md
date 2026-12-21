# TasselBot system architecture

## Recommended architecture

**[INF] Recommendation:** a macOS-first SwiftUI application with a separately supervised Rust runtime service. SwiftUI owns product presentation and native OS integration. Rust owns durable domain state, task scheduling, orchestration, policy decisions and tool contracts. A versioned local IPC boundary separates the UI from the worker so the window can close without dropping an active run.

This is an independent architecture. Hermes source supports selected patterns such as a separated loop, tool registry, scoped subagents and durable schedule ledger. No private reference backend is assumed.

```mermaid
flowchart LR
  U[User] --> UI[SwiftUI Desktop]
  UI <--> IPC[Versioned local IPC]
  IPC <--> RT[Rust Runtime Service]
  RT --> DB[(SQLite durable state and event log)]
  RT --> PLAN[Planner and verifier]
  RT --> POLICY[Policy and approval broker]
  RT --> MEM[Memory service]
  RT --> SCHED[Scheduler and occurrence queue]
  RT --> COORD[Delegation coordinator]
  PLAN --> REG[Tool registry]
  POLICY --> REG
  REG --> ENV[Environment providers]
  REG --> CON[Connector and MCP adapters]
  PLAN --> MODEL[Provider adapters]
  ENV --> FILES[Scoped workspace / isolated computer]
  UI --> KEY[macOS Keychain and permission APIs]
  KEY --> RT
```

## Trust and execution authority

The model proposes plans and tool requests. It cannot directly invoke host tools, access secrets or mutate durable state. Only the Rust policy broker can issue a short-lived dispatch permit after validating identity, capability scope, canonical arguments, risk class, approval and remaining budget. Tool adapters validate the same permit before effect. SwiftUI approval actions are signed/local IPC events to the broker, not direct tool calls.

## Major subsystem contracts

| Subsystem | Responsibility and internal components | Interface and state/lifecycle | Dependencies and failure modes | Security boundary and authority | Verification and evidence |
|---|---|---|---|---|---|
| SwiftUI desktop shell | Agent, conversation, objective/run, routine, memory, activity, settings, notifications and approval views. Native app lifecycle, accessibility and user takeover. | Versioned IPC requests and event stream. View state is reconstructed from runtime snapshots/events; no authoritative task state lives only in UI memory. | Depends on runtime service and OS APIs. Runtime offline, stale events, denied OS permission or UI crash show recoverable state. | UI has no direct filesystem/tool execution path. It holds no provider secret except OS-mediated entry to Keychain. | UI workflow and permission tests; offline/reconnect tests; VoiceOver/keyboard/reduced-motion checks. **[INF]** original UI requirements; product organization references preserved GrokBot research. |
| Rust runtime service | Objective/run state machine, event reducer, worker leases, budget enforcement, IPC, durable scheduler and orchestration. | Local IPC protocol: `CreateObjective`, `StartRun`, `Pause`, `Resume`, `Cancel`, `Approve`, `QuerySnapshot`, event subscription. Durable states and events in database. Service starts at user login only with explicit setting; UI can launch it. | Depends on database, OS process APIs, provider and environment adapters. Crash, lock contention, corrupt migration or IPC version mismatch. | Runtime is the sole execution authority; per-user OS identity; least-privileged filesystem and network. | Crash/restart injection, state replay, lease fencing, protocol compatibility and budget tests. **[SC]** Hermes splits loop, persistence and tool modules; design is independent. |
| Durable state store | Objectives, plan revisions, runs, events, approvals, routine occurrences, artifacts, memory metadata and leases. | SQLite with WAL; transactional event append and materialized projections; schema migration version. Terminal records retained by declared policy. | Runtime database layer. Disk full, lock timeout, corrupt page, failed migration. | Store under user account; OS file permissions; encrypt secrets via Keychain, not app DB. Data export/deletion policy is explicit. | Transaction interruption, backup/restore, migration rollback, corrupt/read-only diagnostics. **[SC]** Hermes uses SQLite-backed persistence/cron ledger; no claim about shared schema. |
| Planner, orchestrator and verifier | Context builder, plan proposer, deterministic plan validator, step scheduler, acceptance checks, replan manager and output composer. | Typed plan/step interface; run enters planning/ready/running/verifying states; each plan revision immutable. | Provider adapters, memory retrieval, tool manifest, budgets and durable state. Invalid graph, provider refusal, context overflow, conflicting result. | No direct execution; only returns proposed calls for broker evaluation. | Contract tests for graph validity, plan revision, result verification and uncertainty outcomes. **[DOC]/[SC]** Hermes iterative agent loop and SDK tool/guardrail patterns inform this subsystem. |
| Policy and approval broker | Identity, capability grant, risk classifier, canonicalizer, approval records, permit signer, quotas and revocation. | `authorize(request) -> deny/ask/permit`; approval transitions requested/allowed/denied/expired/revoked. Permit binds exact digest and expires quickly. | User identity, manifest registry, Keychain refs, durable state. Policy unreadable, stale grant, digest mismatch or approval IPC failure all deny. | Sole component allowed to mint dispatch permit; no model or child agent can alter policy. | Exact-argument binding, deny precedence, expiry, cross-agent scope, revoked token and fail-closed tests. **[SC]** Hermes `approval/tool_policy.py`; **[DOC]** Claude SDK permission distinction. |
| Tool registry and adapters | Versioned manifests, schema validator, connector/MCP registration, tool result normalization, call logs. | Registry snapshot per run; tool request/result protocol; adapters have lifecycle and availability checks. | Broker, environment providers, connectors and network. Schema drift, provider timeout, malicious tool output or missing capability. | Adapter must verify permit and resource scope. Tool output is untrusted data; secrets are redacted. | Malformed schema, output-size limit, output prompt injection, timeout and permit mismatch tests. **[SC]** Hermes central registry/MCP manager patterns. |
| Computer/environment providers | Scoped filesystem, terminal process, browser profile, isolated container/VM and native app adapter. | `start/execute/observe/interrupt/checkpoint/resume/close`; environment handle reports isolation and lifecycle facts. | Host OS, container engine, browser, permissions, workspace. Environment startup failure, lost process, stale profile, unexpected host mount. | Separate file/network/credential scopes per run; never label isolation stronger than measured properties. | Path traversal, symlink, network egress, resource limit, credential injection and cancellation tests. **[SC]** Hermes backend adapters/Docker controls; **[DOC]** OpenAI sandbox-agent concept. |
| Memory and context service | Transcript/episode/semantic/skill classes, scoped retrieval, memory proposals, redaction, consolidation and deletion. | Typed memory APIs; run-scoped context package with provenance; user edit/delete versioned event. | Durable store, search index, provider adapter. Stale facts, retrieval leakage, index lag, failed deletion propagation. | Scope validation before query and egress; no credentials; user controls capture and retention. | Cross-scope retrieval, deletion of derived records, provenance, stale-source and secret-redaction tests. **[SC]** Hermes memory provider, context fence and curator patterns. |
| Scheduler and event intake | Calendar/interval evaluation, timezone/DST rules, occurrence reservation, connector webhooks and notification triggers. | Versioned routine plus unique occurrence; claim lease; occurrence state pending/claimed/dispatched/completed/missed/unknown. | Database clock, OS launch/background policy, optional connector. Sleep, DST, missed tick, duplicate event, network replay. | Routine snapshots carry scoped grant; every occurrence uses the policy broker. | DST matrix, duplicate trigger, catch-up, crash after claim/dispatch and cancellation tests. **[SC]** Hermes cron definition/tick/missed/ledger separation. |
| Delegation coordinator | Child-run creation, profile specialization, context package, capability narrowing, concurrency limits, result schema and aggregation. | Linked parent/child run IDs and dependency edges; child states and artifacts are durable; cancellation propagates by policy. | Orchestrator, state store, provider adapters and environment. Child stalls, conflicting artifacts, partial result or worker loss. | Child receives no ambient parent credentials or unrestricted context; broker checks each child call. | Context isolation, aggregate budget, conflict, timeout, result validation and parent verification tests. **[SC]** Hermes subagent construction/heartbeat and OpenAI SDK handoff concepts. |
| Provider and connector adapters | Model provider resolution, token streaming, response normalization, cost/usage capture and connector account access. | Versioned adapter contract; model/provider recorded per call; pinned routes cannot fail over silently. | Network, Keychain, provider API and connector policy. Rate limit, auth expiry, schema changes, provider outage. | Tokens in Keychain, least scope, per-provider egress disclosure and redaction. | Contract suite per provider, fallback policy, credential revocation, timeout and data classification tests. **[DOC]** xAI public API and adjacent SDK evidence do not reveal proprietary app routing. |

## State, event and data boundaries

- **Local authoritative state:** user profile metadata, agent definitions, objectives, run state, approvals, routines, event log, memory and artifact metadata. The database may contain sensitive user content. Milestone 0 must decide app-layer encryption or a documented equivalent; do not claim encryption at rest merely because files live in a user account or FileVault may be enabled.
- **Secret store:** provider/API and connector tokens in macOS Keychain, referenced by opaque key IDs. The signed runtime may access its approved Keychain group; secrets never cross UI/runtime IPC as values and are never serialized into model context or logs.
- **Workspace data:** task-scoped files in an application-managed workspace with explicit user imports/exports.
- **External egress:** model providers, MCP servers and connectors receive only the data required for the requested operation; record provider and data class in the audit event.
- **Future sync:** a later subsystem, opt-in and end-to-end encrypted if feasible. It must define conflict resolution, device identity, deletion tombstones and whether execution leases move across devices before it ships.

## Failure containment

If any runtime service, store, permission broker or adapter cannot prove its current state, prevent new high-impact dispatch. Keep the UI available for review and export where possible. A local service crash must not erase task state. A provider outage must not block task inspection, editing, cancellation or memory deletion.

## Verification strategy

Use unit tests for reducers, policy evaluation, schedule math and schemas; integration tests for SQLite, IPC, Keychain and environment adapters; fault-injection tests around every side-effect boundary; and end-to-end UI tests for create/approve/cancel/resume/verify. Detailed measurable criteria are in [ACCEPTANCE_CRITERIA.md](ACCEPTANCE_CRITERIA.md). The project has not been implemented or tested in this research pass.

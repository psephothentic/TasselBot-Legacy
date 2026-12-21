# TasselBot capability specification

Each capability is a product contract implemented through the runtime architecture. “MVP” marks scope for the first vertical slice; later capabilities require the same policy and durability foundations.

| ID | Capability | Requirements | Priority | Acceptance reference |
|---|---|---|---|---|
| CAP-01 | Agent profiles | Stable ID; role/instructions; model policy; capability grants; memory scope; version history; pause/archive/delete. | MVP | AC-01, AC-02 |
| CAP-02 | Durable objectives and plans | Objective with measurable success conditions; typed plan/dependencies; plan revision; pause/resume/cancel; evidence-backed completion. | MVP | AC-01, AC-03, AC-04 |
| CAP-03 | Provider orchestration | Adapter contract; provider/model capture; streaming; usage/budget; explicit pinned route; compatible declared fallback only. | MVP | AC-08 |
| CAP-04 | Tool registry and authority | Versioned manifest, schema validation, effect class, scoped grant, exact-call approval, audit event and typed result. | MVP | AC-02, AC-05 |
| CAP-05 | Local workspace execution | Scoped file read/write and terminal behind an environment provider; process/output/resource limits; artifact and diff review. | MVP, limited | AC-06 |
| CAP-06 | Recovery and observability | Event log, checkpoint, worker lease, crash resume, budget, retry class, unknown effect state and factual progress UI. | MVP | AC-03, AC-04 |
| CAP-07 | Memory | Transcript, episodic and semantic records; scoped retrieval; provenance; edit/pin/delete/export; skills as reviewed proposals. | Phase 2 | AC-07 |
| CAP-08 | Routines | Timezone-aware one-time/recurring schedule; occurrence ID; catch-up policy; per-run permissions/budget; pause and notifications. | Phase 3 | AC-09 |
| CAP-09 | Browser and connectors | Isolated browser profiles; MCP/connector registration; token in Keychain; least scope; disconnect/revoke flow. | Phase 3 | AC-10 |
| CAP-10 | Multi-agent delegation | Scoped child identity, context and capabilities; finite budget/deadline; concurrency; child artifacts; parent verification. | Phase 4 | AC-11 |
| CAP-11 | Native desktop integration | SwiftUI app, local worker IPC, notifications, file chooser, keychain and just-in-time macOS permissions. | MVP shell; permissions phased | AC-12 |
| CAP-12 | Data and privacy controls | Local-first state, export, data class/egress disclosure, retention, deletion, redacted logs and optional later sync. | MVP | AC-07, AC-13 |

## Capability boundaries

- A capability is a user-visible function and a runtime-enforced grant. It is not a prompt instruction.
- Provider model calls are separate from computer/tool execution grants.
- A profile can request a capability, but only the user or policy configuration grants it.
- Routine and child work use the same broker as interactive work.
- A connector’s successful authentication does not authorize every action available from that connector.
- Memory access is a capability with scope; retrieved context cannot grant new tool authority.

## Non-functional requirements

- **Durability:** no accepted objective or approved action is lost silently after a process crash.
- **Reliability:** retries are bounded and classified; unknown external outcomes are surfaced.
- **Security:** least privilege, fail-closed policy and isolated environment boundaries.
- **Privacy:** local-first task data; provider/connector egress is visible and minimized.
- **Responsiveness:** progress and approvals remain usable while a worker is active; long work does not block UI.
- **Accessibility:** keyboard, VoiceOver and reduced-motion support; no state conveyed by color alone.
- **Auditability:** every effect has a run/step/tool/approval link.
- **Modularity:** provider, environment, connector and storage adapters follow versioned interfaces.

## Excluded claims

These requirements do not promise equivalence with GrokBot, OpenAI Dots, Claude Duet or Meta Muse. They describe an independent product. Named reference identities and evidence gaps are documented in [../autonomous-agents/CAPABILITY_MATRIX.md](../autonomous-agents/CAPABILITY_MATRIX.md).

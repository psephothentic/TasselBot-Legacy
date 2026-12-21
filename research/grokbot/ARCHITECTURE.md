# Architecture research and proposal

## What the evidence establishes

- **[P]** xAI's official Python SDK README describes a gRPC client for xAI APIs, synchronous and asynchronous interfaces, streaming, function calling, model information and deferred chat. It says the underlying API is stateless while the SDK's chat object makes multi-turn message management convenient. **[P]** These are public API/SDK details only.
- **[S]** An unofficial clone describes chat, Bot roles, Routines, computer activity and Bot handoff. It openly states its computer activity is simulated. **[U]** This does not reveal xAI's actual service decomposition, databases, orchestration, tenancy or model-routing implementation.
- **[O]** No target binary or runtime was inspected. There are no reverse-engineering results.

No server-side architecture should be inferred from a product behavior. “Persistent computer,” if confirmed later, would not establish whether it is a VM, container, remote browser, cloud workstation or another service.

## Independent TasselBot architecture

**[I]** Build around stable domain contracts and adapters. Keep the app shell, task engine, provider, tool policy, persistence and computer execution independently replaceable.

```mermaid
flowchart LR
    UI[Desktop UI candidate] --> API[Application facade]
    API --> Domain[Agent and objective domain]
    Domain --> Engine[Durable run engine]
    Engine --> Store[(Local durable store)]
    Engine --> Model[Model gateway]
    Model --> Provider1[Provider adapter: xAI]
    Model --> ProviderN[Other provider adapters]
    Engine --> Broker[Tool and approval broker]
    Broker --> Connector[App connectors]
    Broker --> Computer[Computer provider interface]
    Computer --> Isolated[Restricted browser / workspace]
    Store --> Events[Event projection]
    Events --> UI
```

**[I]** Suggested module responsibilities:

1. **App shell and application facade:** UI state, navigation, accessibility, local notifications and IPC. The facade exposes domain commands and event subscriptions; it should not own policy logic.
2. **Agent domain:** profiles, versions, objectives, assignments, handoffs and memory scopes.
3. **Durable run engine:** leases, checkpoints, event log, idempotency, retries, cancellation, deadlines and restart recovery.
4. **Model gateway:** provider adapters, request shaping, streaming, token/usage metadata, deadlines and explicit fallback rules.
5. **Tool broker:** schema validation, permission evaluation, approval flow, invocation and outcome reconciliation. The model never receives a direct OS handle.
6. **Computer provider interface:** browser, filesystem and terminal capabilities behind scoped sessions. Start with the narrowest local provider; keep remote or container providers as adapters.
7. **Persistence and sync boundary:** repository interfaces and migrations around one local store for the first user. Add sync only after conflict, account and key-management requirements are known.
8. **Event projection:** rebuildable views for the timeline, routine history, approvals and result list.

## Data flow and boundaries

**[I]** On a user request, the application facade commits the objective/run and event before starting model work. The model gateway returns text or structured tool proposals. The broker validates each proposal against the current grant, pauses for approval if needed, invokes an adapter and records the result. The engine checkpoints state and resumes or finishes. The UI reads an event projection and can reconnect without losing the timeline.

The model provider, app connector, computer environment, local store and UI are separate trust boundaries. Provider calls may transmit user instructions, selected context and tool results. Connector calls transmit the action payload to that connector. Local computer access can expose files and logged-in sessions. **[I]** Require an explicit data-scope view and per-boundary configuration; do not imply “local app” means all processing is local.

## Persistence and synchronization

**[U]** Grok Bot's database, sync and retention behavior are unknown. **[I]** For TasselBot, start local-first with a transactional store for profiles, objectives, runs, events, memory metadata, schedules and approval records. Keep secret material in the OS credential store and encrypted references in the database. Use an export format for user-owned content. Do not place a sync protocol in the MVP until multi-device consistency and account ownership are settled.

## Provider and model orchestration

**[P]** The official xAI API surface documents model IDs, streaming and tool-call support in its SDK. **[U]** There is no evidence that Grok Bot makes these provider choices visible or uses the external API.

**[I]** TasselBot should store an agent's provider/model policy as configuration and snapshot it onto each run. Support an explicit model choice first; a routing policy can later select by capability, latency, cost or privacy. Any fallback should be opt-in or clearly announced, and the run record should retain provider, model, request IDs, usage and retry state without storing unnecessary prompt contents in logs.

## Computer execution and isolation

**[U]** The reference's alleged persistent computer implementation and isolation boundaries are not verified. **[I]** Define a `ComputerProvider` contract around `create_session`, `inspect`, `navigate`, `read_file`, `write_file`, `run_command`, `pause`, `take_over`, `resume` and `destroy`. Keep file and network scopes explicit. A local provider can operate within user-selected folders; a remote/container provider can be evaluated later. Do not couple task scheduling to a browser vendor or a specific container runtime.

## SwiftUI + Rust evaluation

The original GrokBot-only pass evaluated this as a candidate and deferred selection. The expanded agent-systems research now recommends a Mac-first SwiftUI client with a separately supervised Rust runtime service over versioned local IPC. This is an independent TasselBot recommendation, not evidence about GrokBot. See [TECHNOLOGY_EVALUATION.md](../tasselbot/TECHNOLOGY_EVALUATION.md).

| Dimension | SwiftUI app + Rust core assessment |
|---|---|
| Native macOS UI | **[I]** Good fit for a Mac-first desktop surface, platform conventions and system integrations. Confirm window layout, accessibility, notifications, menus and background behavior in a small spike. |
| Durable shared logic | **[I]** Rust owns the domain engine, event types, persistence coordination and tool policy behind versioned local IPC. Keep UI-specific code in Swift; use IPC instead of in-process FFI in the first milestone. |
| Distribution and permissions | **[I]** macOS signing, notarization, App Sandbox and user-granted Accessibility/Automation/Screen Recording permissions need an early prototype. Rust does not remove those OS constraints. |
| Cross-platform product reach | **[I]** SwiftUI makes a macOS-first UI direction; it does not by itself supply a Windows/Linux desktop client. A Rust core can be reused, but another UI shell would still be needed. |
| Operational complexity | **[I]** Two languages and an FFI/IPC boundary add build, crash-reporting, schema and debugging work. Keep the boundary versioned and small. |
| Always-on work | **[U]** The product requirement is unknown. Test sleep, app quit, login startup and background execution before assuming a desktop process can satisfy scheduled work. |

**[I]** Validation gate: prototype signing, Keychain access, background service lifecycle, IPC and durable restart recovery for the recommended hybrid. If those tests reveal disproportionate risk, compare a focused all-Swift runtime boundary before committing to broader implementation. If Windows/Linux or server-hosted continuous work becomes an early requirement, revisit the UI shell and worker placement.

## Modularity rules

- **[I]** Keep provider protocol types independent of any SDK response model.
- **[I]** Keep tool policy independent of prompts and model adapters.
- **[I]** Separate agent/profile, objective and run records.
- **[I]** Separate UI projections from the authoritative event log.
- **[I]** Keep computer access behind a capability-scoped provider interface.
- **[I]** Treat sync, cloud accounts and multi-user tenancy as optional adapters until requirements are verified.

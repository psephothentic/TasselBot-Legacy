# Independent implementation blueprint

This is a TasselBot design proposal, not an assertion about Grok Bot's internals. Product claims remain tagged in [FEATURE_INVENTORY.md](FEATURE_INVENTORY.md); open requirements are in [UNKNOWN_AND_ASSUMPTIONS.md](UNKNOWN_AND_ASSUMPTIONS.md).

## First development milestone: durable single-agent work loop

**[I]** Build one end-to-end teammate workflow before adding a persistent computer or multi-agent scheduling:

1. Create a named Bot with role instructions and an explicit model policy.
2. Create an objective with a user-visible desired result and acceptance criteria.
3. Start a durable run, stream events into a work timeline and recover the state after app restart.
4. Call a model through an adapter. The xAI API can be evaluated as one adapter using its documented streaming/tool-call surface, but the product must not require xAI.
5. Let the model propose one read-only tool call. Validate and execute it through a broker; provide an approval preview for a representative write action, without executing the write in the first milestone.
6. Produce a final result with linked evidence/tool outputs and a clear success, failure or waiting state.
7. Allow the user to cancel the run and inspect its event history.

This milestone validates the core contract: a teammate is a configurable agent, an objective is durable work, a run is recoverable execution, and tools cross an explicit policy boundary.

### Milestone acceptance criteria

- A process restart does not lose the objective, run state or event history.
- A run has a stable ID and clear states for queued, running, waiting for approval, succeeded, failed and cancelled.
- Streaming updates the timeline without making the UI the source of truth.
- The selected provider/model and tool results are recorded per run; secrets and unnecessary prompt contents are absent from routine logs.
- A tool proposal with invalid schema or insufficient grant is rejected before invocation.
- Approval is tied to the exact proposed action and is invalidated when the payload changes.
- The user can distinguish model output, tool evidence and a verified completion result.

These are TasselBot requirements **[I]**, not observed Grok Bot behaviors.

## Technology validation spike

The expanded agent-systems research recommends a Mac-first SwiftUI + Rust architecture with a versioned local IPC boundary. Validate the highest-risk integration points before broad implementation:

- signed packaging for the SwiftUI app and Rust worker;
- LaunchAgent lifecycle and explicit background setting;
- Rust service access to Keychain without secrets crossing UI/runtime IPC; and
- durable restart recovery, cancellation, streaming, accessibility and error reporting.

Confirm whether near-term product scope is macOS-only or requires Windows/Linux. The spike should result in an architecture decision record and may revise the recommendation if the measured risks warrant it. See [TECHNOLOGY_EVALUATION.md](../tasselbot/TECHNOLOGY_EVALUATION.md) for the unified evaluation.

## Initial GrokBot-only staged roadmap (superseded)

This milestone sequence predates the expanded research and is retained for traceability. The authoritative plan is [../tasselbot/IMPLEMENTATION_ROADMAP.md](../tasselbot/IMPLEMENTATION_ROADMAP.md).

| Stage | Scope | Exit condition |
|---|---|---|
| M0 | Durable single-agent work loop, model adapter, read-only tool and exact-action approval preview. | State recovery, provider isolation and policy boundary are demonstrated. |
| M1 | Scoped memory and reusable Bot profiles; edit/forget and profile versioning. | Context assembly is inspectable and memory deletion is reliable. |
| M2 | Routine scheduler with time zone, occurrence IDs, missed-run policy and run history. | Restart/reconnect does not duplicate an occurrence. |
| M3 | Restricted browser and selected-workspace file provider, user takeover and session lifecycle. | User can inspect and stop computer actions; isolation and permission prompts are documented. |
| M4 | Bot handoff and group work with explicit context grants and return events. | Parent/child run ownership is clear and cross-Bot context is bounded. |
| M5 | Optional sync or hosted worker only if requirements call for multi-device or always-on execution. | Account, key ownership, encryption, conflict and retention decisions are reviewed. |

## Suggested module boundaries

Keep modules replaceable: `agent-domain`, `objective-engine`, `event-store`, `memory-store`, `routine-scheduler`, `model-gateway`, `tool-broker`, `connector-adapters`, `computer-provider`, `sync-adapter` and `desktop-shell`. Prefer typed domain events and versioned adapter contracts over a provider-specific agent framework.

## Features that can be independently implemented

- Agent profiles, task threads and lifecycle states.
- Durable objectives, checkpoints, retries and event replay.
- User-controlled memory and context assembly.
- Routines and proactive runs.
- Tool schema validation, capability grants and action-bound approvals.
- Browser/file/terminal adapters with clear isolation and takeover contracts.
- Bot handoffs and group work.
- Provider adapters for xAI and other supported model APIs.
- Native desktop navigation, notifications and review flows.
- Export, backup and local data controls.

All are feasible without proprietary Grok Bot code, artwork, credentials, private services or server details. Behavior-level fidelity still requires product evidence before it can be claimed.

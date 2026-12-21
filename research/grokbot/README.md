# Grok Bot research and TasselBot blueprint

**Research date:** 2026-12-21

**Reference target:** xAI Grok Bot, the AI teammate product linked as `x.ai/bot` in a third-party project. This is not a study of the Grok chat model by itself.

## Executive finding

The available evidence is too thin to describe Grok Bot's server-side architecture or to claim direct fidelity to its workflows. The product landing page and xAI documentation host were blocked by this task's enforced outbound network policy. No authorized Grok Bot account/session or application binary was available. The only product-specific feature descriptions in hand are from an explicitly unofficial open-source clone; those are useful leads, not verification.

The first-party xAI Python SDK repository does document a public API with synchronous and asynchronous clients, multi-turn message helpers over a stateless API, streaming, model discovery, function calling, structured outputs, reasoning options and deferred chat. That verifies capabilities of xAI's public API, **not** that Grok Bot uses the SDK or exposes those settings to users.

The rest of this package separates product evidence from an independent design for TasselBot. It proposes a durable task engine, explicit policy broker, isolated computer execution, scoped memory, a routine scheduler and provider adapters. This GrokBot-only pass left the stack open; the expanded agent-systems research now recommends a Mac-first SwiftUI + Rust baseline, with packaging, IPC and Keychain risks to validate in the first spike. See [the unified technology evaluation](../tasselbot/TECHNOLOGY_EVALUATION.md) and [implementation roadmap](../tasselbot/IMPLEMENTATION_ROADMAP.md). This remains a TasselBot recommendation, not a claim about GrokBot internals.

## Evidence labels

- **[P] First-party public technical documentation:** verified from a first-party technical source. The xAI SDK facts in this package use this label and apply only to the public SDK/API.
- **[O] Directly observed:** seen in an authorized Grok Bot UI or binary. There are no [O] product observations in this pass.
- **[S] Secondary report:** a third party describes a product behavior. Treat it as a lead until independently corroborated.
- **[I] Inference / TasselBot proposal:** an independent engineering recommendation, not a claim about Grok Bot.
- **[U] Unknown:** evidence is missing or insufficient.

These labels are applied to substantial claims throughout the documents. A third-party implementation's own behavior may be directly observed in its source description, but it is not direct observation of xAI's product.

## Verified findings and limits

- **[P]** The xAI SDK README says its Python SDK uses gRPC, offers sync and async clients, describes the underlying API as stateless, and documents chat history helpers, streaming, function calling, model discovery, structured output, reasoning and deferred chat. See [SOURCES.md](SOURCES.md#s2--official-xai-python-sdk-readme).
- **[S]** An unofficial clone README describes separate named Bot roles and threads, a screen/activity panel, routines, sign-in check-ins and Bot handoffs. The same README says the clone simulates the computer panel and says it is not affiliated with xAI. See [SOURCES.md](SOURCES.md#s1--unofficial-grokbot-clone-readme).
- **[U]** No first-party Grok Bot technical documentation, target UI session, supported platform matrix, storage specification, permission model or application binary was available.
- **[I]** TasselBot can independently implement the teammate workflow without adopting a proprietary server design: model adapters, durable objectives and runs, memory scopes, scheduling, policy gates, computer adapters and UI state are separable modules.

## Deliverables

- [FEATURE_INVENTORY.md](FEATURE_INVENTORY.md) — feature-by-feature status against the research scope.
- [UI_UX.md](UI_UX.md) — observable evidence boundary and an independently designed workflow/UI model.
- [BEHAVIORAL_MODEL.md](BEHAVIORAL_MODEL.md) — task, objective, routine, tool and handoff state models.
- [ARCHITECTURE.md](ARCHITECTURE.md) — evidence limits and proposed modular system, including SwiftUI + Rust evaluation.
- [SECURITY_AND_PERMISSIONS.md](SECURITY_AND_PERMISSIONS.md) — knowns, unknowns and a concrete trust/permission design.
- [UNKNOWN_AND_ASSUMPTIONS.md](UNKNOWN_AND_ASSUMPTIONS.md) — prioritized open questions and design assumptions.
- [IMPLEMENTATION_BLUEPRINT.md](IMPLEMENTATION_BLUEPRINT.md) — staged build plan and first milestone.
- [SOURCES.md](SOURCES.md) — source register, retrieval status and evidence quality.

## Research and toolchain note

The repository contains no Grok Bot app, installer or binary. The pinned REA 7.2.0 / Ghidra 12.2 provider was checked with the scoped REA doctor: its Ghidra and Codex registration checks passed. REA also reports the selected skill copy as missing, so its broader environment-health flag is false. No setup or native MCP repair was attempted, and no binary analysis was run. There are no static-analysis results to report.

Outbound access to `x.ai` and `docs.x.ai` failed at the environment tunnel; the selected environment reports an enforced restricted egress policy. This is a research-access limitation, not evidence that the product or its site is unavailable to users.

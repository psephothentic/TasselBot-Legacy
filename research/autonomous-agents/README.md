# Autonomous agent systems research

**Research snapshot:** 2026-12-21
**Purpose:** inform an independently engineered TasselBot teammate application.
**Primary product reference:** GrokBot, as documented in the preserved [GrokBot research](../grokbot/README.md).

## Executive summary

The named reference identities are not equally verifiable. **[UNK]** No official OpenAI repository or official technical document identifying an autonomous teammate product called “OpenAI Dots” was located in the inspected public source set. **[UNK]** The same is true for “Anthropic Claude Duet.” Official adjacent evidence exists for the [OpenAI Agents SDK and Codex](OPENAI_DOTS.md) and for the [Claude Agent SDK and Claude Code](CLAUDE_DUET.md), but those are not treated as the named products. **[DOC]** The official `facebookresearch/MUSE` repository is a multilingual word-embedding project, not an agent application. A separate official `facebookresearch/sgl-muse-mega` repository concerns serving Muse Spark Open model workloads; this is model-serving evidence, not a teammate or autonomous-agent product. **[UNK]** “Meta Muse” as a desktop teammate identity remains unresolved.

**[SC]** The strongest inspectable agent implementation in this study is Nous Research’s MIT-licensed Hermes Agent repository. At pinned commit `ed86c3782dc7314bff6f168a8dbe77511a1f68db`, the source includes an iterative agent loop, provider-specific API modes, tool registry and MCP manager, policy-based approvals, scoped subagent execution, persistent scheduled jobs, execution ledgers, memory providers, a skill curator and multiple terminal backends. The code supports several useful design patterns, but it does not prove that proprietary products use the same architecture.

**[INF]** TasselBot should retain GrokBot as the product-organization reference and implement its own identity and workflows. A Mac-first **SwiftUI client + Rust runtime** is the recommended baseline: SwiftUI for desktop interaction and native permissions; Rust for the durable execution state machine, policy broker, scheduler and portable tool contracts. Run the worker independently from the UI so closing the window does not silently destroy a task. Cross-device continuous execution requires an explicitly designed remote worker and sync boundary; it should not be implied by a desktop client.

## Evidence labels

- **[SC] Source-code verified:** inspected in the named public repository at a pinned commit. This verifies that the cited code contains the described behavior, not production reliability outside that implementation.
- **[DOC] Officially documented:** stated in first-party product, project or technical documentation.
- **[OBS] Directly observed:** seen in an authorized product UI or artifact. No target product UI or binary was directly observed in this research pass.
- **[INF] Inferred:** engineering interpretation or TasselBot proposal, not a claim about a reference system.
- **[UNK] Unknown:** the available evidence does not establish the claim.

## Findings that should guide implementation

1. **Make execution durable before making it autonomous. [INF]** Persist objective, plan revision, action intent, approval, tool result and verification evidence. Resume only from a known checkpoint. Treat an interrupted external side effect as `unknown` until reconciled; do not blindly retry it.
2. **Keep model reasoning outside the authority boundary. [INF]** The model may propose a tool call. A deterministic broker validates capability, arguments, scope, risk, approval and budget before dispatch.
3. **Keep memory explicit and scoped. [INF]** Transcripts, episodic task records, semantic user preferences and reusable skills should be different records with different retention and deletion behavior.
4. **Delegate contracts, not unrestricted context. [INF]** Child agents receive a scoped goal, selected context, tool grants, budget and deadline. The parent reviews their results as untrusted proposals and verifies the combined result.
5. **Represent schedules as occurrences. [INF]** A routine definition and an execution occurrence are different records. Give each occurrence an idempotency key and a declared catch-up policy.
6. **Observe the run. [INF]** Every state change, approval decision, tool start/result, retry, checkpoint and verification outcome needs a timestamped event and a user-visible status.

## Document map

### Reference systems and evidence

- [OpenAI Dots identity and adjacent evidence](OPENAI_DOTS.md)
- [Claude Duet identity and adjacent evidence](CLAUDE_DUET.md)
- [Meta Muse identity and adjacent evidence](META_MUSE.md)
- [Hermes Agent source investigation](HERMES_AGENT.md)
- [Capability matrix](CAPABILITY_MATRIX.md)
- [Architecture comparison](ARCHITECTURE_COMPARISON.md)
- [Source register and pinned revisions](SOURCES.md)

### Engineering patterns

- [Autonomous runtime](AUTONOMOUS_RUNTIME.md)
- [Memory and learning](MEMORY_AND_LEARNING.md)
- [Tool execution and authority](TOOL_EXECUTION.md)
- [Multi-agent collaboration](MULTI_AGENT_SYSTEM.md)
- [Reliability and recovery](RELIABILITY_AND_RECOVERY.md)

### TasselBot design package

The product specification and proposed architecture start in [../tasselbot/PRODUCT_REQUIREMENTS.md](../tasselbot/PRODUCT_REQUIREMENTS.md). GrokBot remains the primary product workflow reference. The other references inform runtime engineering only where evidence supports the comparison. TasselBot’s layout, language, artwork and visual system must be original.

## Scope and limitations

- **[UNK]** GrokBot product UI, official product-specific technical docs, exact data retention and the underlying service architecture were not independently observed. The preserved GrokBot folder records the earlier access limits and evidence boundary.
- **[UNK]** Public-source discovery cannot prove that a product or document does not exist. The “Dots,” “Duet” and “Meta Muse” identity checks are bounded to the named official repositories and public technical sources listed in [SOURCES.md](SOURCES.md).
- **[OBS]** No authorized proprietary product binary was supplied. No REA/Ghidra analysis was performed. No reverse-engineering result is claimed. The previously validated REA/Ghidra workflow was not reinstalled or repaired.
- **[SC]** Hermes is licensed under MIT at the pinned revision, with an additional notice that forks and redistributions must use their own Google Cloud OAuth client and must not reuse Nous Research’s client ID. This research cites source and does not copy source into TasselBot.
- This package is a design investigation, not an implementation. Acceptance criteria are specifications; they were not run against an application.

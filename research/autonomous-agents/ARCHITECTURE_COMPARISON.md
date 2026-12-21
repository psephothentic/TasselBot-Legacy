# Architecture comparison

## Evidence quality by reference

| Reference | Evidence available | Confidence in product claims | Confidence in implementation patterns |
|---|---|---:|---:|
| GrokBot | Earlier package has first-party xAI SDK evidence, unofficial clone leads and no direct target UI/binary observation. | Low for product details; [UNK] for internals. | Low for product architecture; public xAI API only. |
| OpenAI Dots | No official Dots repo or product-specific technical document found in the inspected source set. OpenAI Agents SDK and Codex are adjacent first-party systems. | None for Dots behavior. | Medium/high for the adjacent SDK/CLI concepts described in official READMEs. |
| Claude Duet | No official Duet repo or product-specific technical document found in the inspected source set. Claude Agent SDK and Claude Code are adjacent first-party systems. | None for Duet behavior. | Medium/high for adjacent tool permissions, hooks and coding-agent workflows. |
| Meta Muse | Official MUSE repo is an embedding project; SGL Muse Mega is a model-serving optimization. | None for a teammate product. | Medium for the distinct model/serving topics only. |
| Hermes Agent | Public MIT repository with extensive source and developer docs, pinned at `ed86c3782dc7314bff6f168a8dbe77511a1f68db`. | High for inspected code behavior, not for external production outcomes. | High for patterns directly present in source. |

## Patterns with useful evidence

### 1. Iterative model/tool loop

**[SC]** Hermes `agent/conversation_loop.py` and its agent-loop documentation show a repeated turn structure: build context/tool schemas, call a provider, dispatch returned tools, append tool outcomes and call the provider again. OpenAI’s official Agents SDK documentation also exposes agents, tools, handoffs, guardrails and sessions **[DOC]**. Anthropic’s SDK README exposes an async query/client and permission callbacks **[DOC]**.

**[INF] TasselBot choice:** use one explicit turn orchestrator around provider adapters and typed tool results. Do not make one enormous prompt responsible for budgets, permissions or durability.

**Risk:** iterative model tool use can loop or make low-quality plans. Add finite budgets, repeat detection, progress checks and an independent verifier.

### 2. Durable routine execution

**[SC]** Hermes separates cron job definitions (`cron/jobs.py`), ticks (`cron/scheduler.py`), missed-run policy (`cron/missed_runs.py`) and durable attempt ledger (`cron/executions.py`).

**[INF] TasselBot choice:** persist routine definition, occurrence and run separately. Reserve occurrence IDs before dispatch; record a tool-side-effect state such as `not_started`, `in_flight`, `confirmed`, `failed` or `unknown`.

**Risk:** durable local state does not make an external email, payment or browser action exactly once. Reconciliation must resolve ambiguous outcomes; otherwise the system should surface `unknown` and ask the user.

### 3. Explicit permission broker

**[SC]** Hermes `approval/tool_policy.py` supports allow/ask/deny, strictest-match rules, exact invocation binding and fail-closed policy loading. **[DOC]** Anthropic’s SDK README distinguishes an auto-approval allowlist from the tools available to the model. **[DOC]** OpenAI’s Agents SDK documents human-in-loop and guardrails.

**[INF] TasselBot choice:** use a single broker through which every tool invocation passes, including delegated and scheduled work. Evaluate final canonical arguments. Bind approval to the user, agent, tool, resource, arguments, time and requested scope.

**Risk:** broad “always allow” grants and hidden OAuth scopes can become confused-deputy paths. High-impact effects should require a fresh, legible approval.

### 4. Context-scoped subagents

**[SC]** Hermes `agent/subagents/spawn.py` creates child agents with fresh conversation state and reduced tool access; parents receive a summary. OpenAI’s SDK docs describe handoffs and agent-as-tool patterns **[DOC]**.

**[INF] TasselBot choice:** represent delegation as a durable child run linked to a parent objective. Give it a narrow task contract, artifact list, context package, permitted tools, finite budget and deadline. Validate output schema and verify the combined deliverable.

**Risk:** a summary can hide uncertainty or omit evidence. Persist child artifacts/evidence and let the parent inspect them before completion.

### 5. Memory boundaries and learning

**[SC]** Hermes memory provider management, recalled-context fences and a skill curator show separate memory hooks and reusable artifacts. **[DOC]** OpenAI and Anthropic adjacent SDKs document sessions, but sessions should not be conflated with semantic long-term memory.

**[INF] TasselBot choice:** separate transcripts, task episodes, semantic preferences, learned workflow proposals and executable skills. Make memory provenance, scope, confidence, retention and deletion visible.

**Risk:** retrieval can expose stale or cross-scope facts; provider memory calls can leak content. Apply scope checks and redaction before retrieval and before external-provider egress.

### 6. Environment abstraction

**[SC]** Hermes routes terminal execution through different backend adapters and has a Docker backend with resource and capability restrictions. **[DOC]** OpenAI’s Agents SDK documents sandbox agents for long-horizon work.

**[INF] TasselBot choice:** define a `ComputerEnvironment` interface with capability discovery, scoped filesystem, browser profile, process execution, lifecycle and isolation metadata. Use separate implementations for local project, container/VM and native macOS application control.

**Risk:** process isolation does not automatically constrain network, credentials, host mounts or UI automation. Report the real boundary per adapter and fail closed when required controls are unavailable.

## Proprietary architecture: no synthesis by analogy

**[UNK]** Similar user-facing words—agent, routine, computer, memory, collaboration—do not prove similar server implementations. No database, service topology, queue, encryption design, deployment model or backend language is attributed to GrokBot, Dots, Duet or Meta Muse. TasselBot’s proposed architecture is independent and labeled as such in [../tasselbot/SYSTEM_ARCHITECTURE.md](../tasselbot/SYSTEM_ARCHITECTURE.md).

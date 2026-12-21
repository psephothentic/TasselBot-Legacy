# Sources and evidence register

**Research snapshot:** 2026-12-21 UTC. **Retrieval:** GitHub sources were inspected through the configured GitHub connector. The reference GrokBot research register is [../grokbot/SOURCES.md](../grokbot/SOURCES.md). All repository links below pin a commit unless marked as an official documentation URL.

## Hermes Agent source code

Official repository: [`NousResearch/hermes-agent`](https://github.com/NousResearch/hermes-agent)
Pinned commit: [`ed86c3782dc7314bff6f168a8dbe77511a1f68db`](https://github.com/NousResearch/hermes-agent/commit/ed86c3782dc7314bff6f168a8dbe77511a1f68db)

| Evidence | File and symbols | What it supports |
|---|---|---|
| **[DOC]** | [`README.md`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/README.md) | Project identity and project claims about memory, skills, cron, subagents, terminal backends and desktop/mobile platforms. |
| **[DOC]** | [`LICENSE`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/LICENSE) | MIT grant and separate Google OAuth client restriction. |
| **[DOC]** | [`apps/docs/content/en/developer-guide/architecture.md`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/apps/docs/content/en/developer-guide/architecture.md) | Documented application organization, session store and tool backend map. |
| **[DOC]** | [`apps/docs/content/en/developer-guide/agent-loop.md`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/apps/docs/content/en/developer-guide/agent-loop.md) | Documented AIAgent loop, API modes, tool rounds, compression and fallback. |
| **[SC]** | [`run_agent.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/run_agent.py) `AIAgent`; [`agent/conversation_loop.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/conversation_loop.py) `run_conversation`, tool-round and retry composition | Agent facade and iterative turn orchestration. |
| **[SC]** | [`agent/iteration_budget.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/iteration_budget.py) `IterationBudget`, `allows_another_model_call`; [`agent/repetition_guard.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/repetition_guard.py) `is_runaway_repetition`, `RunawayStreamWatch` | Model-call budgeting and repeated-output protection. |
| **[SC]** | [`tools/registry.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/tools/registry.py) `register`, registry lookup; [`tools/mcp/manager.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/tools/mcp/manager.py) connection/discovery/registration | Tool registry and MCP lifecycle/registration structure. |
| **[SC]** | [`approval/tool_policy.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/approval/tool_policy.py) `evaluate_tool_policy`, `explain_tool_call`; [`approval/gate.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/approval/gate.py) `resolve_gateway_approval` | Allow/ask/deny policy and approval queue behavior. |
| **[SC]** | [`agent/memory_manager.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/memory_manager.py) `MemoryManager`; [`agent/memory_context.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/memory_context.py) `build_memory_context_block`, `StreamingContextScrubber`; [`agent/curator.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/curator.py) skill state transitions | Memory provider fanout, recalled-context fencing and skill lifecycle. |
| **[SC]** | [`agent/subagents/spawn.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/subagents/spawn.py) child construction; [`agent/subagents/config.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/subagents/config.py) concurrency/depth/timeout; [`agent/subagents/child_run.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/agent/subagents/child_run.py) lifecycle/heartbeat | Delegation, context separation, concurrency configuration and child liveness. |
| **[DOC]/[SC]** | [`apps/docs/content/en/developer-guide/cron-internals.md`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/apps/docs/content/en/developer-guide/cron-internals.md); [`cron/jobs.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/cron/jobs.py); [`cron/scheduler.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/cron/scheduler.py); [`cron/missed_runs.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/cron/missed_runs.py); [`cron/executions.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/cron/executions.py) | Schedule definitions, tick scheduler, catch-up and attempt ledger. |
| **[SC]** | [`terminal_backends/backends.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/terminal_backends/backends.py); [`terminal_backends/docker.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/terminal_backends/docker.py) | Backend routing and Docker restrictions/mount guards. |
| **[SC]** | [`persistence_assembly.py`](https://github.com/NousResearch/hermes-agent/blob/ed86c3782dc7314bff6f168a8dbe77511a1f68db/persistence_assembly.py) `Persistence`, store assembly | Profile-scoped lazy persistence and backend boundary. |

## OpenAI adjacent sources

- **[DOC]** [`openai/openai-agents-python` README at `85b6b38b8a535a5b4239bad428e851d3eff81279`](https://github.com/openai/openai-agents-python/blob/85b6b38b8a535a5b4239bad428e851d3eff81279/README.md): SDK description and official links to agent, sandbox, handoff, tool/MCP, guardrail, human-in-loop, session and tracing docs.
- **[DOC]** [`openai/codex` README at `e22a98b11ee838bdd41c04d6ac397336e9df9f69`](https://github.com/openai/codex/blob/e22a98b11ee838bdd41c04d6ac397336e9df9f69/README.md): local CLI, IDE, desktop entry point and Codex Web distinction.
- **[UNK]** Official GitHub organization repository search for [`openai` + `dots`](https://github.com/search?q=org%3Aopenai+dots&type=repositories) and [`openai` + `Dot agent`](https://github.com/search?q=org%3Aopenai+Dot+agent&type=repositories) returned no matching official repository in the inspected search. This is not proof that a product does not exist.
- Official documentation links cited from the SDK README: [Agents](https://openai.github.io/openai-agents-python/agents), [sandbox agents](https://openai.github.io/openai-agents-python/sandbox_agents), [handoffs](https://openai.github.io/openai-agents-python/handoffs/), [tools](https://openai.github.io/openai-agents-python/tools/), [guardrails](https://openai.github.io/openai-agents-python/guardrails/), [human in the loop](https://openai.github.io/openai-agents-python/human_in_the_loop/), [sessions](https://openai.github.io/openai-agents-python/sessions/) and [tracing](https://openai.github.io/openai-agents-python/tracing/).

## Anthropic adjacent sources

- **[DOC]** [`anthropics/claude-agent-sdk-python` README at `a1ee24436e8d3e16ef8ae070d48df18142621372`](https://github.com/anthropics/claude-agent-sdk-python/blob/a1ee24436e8d3e16ef8ae070d48df18142621372/README.md): SDK/CLI packaging, async `query()`, tool permission model, MCP, hooks and callback references.
- **[DOC]** [`anthropics/claude-code` README at `1f121d9cf2ba4c044b5376c8e062e8bc9fa6ac74`](https://github.com/anthropics/claude-code/blob/1f121d9cf2ba4c044b5376c8e062e8bc9fa6ac74/README.md): product identity as Claude Code and official docs links.
- **[UNK]** Official GitHub organization searches for [`anthropics` + `duet`](https://github.com/search?q=org%3Aanthropics+duet&type=repositories) and [`anthropics` + `Duet agent`](https://github.com/search?q=org%3Aanthropics+Duet+agent&type=repositories) returned no matching official repository in the inspected search. This is not proof that a product does not exist.
- First-party docs linked by those repositories: [Claude Agent SDK Python](https://platform.claude.com/docs/en/agent-sdk/python), [Claude Code overview](https://code.claude.com/docs/en/overview).

## Meta-adjacent sources

- **[DOC]** [`facebookresearch/MUSE` README at `3159355b93f5c3c4883808ba785ba9d18d7f5e81`](https://github.com/facebookresearch/MUSE/blob/3159355b93f5c3c4883808ba785ba9d18d7f5e81/README.md): multilingual word embeddings and bilingual dictionary project. Repository metadata showed archived.
- **[DOC]** [`facebookresearch/sgl-muse-mega` README at `e2ec30299d2cffd50263f8054378ac3059a8a721`](https://github.com/facebookresearch/sgl-muse-mega/blob/e2ec30299d2cffd50263f8054378ac3059a8a721/README.md): experimental SGLang model-serving optimization for Muse Spark Open. This is not teammate-agent evidence.

## GrokBot reference set

- **[S]** [`research/grokbot/SOURCES.md`](../grokbot/SOURCES.md) records the unofficial `kylin-feng/grokbot` README at commit `bc4d451b3ae542af104371bf4f92638c4c519511`, explicitly distinguishing clone claims from xAI claims.
- **[DOC]** It also records the official xAI Python SDK README at commit `884ba42c74408c37eddcc8092e0299dbd8dd38ac`. Those are public API facts only.
- **[UNK]** The xAI product page and docs host were blocked by the earlier enforced egress policy; no product UI or binary was obtained. See the GrokBot source register for the exact retrieval status.

## Retrieval and attribution rules

1. A repo search result is evidence only that the inspected search returned those repositories at that time; it is not an exhaustive proof of nonexistence.
2. SDK and API capabilities are attributed to the SDK/API, not to a similarly named product.
3. A README feature claim is labeled **[DOC]**; implementation behavior is labeled **[SC]** only after the cited source is inspected.
4. A public source tree does not reveal private services, production configuration or every runtime deployment detail.
5. No copyrighted code, artwork, credentials or proprietary service behavior is copied into TasselBot.

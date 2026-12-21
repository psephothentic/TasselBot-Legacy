# OpenAI Dots: identity check and adjacent evidence

## Identity and evidence boundary

**[UNK]** In the official OpenAI GitHub organization search conducted on 2026-12-21, queries for `dots` and `Dot agent` returned no repository. No first-party technical document identifying a product called “OpenAI Dots” was available in this research source set. This bounded search does not prove that no product, private preview or differently named feature exists.

**[DOC]** Two adjacent OpenAI systems have relevant public technical evidence: the OpenAI Agents SDK and Codex. They are documented below as engineering references only. Neither is relabeled as Dots, and neither establishes Dots’ product workflows or architecture.

## Adjacent system: OpenAI Agents SDK

**[DOC]** The official [`openai/openai-agents-python` README](https://github.com/openai/openai-agents-python/blob/85b6b38b8a535a5b4239bad428e851d3eff81279/README.md) describes a provider-agnostic framework for multi-agent workflows, with agents configured by instructions, tools, guardrails and handoffs. It also documents sandbox agents for long-horizon work, function/MCP/hosted tools, guardrails, human-in-the-loop controls, sessions and tracing. These statements describe the SDK’s supported concepts, not any Dots product.

**[DOC]** The README links first-party documentation for [agents](https://openai.github.io/openai-agents-python/agents), [sandbox agents](https://openai.github.io/openai-agents-python/sandbox_agents), [handoffs](https://openai.github.io/openai-agents-python/handoffs/), [tools](https://openai.github.io/openai-agents-python/tools/), [guardrails](https://openai.github.io/openai-agents-python/guardrails/), [human-in-the-loop](https://openai.github.io/openai-agents-python/human_in_the_loop/), [sessions](https://openai.github.io/openai-agents-python/sessions/) and [tracing](https://openai.github.io/openai-agents-python/tracing/).

**[INF]** Useful TasselBot patterns include treating handoffs, guardrails, session state and tracing as explicit concepts rather than hidden prompt conventions. **[UNK]** SDK feature availability does not show how a Dots-branded application would choose models, persist long-running objectives, sync user state, schedule work or grant computer permissions.

## Adjacent system: Codex

**[DOC]** The official [`openai/codex` README](https://github.com/openai/codex/blob/e22a98b11ee838bdd41c04d6ac397336e9df9f69/README.md) identifies Codex CLI as a coding agent that runs locally, points to IDE integration and a desktop app entry point, and distinguishes Codex Web as a cloud-based agent. The same README lists macOS and Linux CLI release artifacts and Windows installation instructions.

**[INF]** Codex provides a useful product/compute distinction: a local client, IDE surface and cloud agent can be separate access paths. **[UNK]** The README does not establish a shared runtime implementation or provide evidence about Dots.

## What cannot be concluded

- **[UNK]** Whether “Dots” is an official OpenAI product name, internal codename, user-defined label or a mistaken reference.
- **[UNK]** Dots-specific agent creation, memory, routines, computer environment, collaboration, approvals, sync, privacy, desktop integration or provider routing.
- **[UNK]** Any Dots server-side architecture or implementation relationship to the Agents SDK or Codex.

## TasselBot relevance

Use the SDK’s publicly documented orchestration vocabulary as a pattern source, not as proof of a product design. Preserve GrokBot as the primary reference for TasselBot’s teammate organization and work flows. See [CAPABILITY_MATRIX.md](CAPABILITY_MATRIX.md) and [SOURCES.md](SOURCES.md) for evidence mapping.

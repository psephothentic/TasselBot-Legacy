# Anthropic Claude Duet: identity check and adjacent evidence

## Identity and evidence boundary

**[UNK]** In the official Anthropic GitHub organization search conducted on 2026-12-21, queries for `duet` and `Duet agent` returned no repository. No first-party technical document identifying an autonomous teammate product called “Claude Duet” was available in this research source set. This search does not prove that no product, preview or differently named feature exists.

**[DOC]** Relevant public engineering evidence exists for Anthropic’s Claude Agent SDK and Claude Code. These are adjacent systems, not substitutes for “Claude Duet.”

## Adjacent system: Claude Agent SDK

**[DOC]** The official [`anthropics/claude-agent-sdk-python` README](https://github.com/anthropics/claude-agent-sdk-python/blob/a1ee24436e8d3e16ef8ae070d48df18142621372/README.md) describes a Python SDK that bundles Claude Code CLI, provides an asynchronous `query()` interface and references `ClaudeSDKClient` for longer-lived client sessions. It documents custom in-process MCP tools, hooks, a permission mode and `can_use_tool` callbacks.

**[DOC]** The README explains an important permissions distinction: `allowed_tools` is an auto-approval allowlist; unlisted tools still fall through to `permission_mode` and `can_use_tool`, and `allowed_tools` does not remove tools from the model’s toolset. Blocking is handled through `disallowed_tools`. The first-party [Agent SDK documentation](https://platform.claude.com/docs/en/agent-sdk/python) is linked from the repository.

**[INF]** TasselBot should make capability availability, policy approval and execution authority separate fields. A tool being visible to the model must not itself imply authorization to run it.

## Adjacent system: Claude Code

**[DOC]** The official [`anthropics/claude-code` README](https://github.com/anthropics/claude-code/blob/1f121d9cf2ba4c044b5376c8e062e8bc9fa6ac74/README.md) describes Claude Code as an agentic coding tool for terminal, IDE and GitHub workflows and links to the [official overview](https://code.claude.com/docs/en/overview), setup and data-usage documentation. It lists macOS, Linux and Windows installation paths.

**[UNK]** A public client repository and documentation do not expose all server-side runtime behavior or establish any relationship to “Claude Duet.”

## What cannot be concluded

- **[UNK]** Whether “Claude Duet” is an official product name, an internal codename, a preview or a mistaken reference.
- **[UNK]** Any Duet-specific agent collaboration, memory, background work, routine, computer, storage, privacy or interface behavior.
- **[UNK]** That Claude Code or Claude Agent SDK implements any Duet service.

## TasselBot relevance

Borrow the explicit distinction between tools being available, automatically allowed and denied, while building TasselBot’s own policy model. Keep GrokBot as the product workflow reference. See [TOOL_EXECUTION.md](TOOL_EXECUTION.md) and [SOURCES.md](SOURCES.md).

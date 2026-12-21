# Sources and evidence register

**Retrieved:** 2026-12-21 UTC. Repository content was obtained through the public GitHub connector. xAI-hosted pages were not retrieved because the selected environment's enforced egress policy excludes those hosts.

## S1 — Unofficial GrokBot clone README

[kylin-feng/grokbot — README.md at `bc4d451b3ae542af104371bf4f92638c4c519511`](https://github.com/kylin-feng/grokbot/blob/bc4d451b3ae542af104371bf4f92638c4c519511/README.md)

- **Source type:** third-party project description; explicitly says it is an unofficial fan project with no xAI affiliation.
- **Snapshot:** main branch commit `bc4d451b3ae542af104371bf4f92638c4c519511` (2026-10-29).
- **Useful sections:** “What it does,” “How it works,” and “Not included.”
- **Claims used:** author-reported Bot roles/threads, creation, routines, check-ins and collaboration; their clone's web UI and local-storage design; their statement that the clone's computer is simulated; their unverified statement that the reference has a persistent cloud computer.
- **Evidence class:** **[S]** for any claim about xAI Grok Bot. Directly fetched README text is **[O]** only as evidence of what this third-party source says.
- **Limits:** source author does not document xAI's implementation or prove feature parity. Clone details are not attributed to the reference.

## S2 — Official xAI Python SDK README

[xai-org/xai-sdk-python — README.md at `884ba42c74408c37eddcc8092e0299dbd8dd38ac`](https://github.com/xai-org/xai-sdk-python/blob/884ba42c74408c37eddcc8092e0299dbd8dd38ac/README.md)

- **Source type:** first-party public technical repository; README calls this the official Python SDK for xAI APIs.
- **Snapshot:** main branch commit `884ba42c74408c37eddcc8092e0299dbd8dd38ac` (2026-10-30).
- **Useful sections:** client instantiation, multi-turn chat, streaming, advanced features, timeout/retry and telemetry.
- **Claims used:** gRPC-based sync/async clients; stateless API with SDK-managed message history helper; streaming; function calling; model retrieval; structured output; reasoning; deferred chat; optional telemetry and retry behavior.
- **Evidence class:** **[P]** for the SDK/API only.
- **Limits:** no evidence in this README connects Grok Bot's product implementation to this SDK or proves that the end-user product exposes these API capabilities.

## S3 — Official Grok Bot landing page reference

[x.ai/bot](https://x.ai/bot)

- **Source type:** intended first-party product page.
- **Retrieval status:** the URL was referenced by S1. A request from this task environment failed at the outbound tunnel; the current status reports restricted egress and the host is not allowed.
- **Evidence class:** **[U]** for page contents. The URL's existence/content was not independently confirmed in this research pass.
- **Use:** listed as the next source to inspect, not cited as evidence for product features.

## S4 — xAI developer documentation host

[docs.x.ai](https://docs.x.ai)

- **Source type:** documentation host linked by S2.
- **Retrieval status:** a request to `https://docs.x.ai/docs/overview` failed at the environment outbound tunnel.
- **Evidence class:** **[U]** for product-specific documentation. S2's repository README remains the only first-party technical source retrieved.
- **Use:** no claim about Grok Bot was based on unread documentation.

## S5 — TasselBot repository research setup

- [Repository README](../../README.md)
- [Pinned reverse-engineering toolchain notes](../../infrastructure/reverse-engineering/README.md)
- **Source type:** local repository content.
- **Claims used:** repo scope and pinned REA/Ghidra setup. The active provider doctor reported Ghidra 12.2 available and scoped Codex registration valid; it also reported the REA skill copy missing in broader environment health.
- **Evidence class:** **[O]** for inspected local files and tool output.
- **Limits:** this verifies the analysis toolchain, not the presence or architecture of a Grok Bot binary.

## Retrieval and attribution rules

1. A capability in a third-party clone is attributed to that clone unless separately corroborated.
2. A public xAI API capability is not attributed to Grok Bot without an explicit product source.
3. No product implementation detail is inferred from UI metaphors such as “cloud computer,” “memory” or “always on.”
4. No static-analysis evidence is claimed because no authorized target binary was supplied or found.

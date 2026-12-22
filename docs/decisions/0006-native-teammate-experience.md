# Native teammate experience

## Product and implementation references

Grok Bot's public product page describes teammates, direct conversations, and work that can continue between interactions. TasselBot applies the teammate-first navigation and gives ongoing work a separate Activity view. [Grok Bot](https://grok.com/product/bot)

Rakazo documents distinct provider connections, a per-bot model selector, and usage attributed to the selected connection. Hermes publishes the composition of its conversation loop and context preparation. TasselBot applies these patterns through its existing Rust routing and typed model request interfaces. [Rakazo model settings](https://github.com/elie222/rakazo/blob/main/docs/models.md) · [Hermes agent loop](https://github.com/NousResearch/hermes-agent/blob/main/apps/docs/content/en/developer-guide/agent-loop.md)

OpenAI documents separate chat, tasks and Activity for Dots. Meta documents checks that operate independently from its model. TasselBot uses an explicit objective action and retains the deterministic approval broker. Anthropic describes Duet surfacing follow-ups and asking before important actions. TasselBot keeps visible review and explicit action controls in Activity. Old Tassel source was unavailable in the local Development directory, so this design relies on TasselBot's own existing runtime contracts for context assembly and lifecycle. [Getting started with your dot](https://help.openai.com/en/articles/20001530-getting-started-with-your-dot) · [Muse security](https://www.meta.com/help/superintelligence/1047255454427887/) · [Claude Duet](https://claude.com/product/claude-duet)

## Ownership and navigation

The SwiftUI sidebar offers teammates, their conversations, Activity and application settings. Teammate settings edit identity, role, instructions, system-symbol avatar, model override and marker eligibility. SwiftUI retains navigation and unsent drafts in memory. Authenticated Rust IPC owns all saved data, model calls, and objective and authorization decisions.

An archived teammate or conversation remains readable. Archival is rejected while its chat is generating. An explicit linked objective requires a matching active conversation and teammate with marker eligibility. Eligibility permits creating the objective, whose marker action still passes through the existing per-run approval broker. No chat request receives tool definitions.

## Durable state and message lifecycle

Schema 3 adds teammates, conversations, ordered messages and objective links. Apply each missing migration in the existing transactional upgrade, preserve prior objectives, and reject unsupported future schemas. Foreign keys preserve associations. The transcript stores versioned structured text parts per message. User and assistant placeholder insertion share one transaction. An assistant attempt links to its input and, for retry or regeneration, the attempt it replaces. Retry targets the latest unsuccessful attempt, and regeneration targets the latest completed attempt. Provider context uses one completed reply per prior turn and excludes failed or cancelled partials. Recent messages are selected within a bounded context budget.

A conversation has at most one active generation. Distinct conversations can generate concurrently within a global limit. Replies progress from streaming to complete, failed, cancelled or interrupted. Runtime replacement marks interrupted rows without replaying paid or partial work. Persist each bounded batch before waking subscribers. Stop durably changes state before signalling transport cancellation. Terminal writes only update a still-streaming row. Save actual connection, model, finish and usage values when returned. A turn snapshots the route and instructions at start. Disconnection invalidates active chat transports using the disconnected connection.

## IPC and recovery

Add typed teammate, conversation, message, and linked-objective operations to authenticated protocol version 1. List operations are bounded. Transcript pagination uses a position cursor. A bounded long poll waits on a per-runtime change notification using a per-message revision and then rereads SQLite. A reconnect retrieves the current snapshot even when notifications were lost. Pending and archived status derives from Rust state. Operation failures retain the last successfully loaded views and show errors alongside recovery controls.

Use the existing provider inventory and secure credential store. Discovery validates catalog metadata before an explicit model is selected. Main and approval routes have ordered fallback lists. An explicit teammate override selects that route. Preserve fresh free-price validation and the existing request and endpoint limits. Approval routing supplies advice only. Image and video routes can be saved and have no conversation execution control. The settings UI exposes this scope.

Provider mutations need a durable pending operation across the registry file and credentials, with the prior credential backed up in the credential store. Startup reconciles unfinished changes before routes are available. Live failures must report recovery status and prevent new routed work until consistency is established. Ordered writes and a durable phase record let recovery restore prior settings or keep a committed update across the two storage systems.

## Verification

Test migration from schema 2 and upgrade rollback. Exercise authenticated process IPC using controlled provider streams, including visible partial text, cancellation, failed and restarted streams, concurrent conversations, lineage, route changes and credential failures. Verify the packaged SwiftUI application with an isolated runtime and gather timings, memory and accessibility evidence. Use the existing free-only OpenRouter authorization only where the selected target can pass live zero-price verification.

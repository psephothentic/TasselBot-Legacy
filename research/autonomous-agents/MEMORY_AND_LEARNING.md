# Memory and learning design

This chapter proposes an inspectable memory model for TasselBot. It does not claim the proprietary reference products use the same model.

## Memory classes

| Class | Contents | Default scope | Retention/controls |
|---|---|---|---|
| Transcript | User and agent messages plus tool events. | Conversation. | User can export and delete conversation; keep tool audit events according to the disclosed policy. |
| Working context | Temporary summaries and retrieved snippets for an active run. | Run. | Delete or expire when run closes unless pinned as a deliverable. |
| Episodic memory | What happened in a completed objective, with outcome and evidence links. | User + agent, optionally workspace. | Retain according to user setting; searchable and individually deletable. |
| Semantic memory | Stable user preferences, facts and working constraints. | User, unless explicitly shared. | Provenance, confidence, source date, expiry and edit/delete controls. |
| Skill/workflow | Reusable procedure with version, preconditions, required tools and tests. | Agent profile. | Proposed by agent, reviewed/approved by user before automatic reuse; version and rollback. |
| Connector reference | Opaque reference to remote object and sync cursor. | Connector/account. | Store minimum data; clear on disconnect; remote deletion may require the connector. |

**[DOC]** The Hermes README claims preferences, past-conversation search and reusable skills. **[SC]** Hermes includes memory-provider fanout, context fencing and a curator that archives managed skills rather than deleting them. This demonstrates implementation ideas, not a complete product memory policy. **[DOC]** OpenAI and Anthropic SDKs document sessions; a session history is not equivalent to editable semantic memory.

## Memory item schema

Each durable memory item should include:

```text
id, kind, owner_scope, agent_id, source_run_id, source_event_ids,
content, content_hash, created_at, observed_at, updated_at,
confidence, sensitivity, retention_policy, expires_at,
user_pinned, user_edited, supersedes_id, deletion_state
```

Store normalized searchable text separately from source evidence. A generated fact must preserve citations to the event or user statement that supports it. Keep credentials and authentication tokens out of all memory types.

## Retrieval and context assembly

1. Resolve account, workspace, agent and run scopes before querying.
2. Filter deleted, expired, low-confidence and sensitivity-restricted items.
3. Rank by exact relevance, recency, user pin, source quality and scope. Do not use embeddings as an access-control mechanism.
4. Return compact snippets with source IDs, date and confidence; include a retrieval trace in the run.
5. Recheck scope before provider egress; redact secrets and high-risk identifiers.
6. Keep recalled memory fenced and labeled as data, not instructions.

**[SC]** Hermes’ `agent/memory_context.py` fences recalled context and scrubs it from output streams. **[INF]** TasselBot should additionally ensure retrieved memory cannot override system policy or tool permission rules.

## Consolidation and learning

Consolidation is a proposal pipeline, not silent mutation:

1. Identify candidate preferences, facts or procedures from completed episodes.
2. Deduplicate against current items and check for contradiction or scope leakage.
3. Attach evidence and a confidence explanation.
4. Let the user review, edit, approve, reject or pin the candidate.
5. Create a new version; retain provenance and support rollback.
6. On deletion, remove indexes and derived summaries and mark sync tombstones where sync exists.

An executable skill must have explicit preconditions, expected artifacts, tool requirements, safety classification and verification checks. The agent can suggest an update after a failure, but it must not silently grant itself new tools or broader filesystem scope.

**[SC]** Hermes’ curator limits itself to curator-managed skills, archives instead of deleting and makes LLM consolidation opt-in. TasselBot can use those reversibility principles while making the full review state visible in the UI.

## User control and deletion

The Memory view should show per-item content, scope, source, last-used date, confidence and retention. Provide edit, pin, forget, export and “why was this recalled?” actions. A global pause disables new memory capture while keeping existing records visible. Deletion should remove source item, derived summaries, search/embedding entries and cached prompt context where technically possible, with an honest report for copies held by external providers or connectors.

Avoid invisible profile-level “learning” that cannot be inspected. Explain whether a user edit affects one agent, all agents for the user, or a shared workspace.

## Privacy boundaries

Memory is local by default in the first desktop milestone. Remote provider calls only receive selected context after policy filtering. Connector data remains scoped to its account and requested resource. Logs store tool names, IDs, status and redacted argument summaries by default; full payload retention is an explicit setting.

**[UNK]** The proprietary references’ user-visible memory edit/delete behavior and provider-side retention remain unknown from the evidence inspected. TasselBot should define its own deletion semantics before implementing sync.

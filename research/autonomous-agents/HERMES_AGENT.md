# Hermes Agent: source-backed architecture investigation

## Repository, identity and license

**[DOC]** The official [`NousResearch/hermes-agent`](https://github.com/NousResearch/hermes-agent) README identifies Hermes Agent as Nous Research’s self-improving AI agent. At the pinned snapshot used here, `ed86c3782dc7314bff6f168a8dbe77511a1f68db`, the README advertises preferences and conversation search, reusable skills, scheduled jobs, isolated subagents, and multiple terminal backends. Those are project claims; code-level evidence below is cited separately.

**[SC]** The root `LICENSE` at that commit is MIT. The same file says forks/redistributions must use their own Google Cloud OAuth client and must not reuse Nous Research’s Google client ID; the MIT grant does not grant that credential. TasselBot should not copy Hermes code or credentials as part of this research.

## Agent loop and model orchestration

- **[DOC]** `apps/docs/content/en/developer-guide/agent-loop.md` describes `AIAgent` as the core orchestration engine, with `run_agent.py` as a facade and `agent/conversation_loop.py` as the loop. It documents prompt and tool-schema assembly, API-mode selection, model calls, tool execution, compression, retries/fallback, and persistent memory flush before context loss.
- **[SC]** `agent/conversation_loop.py` implements the user-turn orchestration and composes `turn_*` helpers. The source imports `allows_another_model_call`, the repetition detector, API interrupt handling and tool-round logic. The documented loop is iterative: an assistant tool call is executed, tool output is appended, and another model call can follow.
- **[DOC]** The agent-loop document describes provider-specific API modes, including OpenAI-compatible chat completions, Codex Responses and Anthropic Messages. It says modes converge on an internal message form while provider-specific serialization and response parsing remain separate.
- **[INF]** This is a model-directed tool loop, not proof of a general-purpose durable planning DAG. **[UNK]** The inspected sources do not establish a universal acceptance-criteria engine, task dependency planner or automatic repair planner for every user request.
- **[SC]** `agent/iteration_budget.py` implements a thread-safe per-agent model-call counter with consume/refund operations. Its docstring states the top-level and subagent caps are unlimited by default; `allows_another_model_call` also accounts for the configured call cap. **[INF]** TasselBot should choose finite defaults and expose its budget in the run record rather than inherit an unlimited default.
- **[SC]** `agent/repetition_guard.py` detects repeated output and exposes a streaming runaway-repetition watch. The source’s conservative thresholds aim to catch degenerate repeated output without stopping legitimate repeated rows.

## Tool registry and computer environments

- **[SC]** `tools/registry.py` is the central registry. Tool modules register schemas, handlers, toolset membership and availability checks; schema and call paths query the registry.
- **[SC]** `tools/mcp/manager.py` owns MCP connection/discovery and registration through separate connection, lifecycle, registration, schema and policy modules. It includes a capped exponential reconnect cooldown after connection failures.
- **[DOC]** The architecture guide lists tool backends and describes SQLite + FTS5 session storage. Its backend inventory is a project architecture document, not independent evidence about user-facing product behavior.
- **[DOC]** The Hermes README lists local, Docker, SSH, Modal, Daytona and Vercel Sandbox terminal environments. **[SC]** `terminal_backends/backends.py` routes backend configuration to implementations; `terminal_backends/docker.py` documents and configures Docker hardening such as dropped capabilities, no-new-privileges, process/resource limits and guarded bind mounts.
- **[INF]** The multiple backend pattern is useful for TasselBot, but each backend needs a capability contract and must report its actual isolation. A local process, remote VM and browser session must not all be labeled “sandboxed” without evidence.

## Approval and execution policy

- **[SC]** `approval/tool_policy.py` evaluates tool rules with `allow`, `ask` and `deny`; the strictest matching rule wins. Approval is bound to a canonical invocation digest. If policy configuration cannot be read or parsed, the policy path blocks rather than silently allowing.
- **[SC]** `approval/gate.py` owns approval queues and session approval state. The source includes gateway approval resolution and explicit human-wait behavior. `agent/subagents/config.py` treats dangerous-command child approval separately; it denies dangerous child commands by default unless an opt-in is set.
- **[INF]** TasselBot should separate the model-visible tool set from the user-authorized tool set and evaluate final arguments immediately before dispatch. The user should see the target and effect in an approval preview.

## Persistent objectives and scheduled work

- **[DOC]** `apps/docs/content/en/developer-guide/cron-internals.md` documents a model-facing `cronjob_manage` tool with create/list/update/pause/resume/run/remove actions and a scheduler tick, usually every 60 seconds.
- **[SC]** `cron/jobs.py` stores job definitions under the profile’s Hermes home in `cron/jobs.json` and uses cross-process and in-process locking. `cron/scheduler.py` documents a 60-second gateway tick and an interprocess file lock to prevent overlapping scheduler ticks.
- **[SC]** `cron/missed_runs.py` gives each job an explicit catch-up rule: a catch-up can collapse missed recurring slots into one run, or skip them. **[SC]** `cron/executions.py` records attempts in a SQLite ledger with terminal states such as `completed`, `failed`, `unknown`, `cancelled` and `missed`. Its module documentation states the ledger is an audit record, not a retry queue; an interrupted attempt becomes unknown only after the owner is proven gone, and terminal states are immutable.
- **[INF]** This split between schedule definition, occurrence policy and execution ledger is a strong TasselBot pattern. It should not be interpreted as exactly-once external effects: an external send can remain ambiguous after process failure.
- **[UNK]** The inspected sources do not establish always-on execution while the host is powered off or asleep. The README’s laptop/server language is not a cross-device continuity guarantee.

## Memory and learning

- **[DOC]** The README claims preference memory, past-conversation search and reusable skills. **[SC]** `agent/memory_manager.py` fans memory hooks out to providers and limits external providers; its code bounds prefetch and shutdown waits and limits admission when provider calls remain stuck.
- **[SC]** `agent/memory_context.py` fences recalled memory inside a tagged context block and has a streaming scrubber to keep the fenced span from leaking into user-visible model output.
- **[SC]** `agent/curator.py` manages skill lifecycle state. Its module contract says only curator-managed skills are touched, skills are archived rather than deleted, pinned skills bypass automatic transitions, and LLM consolidation is opt-in. State is persisted with an atomic JSON write.
- **[INF]** These mechanisms are useful examples of provider isolation, bounded waits and reversible skill lifecycle. They do not establish a user-facing editor or complete deletion semantics for every memory source.
- **[UNK]** The inspected evidence does not fully establish how users edit, export or delete every memory type, how embedding/index rebuilds work, or whether provider-retained context can be deleted.

## Multi-agent collaboration

- **[SC]** `agent/subagents/spawn.py` creates child `AIAgent` instances with fresh conversation context, a task-specific identifier, a reduced tool set and a focused goal/context message. Its module documentation says the parent receives the delegation call and summary, not the child’s intermediate reasoning. The module supports individual and parallel batch delegation.
- **[SC]** `agent/subagents/config.py` sets a default maximum concurrent-child limit of 10 and flat nesting depth by default; deeper nesting is configurable. Child timeout is optional/no default in the inspected code. Dangerous commands are denied for children unless separately enabled.
- **[SC]** `agent/subagents/child_run.py` records child identity, status and heartbeat information. The source defines different stale thresholds for idle and in-tool progress so a long-running legitimate tool is not treated like a silent idle child.
- **[INF]** TasselBot should keep delegation lineage and result summaries, but tighten the contract: each child gets a bounded context and capability list, a required output schema and a finite deadline/budget. The parent must verify child output before merging it into a deliverable.

## Storage and application surfaces

- **[DOC]** The architecture guide describes a session store using SQLite + FTS5 and multiple frontends. **[SC]** `persistence_assembly.py` centralizes backend assembly and profile-scoped handles; it says only the assembly module names a backend package and read-only access does not create, migrate or repair storage.
- **[DOC]** The README advertises CLI, gateway, desktop and mobile surfaces. It identifies Hermes Desktop as macOS/Windows/Linux and Hermes Mobile as iPhone/Android. These are project-supported platform claims, not direct observations in this research.
- **[UNK]** This public source review does not establish the complete service topology, account sync protocol, encryption-at-rest details, production retention or tenant separation. Do not infer cloud internals from the available client and repository code.

## Engineering takeaways

1. **[INF]** Separate the model loop, tool registry, policy gate, environment backend, memory service, scheduler and persistence boundary.
2. **[INF]** Set finite call, wall-time, tool-call, concurrency and spend budgets at the parent and child levels.
3. **[INF]** Log dispatch intent and outcome separately; preserve `unknown` when a side effect may have happened but cannot be proved.
4. **[INF]** Make context and capability narrowing visible in delegation records.
5. **[INF]** Keep source-derived patterns and product claims separate: Hermes source is evidence about Hermes code, not about GrokBot, Dots, Duet or Meta Muse.

See [SOURCES.md](SOURCES.md) for commit-pinned links, [AUTONOMOUS_RUNTIME.md](AUTONOMOUS_RUNTIME.md) for the TasselBot runtime proposal and [RELIABILITY_AND_RECOVERY.md](RELIABILITY_AND_RECOVERY.md) for recovery semantics.

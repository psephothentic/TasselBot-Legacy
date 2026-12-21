# Durable agent decisions

The runtime supervises up to eight active agent runs. The default model is a deterministic fixture. It exercises the provider contract and real marker writes without external inference. Existing manual runs keep their original lifecycle.

## Try a controlled objective

Use the new runtime and CLI binaries with the same private data and socket paths. Create a fresh run, then substitute its returned run ID.

```sh
tasselbotctl create "Write two ordered markers" --success "marker:first" --success "marker:second"
tasselbotctl start RUN_ID
tasselbotctl grant-demo RUN_ID
tasselbotctl agent RUN_ID
tasselbotctl events RUN_ID
tasselbotctl run RUN_ID
```

Omit the grant to exercise exact approvals. Inspect the preview and approval ID in the activity events. Use `tasselbotctl approve APPROVAL_ID --allow` or `--deny`. The agent command acknowledges enrollment immediately. Poll events for progress. A completed run emits a summary and dispatch references.

## Responsibilities

- `runtime/agent.rs` interprets validated decisions, checks dependencies, assigns call IDs, supervises model and tool work, and rechecks evidence. Each required condition is an exact `marker:<text>` predicate. Other predicates are rejected. A direct action skips planning. Ordered plans require predecessor edges. Independent plans can choose among ready steps. Each plan must cover every criterion once in topological order.
- `runtime/agent/context.rs` places trusted system and agent guidance first. The user turn carries objective text, predicates, plan, remaining budgets, permitted tool shape and a compact evidence ledger. Prior assistant selections and tool observations follow as data. Only normalized fields and validated hashes cross from tool results. The conservative UTF-8 byte estimate reserves output space and drops oldest turn pairs first. If essential context and the latest pair cannot fit, work blocks.
- `runtime/agent/scripted.rs` chooses direct execution for one marker, independent execution for “independent markers” and ordered execution otherwise. This is a test grammar. Free-form prose has no independent deterministic verifier. The authenticated user's marker predicates define the executable scope.
- `model_provider.rs` defines capabilities, messages, purposes, structured tools, finish reasons, usage and errors. Inject an adapter with `Runtime::with_model` before serving. Implement `complete` or additionally override `invoke` for cancellation and bounded streaming. Honor the deadline and cancellation receiver, and release work when the future drops. Return the request ID, declared provider/model IDs and a completed JSON decision matching the phase schema. Only final validated decisions can act. Text deltas, raw responses, private reasoning and provider diagnostics stay out of agent records. Summarization and memory consolidation remain distinct purposes. Completion summaries are derived locally.
- `store/agent.rs` uses the existing SQLite connection. Schema 2 adds one progress row per enrolled run. Agent updates check the worker and fence and commit alongside events. The existing dispatch, approval and result tables retain execution evidence.

## Boundaries and recovery

Authenticated `enable_agent` accepts a started run and optional `limits`. Defaults are 24 model calls, eight tools, two retries, two replans, 300000 ms elapsed, 16384 context tokens and 128000 reported tokens. The absolute deadline includes approval waits and pauses. Missing usage stays unreported. Retries consume the same run budgets.

A model selects a ready criterion and matching marker text. The runtime commits the pending call, then uses the existing policy broker, run-scoped grant or exact approval, signed permit and fenced dispatch. Manual completion and manual marker writes are disabled for enrolled runs. An interruption before a model decision commits may require another budgeted invocation. A committed pending tool selection retains its call ID. Restart follows existing pause/background policy and reconciles interrupted dispatches before continuation. Unknown effects block further tool selection.

Completion requires a positive model assessment, fresh artifact reconciliation against every required canonical digest and the store's unresolved-effect check. A missing marker can trigger bounded replanning. Uncertain integrity blocks the run. The agent completion record and terminal run transition share a transaction.

Run `cargo test --workspace` for model fixtures, real artifacts, IPC, process restart and migration coverage.

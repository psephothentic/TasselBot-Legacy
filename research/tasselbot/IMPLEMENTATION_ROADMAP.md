# TasselBot implementation roadmap

This is a proposed order of work. It does not authorize or describe application implementation in this research task.

## Milestone 0 — Architecture and platform spike

**Goal:** retire the hybrid architecture’s highest risks before building the task engine.

- Package a signed SwiftUI shell and Rust helper that exchange a versioned local IPC request/event.
- Verify Keychain read/write/revoke from the service identity.
- Verify runtime restart and LaunchAgent opt-in behavior.
- Create a local SQLite database, interrupt a transaction, and recover without losing a committed event.
- Document macOS permission prompts and local workspace isolation limits.

**Exit:** signed dev build starts/stops the helper, preserves an event after restart, and proves that UI exit does not terminate an explicitly active worker. If this fails, revisit the language/service split before proceeding.

## Milestone 1 — Durable, verifiable single-agent vertical slice

**Goal:** prove the core teammate contract end to end with one agent and a low-risk local task.

- Create/edit one agent profile with a constrained model policy.
- Turn a conversation request into a durable objective with success conditions.
- Propose and validate a small plan.
- Run one scoped file read/write or isolated command through the policy broker.
- Display activity and a file diff/artifact.
- Verify a deterministic success condition.
- Crash and relaunch between action intent and completion; recover to confirmed, not-started or unknown without duplicate effect.
- Pause, cancel and resume work from checkpoints.

**Exit:** all AC-01 through AC-06 pass for the limited local environment; no external communication, browser login or schedule is included. This is the recommended first development milestone because it validates the architecture’s durability and authority boundaries before adding breadth.

## Milestone 2 — Permission and provider hardening

Add explicit allow/ask/deny policy UI, exact-action approval, route pins and fallback disclosure. Add budget visualization, typed errors, provider timeout/retry, redaction and cancellation tests. Add the second provider only after the adapter contract is stable.

## Milestone 3 — Memory, artifact review and polished teammate UX

Add the memory inventory/edit/delete/export flows, context provenance and reviewed skill proposals. Complete original visual identity and accessibility flows for creation, work, approvals, settings, recovery and activity.

## Milestone 4 — Routines and proactive execution

Add timezone-aware routine definitions, occurrence ledger, catch-up policy, notifications and pause controls. Exercise sleep/restart and ambiguous external-effect recovery before any routine can perform external writes.

## Milestone 5 — Browser and connectors

Add an isolated browser adapter and a small connector set. Validate OAuth token scopes/revocation, per-tool policy, untrusted tool output, account switching and disconnect behavior. Add user takeover and approval previews.

## Milestone 6 — Delegation and collaboration

Add specialist profiles, child-run contracts, context/capability narrowing, concurrency limits, conflict handling and parent verification. Enable only bounded flat delegation first; consider nested delegation after recovery and budget tests pass.

## Milestone 7 — Platform and sync decision

Decide whether to add remote workers, encrypted sync, Windows/Linux clients or mobile. Base this on demonstrated user need, threat model, data retention commitments, service operations and support model. Do not let a future sync requirement silently change local permission semantics.

## Cross-milestone gates

- No capability ships without a policy entry, owner, audit event and recovery behavior.
- No background task ships without an occurrence/run record and cancellation semantics.
- No “done” status ships without acceptance evidence.
- No memory learning ships without source provenance and user controls.
- No environment is described as isolated beyond what its adapter can establish.
- No new connector ships without token minimization, revocation and data-egress disclosure.

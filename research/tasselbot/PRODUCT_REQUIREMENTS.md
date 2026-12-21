# TasselBot product requirements

**Status:** research specification; not implementation.
**Product direction:** GrokBot remains the primary reference for product organization and teammate workflows. TasselBot uses an original identity, interaction language and visual design.

## Product goal

Build a desktop AI teammate that helps a user define work, delegates and executes bounded tasks, shows what it is doing, asks at meaningful permission boundaries, verifies outcomes, and recovers transparently from interruption. The user should be able to manage several role-based agents without losing track of who owns each objective or what authority an agent has.

The product should feel like a clear workbench with a helpful teammate, not a chat transcript wrapped around invisible automation. Conversation is a natural entry point, while objectives, actions, artifacts, approvals, schedules and memory remain durable and inspectable.

## Evidence boundary

- **[DOC]** The GrokBot research directory remains the primary product-reference source, with a substantial limitation: no authorized GrokBot UI was directly observed and server architecture remains unknown.
- **[S]** Prior research found an unofficial clone describing agents, chats, computer activity, routines and handoffs. Those reports are workflow leads only.
- **[SC]/[DOC]** Hermes and adjacent SDKs inform engineering patterns such as scoped delegation, approvals, memory, state and tracing. They do not set TasselBot’s visual or product direction.
- **[INF]** Requirements below are independent TasselBot requirements based on the user’s requested product direction and evidence-supported engineering practices.

## Product principles

1. **Teammates have identity and scope.** Each agent has a role, settings, memory scope and enabled capabilities.
2. **Work is durable.** A task exists beyond its latest chat message and has a status, plan, activity record and deliverables.
3. **Authority is clear.** Users can tell what each agent can read, change, send or schedule.
4. **Progress is factual.** Show observed steps and evidence, not model-invented percentages.
5. **Memory is user-controlled.** The user can inspect, edit, pause, export and delete it.
6. **Original design.** Use new names, artwork, layout decisions, typography and interaction details. Do not reproduce proprietary assets or screens.
7. **Recovery is part of the product.** Resume, retry, cancellation and unknown external outcomes are visible states.

## Core information architecture

| Area | Purpose | Key objects |
|---|---|---|
| Teammates | Create and manage specialized agents. | Agent profile, role, model policy, capability grants, memory scope. |
| Work | Conversation plus durable objectives, plans, activity and deliverables. | Conversation, objective, run, step, event, artifact. |
| Routines | Manage scheduled or event-triggered objectives. | Routine, occurrence, run, catch-up rule, notification policy. |
| Memory | Inspect user and agent memory. | Memory item, source, scope, retention, deletion state. |
| Activity | Review ongoing and past work across teammates. | Event, approval request, status, notification. |
| Settings | Configure providers, connectors, permissions, appearance and data controls. | Provider profile, connector, grants, retention and export settings. |

This is a proposed original product model, not a claim that GrokBot uses this exact navigation.

## Functional requirements

### Agent creation and management

- **PR-AG-01:** User can create an agent by entering a name, role, instruction, preferred model/provider policy and task categories.
- **PR-AG-02:** User can select capabilities and scopes during creation; the default agent has no access to private filesystem, connectors or external writes until granted.
- **PR-AG-03:** User can edit a profile. Each objective records the profile revision it started with.
- **PR-AG-04:** User can pause, resume, duplicate, archive and delete a profile with clear consequences for active work and memory. Pausing a profile prevents new runs and routine claims; active runs are paused only through their own run controls or when background execution is disabled.
- **PR-AG-05:** Agent detail shows enabled tools, memory scope, provider policy, active work and recent history.

### Conversations and durable objectives

- **PR-WK-01:** Conversation is linked to an agent and can promote a request into a durable objective with success conditions.
- **PR-WK-02:** Each objective shows queued, planning, running, waiting for approval, pausing, paused, blocked, verifying, completed, failed, cancelled or outcome unknown status.
- **PR-WK-03:** A run exposes plan steps, dependencies, current action, event history, evidence and budget.
- **PR-WK-04:** User can edit a plan before execution, add a constraint, pause, resume, cancel or request a replan.
- **PR-WK-05:** Deliverables are presented as inspectable files, summaries, links or structured results with source/evidence links.
- **PR-WK-06:** Completion requires evidence for each declared success condition or a visible user-accepted limitation.
- **PR-WK-07:** A pause request moves a live run through `pausing` to nonterminal `paused`. It blocks new dispatch, safely interrupts or reconciles in-flight work, and waits only until a configured safe-point deadline bounded by the operation deadline. If the outcome is still uncertain, record `unknown` and fence dependent work without claiming the external action stopped. Persist a checkpoint and preserve unexpired approvals whose request has not changed. Repeated pause requests are idempotent.
- **PR-WK-08:** Resume revalidates current identity, permissions/grants, target scope, provider policy, approval validity and remaining budgets. A valid standing grant or unexpired matching approval is reused without another prompt. A failed check keeps the run paused or marks it blocked with a reason.
- **PR-WK-09:** Cancellation is terminal and distinct from pause. It prevents new dispatch, records late or unknown effects and cannot resume; continuation requires a linked new run.

### Computer workspaces and artifacts

- **PR-CM-01:** Each run identifies the environment type and shows a boundary summary: local/isolated, accessible files, network and persistence.
- **PR-CM-02:** Files and terminal use are scoped to a selected workspace. Imports and exports are explicit.
- **PR-CM-03:** Browser tasks show current site/account and let the user take over or stop the session.
- **PR-CM-04:** File writes produce a preview/diff and a recoverable artifact record.
- **PR-CM-05:** If the environment is unavailable or lacks an expected isolation property, the run stops and explains the limitation.

### Routines, proactive work and notifications

- **PR-RT-01:** User can create a one-time or recurring routine from a natural-language task and review a structured schedule before saving.
- **PR-RT-02:** Routine includes timezone, enabled agents/tools, budget, notification rule, catch-up policy and pause state.
- **PR-RT-03:** Each scheduled occurrence appears as a separate run with stable ID, result and outcome.
- **PR-RT-04:** User can pause, resume, run now, edit or delete a routine; edits create a new version.
- **PR-RT-05:** Notifications link to the exact run or approval and distinguish success, failure, blocked work and unresolved outcome.

### Memory and learning

- **PR-MM-01:** Memory view lists items by scope, type, source, date, confidence and retention.
- **PR-MM-02:** User can edit, pin, forget, export and pause capture.
- **PR-MM-03:** A memory item can be explained: why it was saved and why it was retrieved.
- **PR-MM-04:** Learned skill/workflow is a proposal until approved; version and rollback are available.
- **PR-MM-05:** Delete propagates to local indexes, summaries and caches; external copies and connector obligations are disclosed.

### Collaboration

- **PR-CO-01:** User can select or create specialist agents and delegate an objective step to them.
- **PR-CO-02:** Parent and child show linked status, scope, budget, artifacts and evidence.
- **PR-CO-03:** Child cannot receive parent transcript, tools or credentials by default.
- **PR-CO-04:** Parent verifies the child result before marking the parent objective complete.
- **PR-CO-05:** Resource conflicts, conflicting evidence and failed children are surfaced instead of silently summarized away.

### Tools, permissions and user intervention

- **PR-TP-01:** Every agent profile displays available and enabled capabilities distinctly.
- **PR-TP-02:** Approval requests show action, target, content/data leaving device, scope and duration.
- **PR-TP-03:** User can allow once, allow within a narrow scope, deny or cancel; permission changes are logged.
- **PR-TP-04:** Denied or declined action is not retried through a different tool or wording to evade the decision.
- **PR-TP-05:** User can pause all work, cancel a run or take over the computer session.
- **PR-TP-06:** A pause, worker restart or routine resumption does not create a duplicate approval when an existing grant or pending approval still covers the unchanged action. Revocation, expiry, changed arguments or changed target requires a fresh policy decision.

### Background execution lifecycle

- **PR-BG-01:** Closing a window closes only that window; a run the user already started may continue while the desktop app/runtime remain active. Window close alone does not authorize a worker to continue after app quit.
- **PR-BG-02:** Quitting the desktop app safely pauses runs unless both background execution is enabled and the specific run/routine is authorized to continue.
- **PR-BG-03:** The explicit background setting allows only the signed per-user worker to survive app quit and optionally start at login. It does not widen tool permissions or approval scope.
- **PR-BG-04:** Disabling background execution stops new background claims, pauses active background runs after a safe checkpoint, preserves valid approvals and checkpoints, and then stops the worker.
- **PR-BG-05:** Sleep suspends local execution; shutdown/checkpoint and startup recovery reconcile dispatch intents before continuing. Interrupted active runs auto-recover only with background-worker and run-level authorization; otherwise they pause. Already-paused runs never auto-resume. Missed routine occurrences follow their configured catch-up policy.
- **PR-BG-06:** Temporary network loss pauses or retries only network-dependent work under bounded policy; uncertain external effects are reconciled before any retry.

## Native desktop and platform direction

**[INF]** Start with a macOS desktop experience because native SwiftUI, keychain access, local notifications and user-controlled accessibility permissions fit the teammate/workspace workflow. Declare supported macOS versions only after the first capability spike. Windows, Linux, mobile and remote sync are later platform decisions.

Native access is opt-in and capability-specific. The app requests system permission at the point of use and reports denied capability without disabling unrelated product features.

## Visual identity direction

Use an original “focused workshop” direction: distinct agent color/shape markers, crisp work-state typography, a calm canvas for conversation and task evidence, and restrained motion for active work. Avoid copying competitor layouts, iconography, illustrations, color signatures or exact wording. Validate the visual system with accessibility contrast, reduced motion, keyboard navigation and clear state labels.

## First-release limits

- General web-hosted agent platform or multi-tenant service.
- Cloud infrastructure and always-on remote execution are not implemented in the first release. The execution-provider contract remains extensible for future persistent remote computers and always-on execution; this limit does not permanently exclude them.
- Unbounded autonomous permissions or silent external communication.
- Automatic model training from user transcripts.
- Broad third-party connector catalog before the policy and revocation model exists.
- Proprietary product UI cloning or unsupported claims of feature parity.

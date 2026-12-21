# Unknowns and assumptions

## Largest unknowns

| Priority | Unknown | Why it matters | How to resolve |
|---|---|---|---|
| P0 | **[U]** Exact first-party Grok Bot capabilities and UI workflows. | Defines functional-fidelity targets and terminology. | Retrieve xAI's product/Help pages after adding approved access to `x.ai` / `docs.x.ai`, or review an authorized user session. |
| P0 | **[U]** Whether work survives app close, device sleep or process failure. | Determines local vs hosted workers and task persistence requirements. | First-party docs or an authorized lifecycle observation with a harmless task. |
| P0 | **[U]** What the “computer” is and how it is isolated. | Drives security, cost, latency, user takeover and platform choices. | First-party technical/security materials or direct observation of an authorized environment session. |
| P0 | **[U]** Data location, synchronization, retention, export and deletion. | Determines privacy model, storage schema and account/sync design. | Product privacy/retention documents and settings, accessed through allowed sources. |
| P1 | **[U]** Memory scopes and editing/forgetting behavior. | Affects context assembly and user trust. | Public help docs or an authorized create/edit/delete workflow. |
| P1 | **[U]** Routine timing, time zones, missed runs and triggers. | Determines scheduler guarantees and background requirements. | Product docs or controlled routine observations. |
| P1 | **[U]** Approval categories, app OAuth scopes and tool catalog. | Drives broker policy and required user interaction. | Public connector/permission docs or authorized settings and approval flows. |
| P1 | **[U]** Provider/model routing, fallback and usage limits. | Affects adapter boundaries and user disclosure. | Product settings/help docs. The public xAI SDK alone is insufficient. |
| P1 | **[U]** Collaboration semantics, shared context and concurrent Bot behavior. | Determines handoff/run ownership and thread model. | Authorized handoff workflow and first-party documentation. |
| P1 | **[U]** Client platforms, native integrations and system requirements. | Affects SwiftUI/Rust viability and packaging. | Official download/system-requirements page and native-client inspection if authorized. |
| P2 | **[U]** Accessibility, error states and recovery details. | Required for behavioral and accessibility fidelity. | Observe target UI across empty, offline, permission, cancellation and recovery states. |
| P2 | **[U]** Service architecture, databases and deployment topology. | Useful for comparison, but not required for an independent implementation. | Public technical material or authorized binary analysis; do not infer it from user-facing behavior. |

## Assumptions used for the TasselBot proposal

- **[I]** TasselBot begins as a single-user desktop application with local durable state. This is a starting point, not a claim about the reference.
- **[I]** Users should be able to create named agents with role instructions and explicit tools.
- **[I]** Tasks and routines should survive application restart; if continuous operation across device shutdown becomes a requirement, a hosted worker will be needed.
- **[I]** External effects should pass through a broker with a visible permission model.
- **[I]** Memory is a scoped data object that users can inspect and delete, not an invisible consequence of a long transcript.
- **[I]** The public xAI API can be one optional model adapter. TasselBot does not require Grok Bot's internal provider design.
- **[I]** The UI may borrow common teammate/work-management concepts while using independent wording, layout, artwork and implementation.

## Research-access limitation

The task environment reports a restricted, enforced egress policy that does not include `x.ai` or `docs.x.ai`. Requests to those hosts failed at the environment tunnel. This is not evidence about the site's user-facing availability. GitHub sources remained available through the GitHub connector.

No target binary was present in the checkout or provided as an authorized artifact. The REA/Ghidra provider check passed, but no analysis project was created and no decompilation was performed. The active Codex REA setup also reports a missing skill copy in the broader environment health check; it was not repaired because native MCP discovery repair was explicitly out of scope and no target binary required it.

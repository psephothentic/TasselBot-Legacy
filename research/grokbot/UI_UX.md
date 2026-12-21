# UI and workflow research

## Evidence boundary

**[O]** No Grok Bot UI was observed. There was no authorized product account/session, and the public product page could not be retrieved through the current environment's egress policy. The repo contains no product screenshots or app binary.

**[S]** The README for an unofficial clone describes a three-part screen: Bot navigation, a teammate chat thread and a computer/activity panel. It also mentions Bot creation, first-launch onboarding, routines, connection check-ins and Bot handoff. The same source says its screen activity is simulated; its screenshots are from the clone. These details are research leads only, not a reproduction spec. See [S1](SOURCES.md#s1--unofficial-grokbot-clone-readme).

## Reported workflow cues (unverified)

The clone author reports these flows:

1. Create or choose a named Bot with a role.
2. Give it work in a dedicated chat thread.
3. See a working state and activity messages in a computer panel.
4. Continue after an app sign-in/check-in when a needed connection is absent.
5. Invite another Bot into the thread, receive its contribution and hand control back.
6. Review or create a scheduled Routine.

**[S]** This sequence is reported by the clone author. No timing, error, accessibility, interruption or persistence behavior is established for Grok Bot.

## TasselBot information architecture proposal

**[I]** Use a work-oriented shell with these destinations:

- **Teammates:** create, configure, pause and review Bots.
- **Work:** objectives and runs, grouped by status, with filters for approvals and failures.
- **Routines:** schedule definitions, next run and recent occurrence history.
- **Connections:** providers, app connectors, granted scopes and secret status.
- **Settings:** data location, retention, model defaults, privacy and export.

For an open Bot or objective, show a conversation and a structured activity timeline in the main work area. A collapsible inspector can show the current objective, active run, tools used, pending approval and deliverables. **[I]** The layout should support narrow windows by collapsing navigation and showing the inspector as a sheet; it should not depend on a fixed three-column clone layout.

## Interaction rules for fidelity and clarity

- **[I]** Make task status legible in text as well as color: queued, running, waiting for approval, waiting for the user, paused, succeeded, failed and cancelled.
- **[I]** Show the planned action and its target before an approval; distinguish “needs a sign-in” from “asks permission to act.”
- **[I]** Keep the run timeline visible after a task ends. Provide a separate result/deliverables area so users can tell what was proposed, attempted and completed.
- **[I]** Let users stop or pause an active run from the run header. Show what could not be stopped immediately, such as a provider request that is still resolving.
- **[I]** A Bot handoff should name the receiving Bot, show which context is shared and identify who owns the next step.
- **[I]** Routine creation should preview schedule, time zone, first occurrence and missed-run behavior before activation.
- **[I]** Keep provider/model identity visible per run when more than one provider is configured. Explain a model fallback instead of switching silently.
- **[I]** Use original TasselBot artwork, language and layout. Functional similarity is enough; do not copy clone or xAI visual assets.

## UX questions to answer with an authorized target session

**[U]** Observe where Bot creation, objective editing, Routine management, approvals, connected-app sign-in and handoff live in the real product. Capture their labels, defaults, empty states, errors and interruption recovery. Confirm whether the computer panel is live, whether user takeover is available, and how a completed run is revisited. Do not infer these from a static landing page.

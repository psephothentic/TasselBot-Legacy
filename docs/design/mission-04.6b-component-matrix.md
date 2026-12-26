# Mission 04.6B — component and interaction reference matrix

## Engineering reference

Old Tassel is the sole frontend engineering reference for this transition. The inspected project is Apache-2.0 licensed at its root, and apps/web declares Apache-2.0. The new prototype does not copy Old Tassel source code, CSS, assets, logos, avatars, or product copy. It reimplements the component boundaries using the current Tauri prototype's existing React, TypeScript and lucide-react dependencies.

| Old Tassel source | Observed engineering pattern | Tauri prototype mapping | Scope boundary |
|---|---|---|---|
| apps/web/src/pages/shell/sidebar/sidebar-layout.tsx | One layout owner controls sidebar width, collapsed state and resize affordance; motion respects reduced-motion preference | App shell uses the measured 378 px primary-target sidebar and compactens it at narrow widths | No persisted width or drag-resize behavior is part of the primary-screen review |
| apps/web/src/pages/shell/sidebar/sidebar-roster.tsx | Roster groups and rows are composed separately; selected row, focus, hover and contextual actions are explicit | WorkspaceSidebar and TeammateRow reproduce the target's search, full-height roster, selected neutral row, timestamps and unread marker | Teammate creation is deferred; its plus control is disabled and labeled unavailable |
| apps/web/src/pages/shell/sidebar/shell-sidebar.tsx | Sidebar composes identity/navigation, search, roster and account or lower-priority destinations | WorkspaceSidebar follows screenshot 07's roster-first hierarchy, with local fixture/account context at the bottom | Plugins are disabled and labeled disconnected; no extra product navigation is presented |
| apps/web/src/pages/shell/chat/chat-column.tsx | Conversation column owns the relationship between header, transcript body and composer | ConversationHeader and ConversationCanvas map the 575 px center column and bottom composer independently | No routing or runtime subscriptions are connected |
| apps/web/src/pages/shell/chat/chat-header.tsx | Compact teammate identity and secondary panel controls live in a short header | ConversationHeader shows the avatar/name and a control for the adjacent context panel | Computer preview content is explicitly illustrative; no computer action is available |
| apps/web/src/pages/shell/chat/transcript.tsx and message-view.tsx | Transcript and per-message rendering have separate ownership | ConversationCanvas and MessageItem map time, alternating bubble alignment and the inline file card | Message and attachment content are local fixtures, not persisted or downloadable |
| apps/web/src/pages/shell/composer/composer.tsx, composer-parts.tsx and composer-mentions.tsx | Composer behavior is decomposed by responsibility and explicit submission state | Composer is a custom pill-shaped control group with an accessible text field, disabled unavailable controls, and local-only send | No files, voice, inference, tool execution, retry, streaming, or remote response is connected |
| packages/ui-web/src/bot-avatar.tsx and bot-avatar-activity.tsx | Avatar view receives identity/status, while the application supplies activity through a separate event source | Avatar renders independently authored SVG silhouettes with the target's shape/color diversity and slight hover/focus gaze | No runtime activity states or idle loops are fabricated |
| packages/ui-web/src/hooks/use-avatar-motion-visibility.ts | One visibility observer coordinates offscreen/document-hidden and reduced-motion behavior | Prototype uses CSS-only, low-amplitude motion primitives and OS reduced-motion media query | No JavaScript animation loop or activity event source is added |
| packages/ui-web/src/components/ui/dialog.tsx | Dialog structure, focus, overlay, close control and sizing are reusable | The existing local appearance chooser remains keyboard-accessible but is not part of the screenshot 07 canvas | No account, provider, or teammate settings surface is claimed |
| packages/ui-web/src/components/ui/popover.tsx and context-menu.tsx | Small contextual menus are separate from product operations and have clear keyboard affordances | Existing reusable menu code stays available for later targets; screenshot 07 does not add a new popover workflow | No teammate management or authorization menu action is fabricated |
| packages/ui-web/src/components/ui/button.tsx | Buttons centralize variants and focus/disabled behavior | IconButton and semantic buttons use shared focus and surface tokens | No visual identity or source code copied |
| packages/ui-tokens/src/tokens.css | Shared semantic variables cover appearance-dependent colors and dimensions | tokens.css centralizes measured surfaces, selected foreground, avatar palette, spacing, geometry and motion durations | Values are TasselBot tokens; the approved Grok-derived colors are measured from the supplied images, not recovered source design tokens |

## TasselBot component ownership after 04.6B

| Area | Module | State owner | Accessibility and motion |
|---|---|---|---|
| Application shell and shortcuts | src/app/App.tsx | FixtureWorkspace reducer | Escape and Cmd+Option+I inspector toggle; Cmd+, appearance dialog |
| Sidebar and roster | src/components/navigation/WorkspaceSidebar.tsx | FixtureWorkspace reducer; row refs remain local to the sidebar | Explicit selected state, search name, arrow/Home/End navigation, visible focus |
| Roster row types | src/components/navigation/TeammateRow.tsx | Parent supplies selected data and actions | Semantic buttons with aria-pressed |
| Avatar identity | src/components/teammates/Avatar.tsx | Fixture teammate identity, authored SVG silhouette and approved color token | Decorative avatar is hidden from assistive tech because adjacent identity text names it; hover movement is nonessential |
| Conversation header | src/components/conversations/ConversationHeader.tsx | FixtureWorkspace reducer | Named control toggles the adjacent context panel; no conversation selector is shown in the primary target |
| Transcript and scrolling | src/components/conversations/ConversationCanvas.tsx | FixtureWorkspace reducer for visible conversation | Conversation log; scroll follows conversation selection or message append |
| Message presentation | src/components/conversations/MessageItem.tsx | Fixture messages and one fixture attachment | Bubble alignment and the attachment card mirror screenshot 07; local submissions carry an explicit local-preview label |
| Composer | src/components/conversations/Composer.tsx | Local React draft state; submitted content enters fixture reducer only | Enter submits, Shift+Enter inserts a newline, IME composition is respected; unavailable attachment/voice controls are disabled |
| Context inspector | src/components/teammates/TeammateInspector.tsx | Selected fixture teammate | Named complementary region; example screen and routines are labelled illustrative and have no action |
| Preview dialogs | src/components/settings/PreviewDialogs.tsx | FixtureWorkspace reducer for appearance and open state | Shared Dialog focus trap, Escape close and focus return |
| Shared menu/dialog controls | src/components/primitives/ActionMenu.tsx, Dialog.tsx and IconButton.tsx | Local component state | Keyboard menu navigation, visible focus, dialog focus containment |
| Design tokens and motion | src/styles/tokens.css and motion.css | CSS custom properties and OS media query | Light/dark token pairs, reduced-motion duration suppression |
| Fixture and view types | src/fixtures.ts, src/types.ts and src/state/fixtureWorkspace.ts | Tauri prototype process memory only | No path to SQLite, runtime IPC, model providers or credentials |

## Dependency and license decision

The Tauri prototype's direct runtime dependencies remain @tauri-apps/api 2.13.0 (Apache-2.0 OR MIT), lucide-react 1.96.0 (ISC), React 19.3.1 (MIT), and React DOM 19.3.1 (MIT). Build dependencies remain the pinned Tauri CLI, Vite, TypeScript and React plugin already present in package.json and package-lock.json. The regression suite uses Node's built-in test runner; no dependency was added.

Old Tassel's reusable web components rely on internal @tassel/ui-web, @tassel/core, @tassel/contracts, @tassel/chat-ui, localization and product state packages, along with their app build pipeline. They are not a published standalone component package. The prototype therefore adapts the separation of responsibility and interaction patterns without pulling in workspace-only packages or using Old Tassel's brand assets.

## Motion catalog and evidence status

Durations here are proposed for TasselBot. They are not timings sampled from Grok Bot:

| Motion state | Tauri primitive | Proposed timing | Runs in this prototype |
|---|---|---:|---|
| Idle avatar | Static identity | None | Yes |
| Roster avatar hover/focus | Eye group shifts by 1 px, with identity-color transition | 120 ms token | Yes; driven by actual pointer/focus state |
| Thinking or working avatar | Small state indicator breathe | 1.8 s / 1.4 s | No; no runtime activity source |
| Waiting avatar | Static secondary indicator | None | No |
| Message inserted | 4 px fade/settle | 180 ms | Only for a user-added local preview message |
| Context panel enters | 4 px settle | 180 ms | Yes when opened |
| Menu opens | 2 px settle | 120 ms | Yes |
| Dialog overlay/panel | Fade and 4 px settle | 180 ms | Yes |
| Composer focus | Border and low-opacity ring | 120 ms | Yes |
| Activity, approval, memory, skill or computer handoff entry | Shared event-card selector | 180 ms | No; no corresponding state or feature is present |

CSS motion is limited to opacity, small translations, a 1 px avatar gaze shift and control transitions. It is not driven by timers or JavaScript animation frames. The OS reduced-motion preference reduces all nonessential animation and transition durations to 0.01 ms. The static Grok image archive cannot reveal actual animation easing, frequency, timing or state transitions; only source patterns from Old Tassel informed the use of CSS tracks and explicit state-driven activity.

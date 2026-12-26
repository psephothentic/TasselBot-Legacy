# Mission 04.6B — visual structure and evidence plan

> This earlier 04.6B proposal describes the rejected reference-inspired shell and is not the current visual target. The screenshot-driven primary workspace target and its measured geometry are documented in [mission-04.6b-primary-workspace-reconstruction.md](mission-04.6b-primary-workspace-reconstruction.md). Only screenshot 07 is in the current review phase; the other 19 images remain separate targets for after approval.

## Reference-based shell proposal

The supplied archive has no source design files or device scale metadata. Screenshot dimensions are raster pixels, so the values below are implementation targets in CSS pixels at the prototype's 1260 × 820 default window, not claims about Grok Bot's original point sizes. Layout ranges are inferred from the desktop screenshots, then tuned to the Tauri prototype's wider and shorter window.

| Region | Prototype target | Evidence from Grok Bot references | Rationale |
|---|---:|---|---|
| Window | 1260 × 820, resizable, minimum 900 × 620 | Screens 03, 04, 07–11 show desktop windows; their scale is not known | Keep the current Tauri window and minimum size because resizing is a prototype requirement |
| Sidebar | 280 px; 260 px at widths below 1080 px | Screen 07 has a roughly 27% roster; screen 08 around 34%; screen 10 about 26% | Use a compact, stable roster width near the median evidence while avoiding a wide dashboard rail |
| Conversation canvas | Remaining width; message measure capped at 700 px | Screens 07–11 emphasize broad conversation space and readable content | Give messages the visual priority; leave optional room for a context inspector |
| Context inspector | 300 px, optional; overlays at narrow desktop widths | Screens 07, 09 and 10 show a distinct context surface | Keep it secondary and dismissible; don't reserve a permanent column when space is constrained |
| Sidebar top controls | 38 px control row; 8 px outer inset | Screens 03, 07–10 show compact top controls and search | Preserve space for roster names and recent-message previews |
| Roster row | 44 px minimum; 34 px avatar; 6 px vertical separation | Screens 07–10 show compact rows with 32–40 px identity marks | The current 52 px row is too tall for a desktop roster and wastes vertical room |
| Selected roster row | Neutral fill, 8 px radius, 4 px horizontal inset | Light sample: #E1E1E1; dark samples: #313131/#363636 | Match the quiet reference treatment; keep selected foreground explicitly paired for contrast |
| Header | 48 px high; 14 px side inset | Screens 07–10 use short identity headers with small utility controls | Reduce the current 58 px header and omit a second oversized conversation title |
| Conversation content | 680–720 px maximum measure; 20–24 px block spacing | Screens 08–11 prioritize transcript text and allow broad text blocks | Keep reading width usable without forcing full-window message lines |
| Composer | 660–720 px maximum; 68–84 px initial height, grows with content | Screens 07–09 show an inset, pill-like but restrained message field | Maintain a compact anchored composer with a visible local-fixture boundary |
| Inspector sections | 12 px horizontal inset; 12 px section rhythm | Screen 10 shows compact text-led profile settings on dark surface | Avoid the current card-heavy feel and expose identity/context in a quiet hierarchy |
| Dialog | 400–480 px maximum width; content-sized height | Screen 06 shows a centered dialog, scrim and clear primary/secondary actions | Use a native-feeling reusable dialog only for real prototype settings; do not add fake workflows |

### Shell mapping

The desktop structure is a 280 px roster, a flexible transcript, and an optional 300 px inspector. The transcript and composer share a 700 px maximum measure. At widths below 1080 px, the inspector overlays the conversation and can be dismissed with Escape; it does not make the transcript column narrower. Below 900 px the packaged prototype's declared window minimum applies. The sidebar scroll region owns the roster, and the conversation transcript owns its own scroll position. This keeps the application responsive without introducing a permanent dashboard layout.

## Visual reference map

| Grok Bot screen | What was observed | TasselBot component direction | What is not inferred |
|---|---|---|---|
| 01 desktop sign-in | White surface, strong black action, blue focus outline | Focus ring token and primary action | Sign-in or account behavior |
| 02 mobile welcome | White mobile canvas, large title, avatar colors | Avatar color options only | Mac window dimensions or onboarding |
| 03 light Bot setup | Split sidebar/editor, gray selection, form outline, disabled control | Sidebar selection, input and disabled tokens | Exact point sizes |
| 04 dark Bot setup | Same hierarchy on #070707/#111111 surfaces, charcoal selection | Dark semantic mappings | Hover or transition behavior |
| 05 mobile creation | Large avatar preview and compact shape/color controls | Avatar component can support identity configuration later | Mobile sheet geometry |
| 06 primary Bot modal | Centered dialog over dimmed window | Reusable dialog primitive | Product-specific primary-Bot role |
| 07 desktop/mobile overview | Roster, central transcript, optional details pane | Sidebar, conversation canvas, dismissible inspector | Routines, mobile features, exact column proportions |
| 08 action cards | Transcript-led view, pale assistant surface, compact result actions | Structured message part and action-card component boundaries | Execution support in this prototype |
| 09 browser handoff | Broad transcript plus optional screen context pane | Conversation column and optional inspector | Browser/computer handoff capability |
| 10 dark settings | Three pane dark workspace, text-led compact details | Dark token map and inspector | Actual runtime settings behavior |
| 11 skill teaching chat | Wide conversational content and saved-skill response | Message content hierarchy | Skill execution capability |
| 12 voice memo | Audio/transcript surface in conversation | Future message-part architecture | Audio support in this prototype |
| 13 voice overlay | Floating phone control overlay and stop action | Motion state vocabulary only | Desktop voice layout or animation timing |
| 14 mobile plugins/chat storyboard | Repeated neutral mobile panels | Neutral surface consistency | Plugin marketplace or mobile workflows |
| 15 plugin install page | Dark centered detail panel | Neutral dark surfaces | Plugin installation behavior |
| 16 marketplace detail | Restrained border and one blue action | Blue reserved for selected/focus interaction | Provider availability or marketplace design |
| 17 Bot template catalogue | Dark cards, search and filters | Searchable roster patterns | A TasselBot marketplace |
| 18 routine trigger grid | Compact outlined rows | Reusable compact settings-row geometry | Routines or event triggers in this prototype |
| 19 routine history | Dark grouped settings and status labels | Text-plus-icon status treatment | Scheduling or run history behavior |
| 20 terminal permission card | Proposed action, context and explicit allow/deny choices | Future approval card boundary | Any general-purpose command capability |

## Motion and animation evidence

The archive consists of static raster images. It cannot establish hover transitions, easing curves, durations, avatar loops, stream reveal cadence, dialog entrance/exit motion, scrolling behavior, waveform motion, or focus animation. No Grok Bot motion timing is claimed. Screen 13 shows a static voice waveform, screen 06 shows a static modal, and screen 20 shows a static approval card; their presence does not prove how those states animate.

The Tauri prototype uses a centralized motion vocabulary for its own shell, dialog, menu, message appearance, composer focus and future status-state primitives. Durations and curves are proposed design choices, not measurements of Grok Bot. No timer-based or fabricated inference animation is allowed. Reduced Motion removes nonessential movement. Avatar activity visuals are driven only by an explicit state prop; fixture state remains idle unless an actual local preview interaction produces an ordinary UI state.

## Old Tassel engineering references

Old Tassel is an Apache-2.0 licensed project. Its layout source separates sidebar layout, roster, chat column, header, transcript and composer. The reusable patterns worth adapting are component boundaries and explicit state/ownership: sidebar sizing is managed in apps/web/src/pages/shell/sidebar/sidebar-layout.tsx; roster rows, groups and contextual controls live in sidebar-roster.tsx; the transcript/chat column and composer are separate; Avatar, Button, Dialog, Popover and ContextMenu are primitives in packages/ui-web/src. Its motion code uses CSS tracks and avoids per-frame React updates; the visibility hook pauses work for offscreen/hidden documents and reduced motion.

This prototype reimplements those boundaries with the dependencies it already has. It does not import Old Tassel components, CSS, icons, avatar art, logos or internal packages. The source patterns are cited as engineering references; TasselBot retains its own neutral palette, fixture labels, visual assets and authorized IPC.

## Accessibility and state requirements

- Roster rows expose selected state, have visible keyboard focus, and support arrow/Home/End navigation.
- Icon-only controls have accessible names and a visible focus ring. Menus and dialogs support Escape and return focus to the opener.
- Selection is readable in both appearances using selected text and supporting text tokens; blue is limited to focus and meaningful interaction state.
- Every execution-like, approval-like or activity-like item is either absent or labeled as fixture/context. The prototype has no execution, approval, memory, skill, computer, or routine action.
- Native system appearance is the default. Reduced Motion suppresses nonessential transitions and infinite state loops; no animation is driven by an interval.
- Keyboard, VoiceOver, actual platform light/dark, and reduced-motion verification need a supported macOS UI session. Source-level checks alone do not count as interaction verification.

## Capture and inspection limitations

The static archive was inspected alongside official Grok Bot pages through the supported web integration, including the product page, overview, “How Grok Bot works,” and messaging/collaboration guidance. That integration returns page text and links but did not expose interactive playback or frame-by-frame motion inspection. The product page lists a “Watch the film” media element, but its returned playback state was `0:00 / 0:00`; no movie frames or transition sequence were available. Local Chrome had already crashed twice in AppKit `HIServices RegisterApplication`, so local browser launches were stopped. No sandbox, security, or crash-reporting protections were changed. Grok website animation timing, hover states, focus motion, state transitions, and interaction sequences therefore remain **unobserved**; no behavior or timing is inferred from the static screenshots.

An actual packaged-app capture and screen recording require a stable, authorized GUI/LaunchServices session and capture integration. The single standard LaunchServices attempt made after packaging did not start this Tauri app: the resulting crash report identifies the old SwiftUI executable `TasselBotDesktop`, bundle ID `com.tasselbot.desktop`, at `/private/tmp/*/TasselBot.app`; the expected prototype is `tasselbot-desktop-prototype`, bundle ID `com.tasselbot.desktop.prototype`, at the project-local release bundle path. The native app then aborted in `HIServices RegisterApplication`. The app launch was not retried. The LaunchServices target-resolution cause remains undetermined. The existing Mission 04.6 screenshots are retained only as the previous package baseline; they are not evidence for this refactor.

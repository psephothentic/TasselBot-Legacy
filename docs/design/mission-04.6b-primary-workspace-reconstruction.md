# Mission 04.6B — primary workspace screenshot target

## Acceptance image

This phase targets only `GrokBot UI/07_desktop_mobile_workspace_overview.jpg`. The source raster is 2048 × 1152. The desktop window is the left composition; the phone panel on the right is not part of this macOS workspace target. The archive's other 19 screenshots remain separate future acceptance targets and are not being implemented in this phase.

## Measured desktop composition

Coordinates below are approximate raster measurements from the supplied image. They describe the visible outer window and major dividers; they are not inferred source-code values from Grok.

| Region | Approx. reference bounds | Approx. size | Target relationship |
|---|---:|---:|---|
| Desktop app window | x 93–1482, y 88–1064 | 1389 × 976 px | Rounded macOS window, with native traffic lights visible at the top left |
| Roster/sidebar | x 94–472 | 378 px wide, 27.2% | Fixed left rail with search, dense teammate roster, bottom tool/account rows |
| Conversation canvas | x 472–1047 | 575 px wide, 41.4% | One centered chat column; transcript fills height; composer sits at the bottom |
| Context panel | x 1047–1482 | 435 px wide, 31.3% | Persistent right panel with top controls, preview area, caption, and compact routine rows |
| Search field | x 109–457, y 154–196 | 348 × 42 px | 16 px horizontal rail inset; rounded neutral field |
| Roster rows | x 109–457; about 72–77 px high | 9 visible items | Avatar at left, name and one-line preview, timestamp or unread mark at right |
| Message measure | x 499–1020 | about 521 px | Alternating left assistant and right user bubbles, with no per-message metadata row |
| Composer | x 499–1020, y 986–1049 | about 521 × 63 px | Single floating capsule with leading add control, prompt, and trailing voice control |
| Context preview | x 1063–1465, y 148–399 | about 402 × 251 px | Embedded preview inside the right panel, followed by a centered caption |

The image appears to use a macOS system sans face. The primary text is around 19–21 raster px; roster secondary text is around 16–18 px. Main message bubbles have approximately 20–24 px corner radii. The search is more compact, around 12 px radius. Main vertical dividers are thin neutral strokes. The left rail and conversation canvas are near-white; assistant messages use a light gray fill; user messages use a near-black fill with white text. The palette direction matches the approved Grok-derived semantic tokens.

## Composition and content hierarchy

1. The native macOS window controls occupy the top-left titlebar. The sidebar begins with a single plus control at its upper right; it does not begin with product tabs or an engineering status panel.
2. Search directly precedes the teammate roster. Teammate rows are tall and text-led, with individual sculpted colored avatars, one-line latest-message previews, timestamps, and an unread dot where appropriate.
3. The central column begins with the selected teammate's avatar and name at upper left and a computer/context control at upper right. It has no separate navigation bar, oversized page title, or message author/time metadata.
4. A small centered time label precedes the transcript. User messages are right-aligned dark bubbles; teammate messages are left-aligned pale surfaces. A file result is a compact inline attachment row.
5. The composer is a narrow, centered capsule at the bottom edge of the conversation column, with add, prompt, and voice-control positions matching the reference.
6. The right panel begins with back, share, settings, and close control positions. It shows a large contextual preview, caption, then a text-led list. TasselBot's local fixture labels must make clear that this preview is illustrative and does not represent a connected computer or running routines.

## Prototype mapping and limits for this phase

The implementation must preserve the three-column geometry, roster hierarchy, avatar silhouettes, bubble contrast, inline file-part geometry, composer control positions, and context-panel structure. Names and fixture copy may differ where needed to avoid copying product content. Avatar illustrations are independently authored SVGs; no Grok or Old Tassel assets are copied.

The primary workspace target does not authorize teammate creation, avatar customization, computer control, routine execution, or provider settings. Unavailable actions must remain disabled or absent and must be identified as unavailable in the local preview. Approval for this workspace is required before implementing the other image targets or any additional screen.

## Engineering reference

Old Tassel's `apps/web/src/pages/shell/chat/chat-column.tsx` separates header, independently scrolling transcript, and composer; `chat-header.tsx` floats a compact identity/control row over the chat; `sidebar-layout.tsx` owns sidebar sizing and reduced-motion-aware resizing. `packages/ui-web/src/bot-avatar.tsx` separates avatar identity from runtime status, while `use-avatar-motion-visibility.ts` shares one intersection observer and pauses movement for hidden/offscreen/reduced-motion cases. `logo-avatar.css` keeps idle avatars still and uses state-driven CSS for real activity. The TasselBot implementation follows those boundaries and only animates actual local interface transitions; no busy avatar state is fabricated.

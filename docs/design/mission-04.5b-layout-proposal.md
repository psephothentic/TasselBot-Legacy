# Mission 04.5B — Dimensioned shell proposal

## Design basis

This proposal uses GrokBot_UI.zip images `10_desktop_chat_bot_settings_dark.png` and `07_desktop_mobile_workspace_overview.jpg` as visual references. Old Tassel informs component boundaries and interaction patterns only. The approved Grok-derived TasselBot palette and system typography remain in force.

Reference measurements below are approximate screenshot pixels, taken from the visible desktop application bounds. The screenshots do not disclose device scale, so these are proportion and geometry references rather than claims about native point values.

## Reference measurements

| Reference | Visible desktop bounds | Sidebar | Conversation | Context panel | Proportions |
|---|---:|---:|---:|---:|---:|
| Grok image 10, dark settings | ~1042 × 760 px | ~280 px | ~440 px | ~320 px | 27% / 42% / 31% |
| Grok image 07, workspace overview | ~1388 × 975 px | ~380 px | ~574 px | ~434 px | 27% / 41% / 31% |

Both show a compact roster, a readable conversation canvas, and an inspector alongside the conversation. The inspector is contextual content; it does not need to consume space when closed.

## TasselBot target at the existing 1120 × 740 point window

```text
Inspector closed
┌──────────────────────────────┬────────────────────────────────────────────────────────────────────────┐
│ Sidebar 280 pt               │ Conversation canvas 840 pt                                             │
└──────────────────────────────┴────────────────────────────────────────────────────────────────────────┘

Inspector open
┌──────────────────────────────┬──────────────────────────────────────────┬─────────────────────────────┐
│ Sidebar 280 pt               │ Conversation canvas 520 pt               │ Inspector 320 pt            │
└──────────────────────────────┴──────────────────────────────────────────┴─────────────────────────────┘
```

| Element | Proposed size | Treatment |
|---|---:|---|
| Main window | Keep 1120 × 740 pt default | Preserve existing native window behavior and minimum size |
| Sidebar | 280 pt ideal; 240–300 pt resizing range | Custom SwiftUI roster and toolbar; no `List` selection fill |
| Sidebar top controls | 44 pt header; 34 pt search | Compact title/new teammate actions, native focus ring |
| Roster row | 58 pt target | 34 pt avatar; 13–14 pt name; 11–12 pt truthful role/status/preview metadata; neutral selection surface |
| Conversation header | 44 pt | Teammate identity, conversation title/switcher, contextual inspector button |
| Conversation canvas | 840 pt closed; 520 pt with inspector at default width | Message reading width capped at the retained 760 pt token; no oversized pane header |
| Composer | 64–72 pt total target | Anchored at canvas bottom with 16 pt horizontal inset; existing send/stop behavior retained |
| Inspector | 320 pt ideal; 280–360 pt range | Optional profile/settings panel, opened from conversation context; no permanent width when closed |
| Pane borders | 0.5 pt low-contrast hairline | Use only between active surfaces; no repeated heavy separators |

At a narrower window, the inspector should use a native popover or sheet instead of reducing the conversation canvas below a usable reading width. The sidebar remains resizable within its existing token range, with a compact minimum.

## Comparison with the current shell

The current layout reserves approximately 232 pt for the teammate sidebar and another 190 pt for the conversation list before the transcript receives space. At 1120 pt, the two navigation panes consume about 38% of the window continuously. The proposed closed state gives the conversation canvas 75% of the window width; the conversation picker moves to a contextual header popover, while the inspector opens only when requested.

With the inspector open, the proposed 280 / 520 / 320 pt division keeps the three surfaces close to Grok image 10's measured 27 / 42 / 31 proportions while preserving a wider message area at TasselBot's default window size.

## Composition and interaction outline

- **Sidebar:** branded compact toolbar, search, custom teammate rows, archived section, and workspace destinations. Rows use existing runtime teammate data and do not invent message previews or activity.
- **Conversation canvas:** one persistent transcript and composer. The title control opens a popover containing the existing conversation directory and pagination actions; selection, rename, archive and loading/error states remain backed by current runtime operations.
- **Context inspector:** an optional right panel for the selected teammate's existing profile/settings experience. Opening it does not reset conversation selection, transcript pagination, or composer draft.
- **Reusable native components:** sidebar toolbar/button, roster row, avatar container, menu trigger, conversation selector row, inspector header/section, message row and composer surface. Use semantic token roles for resting, hover, selected, keyboard-focused and disabled states.

## Palette and accessibility constraints

Keep the approved Grok-derived light and dark neutral surfaces, avatar colors, restrained blue interaction accent and Apple system typography. Use the existing design tokens for these values and extend their semantic roles only where the composition requires a distinct state. Keep system keyboard focus, full keyboard navigation, accessible names/values, VoiceOver ordering, and Reduce Motion behavior. No animated status or activity will be shown unless the runtime supplies it.

## Measurement uncertainty

The two screenshot bounds and pane boundaries are approximate pixel measurements. The visible screenshots may have been scaled before delivery. The 1120 × 740 pt native window is the existing application target, not a measurement from Grok. Final capture comparison should use the packaged app at matching logical bounds and record the actual window size.

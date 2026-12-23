# Native design tokens

## Architecture

The founder-approved specification is implemented in `desktop/macos/Sources/TasselBotDesktop/DesignTokens.swift`. It remains a small presentation-only layer with typed namespaces for color, typography, spacing, geometry, borders, icon sizing, layout and motion. Views request semantic roles such as `Surface.sidebar` or `Foreground.secondary`; the hex values live in the token file.

Appearance-aware surfaces follow the measured Light/Dark neutral values. Text uses semantic system colors; selected sidebar text has its own appearance-aware high-contrast token because SwiftUI's list selection foreground remained white on a light neutral selection fill. Avatar hues are mapped deterministically from existing SF Symbols and do not create persisted identity state. No state store or product behavior lives in the design layer.

## Mission 04.5B implementation

| Token group | Implemented roles | Applied to |
|---|---|---|
| Surface | canvas, sidebar, message, selection, grouped control, disabled | Window, navigation sidebar, conversation list, composer, user message |
| Foreground | primary, secondary, tertiary, selected | Sidebar rows and shared status/empty/error text |
| Border | separator, control outline | Pane separators and composer outline |
| Interaction | measured blue focus, neutral primary action and foreground | Semantic focus/primary-action roles; no blue navigation fill |
| Identity | measured ten-color avatar palette and contrast-aware glyph color | Existing teammate avatar symbols |
| Typography | system window/pane/teammate/message/metadata/code roles | Shell headings, rows, statuses and message metadata |
| Geometry | 4-point spacing scale, compact radii and native icon sizes | Window shell and conversation split |
| Layout | 1120 × 740 default, 760 × 520 minimum; sidebar 190/232/300; conversation list 155/190/220; reading width 760 points | Main window, top-level sidebar and conversation list |
| Motion | standard and reduced duration values | Latest-message scrolling continues to honor Reduce Motion |

The token palette and avatar mapping are presentation-only. Existing system controls retain their own focus, disabled and keyboard behavior.

## Color tokens

The proposed color values and their evidence are in [color-palette.md](color-palette.md). The semantic groups are:

- **Surfaces:** canvas, sidebar, message, selected row, grouped control, disabled control.
- **Foreground:** primary, secondary, tertiary and inverse text, preferably mapped to system semantic colors.
- **Borders:** subtle pane separator, input outline and selected/focused outline.
- **Interaction:** one restrained blue focus/selection accent; semantic success, warning and failure colors paired with text/icons.
- **Identity:** the measured Grok-inspired ten-hue set only as a reference for the existing avatar choice. Preserve TasselBot's own SF Symbol avatar system and identity.

## Typography tokens

Use Apple system text styles so labels resize with accessibility text settings. The exact face in the screenshots is unknown and should not be copied or introduced as a new font dependency.

| Role | Proposed native style | Weight and use |
|---|---|---|
| Window/experience heading | `.title2` | Semibold, available for a prominent window-level title |
| Pane or teammate title | `.headline` | Semibold/medium, used for shell and teammate headings |
| Conversation message | `.body` | Regular, most prominent repeated text |
| Conversation/list title | `.body` | Medium, truncate only when the surrounding layout requires it |
| Preview/status/metadata | `.caption` or `.caption2` | Regular, secondary semantic color, never the only status cue |
| Code | `.system(.body, design: .monospaced)` | Regular, selectable and horizontally scrollable where needed |
| Small control label | Native control style | Keep intrinsic system sizing and focus behavior |

Avoid making general message text smaller to fit wide windows; control line length and pane width instead. Test long teammate names, large text settings and reduced window width.

## Spacing and layout scale

A 4-point base is proposed for native layout. The values are implementation targets in points, not measurements recovered from the screenshots.

| Token | Proposed points | Typical use |
|---|---:|---|
| `space.1` | 4 | Icon/label micro-gap |
| `space.2` | 8 | Compact row and control padding |
| `space.3` | 12 | Existing `DesktopLayout.gap`; related control spacing |
| `space.4` | 16 | Standard internal grouping |
| `space.6` | 24 | Existing `DesktopLayout.inset`; pane margins |
| `space.8` | 32 | Major section separation |
| `space.12` | 48 | Sparse empty-state or sheet layout only |

Keep the current native split-view ownership and resizable panes. The current named constraints are a teammate sidebar of 190/232/300 points, a conversation list of 155/190/220 points, a 320-point transcript minimum, a 760-point reading maximum, a 1120 × 740 default window and a 760 × 520 content minimum. These are layout choices, not measurements recovered from the reference images.

## Geometry and borders

The reference uses larger radii in mobile sheets and promotional cards. For TasselBot, use tighter macOS geometry as a proposed adaptation:

| Token | Proposed value | Use |
|---|---:|---|
| `radius.control` | Native/default | Buttons, fields, menus and tab controls |
| `radius.inline` | 6 points | Small code/inline surfaces |
| `radius.surface` | 10 points | Message and grouped content surfaces; aligns with current `DesktopLayout.corner` |
| `radius.sheet` | 14 points | Custom sheet content only, while retaining native sheet chrome |
| `border.hairline` | 0.5–1 point | Pane separators and low-emphasis outlines |
| `border.focus` | 2 points or native focus ring | Keyboard focus with sufficient contrast |

Prefer a separator or subtle fill over enclosing every section in a card. Avoid nesting rounded surfaces and avoid pill styling unless a native control provides it.

## Iconography

Continue using SF Symbols already present in the application (`bubble`, `archivebox`, `flag`, `gearshape`, `checkmark.circle`, and related symbols). Use consistent symbol weight and 16–20 point visual size for ordinary controls, with larger symbols only for empty states. Keep text labels for primary actions and meaningful accessibility labels for icon-only controls. Do not draw or import the Grok Bot face.

## Interaction states

| State | Proposed treatment |
|---|---|
| Resting | Native control surface; neutral, quiet separators |
| Hover | Native macOS hover feedback or a subtle semantic surface shift; no animation dependent on pointer presence |
| Selected | Neutral selected-row fill plus an appearance-aware selected foreground and native selection/accessibility state; do not rely on blue alone |
| Keyboard focus | Native keyboard focus ring, supported by the measured blue accent where custom focus treatment is required |
| Disabled | Native disabled behavior with readable label and retained semantic state; do not communicate only through opacity |
| Loading | Existing `ProgressView` and plain status copy; do not fabricate activity |
| Error | Existing issue banner with symbol, readable message and recovery action |
| Approval/status | Existing runtime state, plain-language label and icon; color is supplemental |

## Motion tokens

No custom movement is needed for the design foundation. Prefer native control transitions and short, low-distance transitions for changes in pane content. Read `accessibilityReduceMotion`; remove or shorten nonessential movement and keep state changes immediate and clear. Do not animate continuously or use decorative gradients, glows or parallax.

## Accessibility requirements

- Maintain WCAG AA text contrast for normal-size text and 3:1 contrast for non-text focus/state indicators; the proposed sample ratios are recorded in [color-palette.md](color-palette.md).
- Respect macOS Light/Dark appearance, Increase Contrast, Reduce Motion and text-size settings.
- Preserve native keyboard order, first responder behavior, shortcuts, focus rings and scroll affordances.
- Use VoiceOver names, roles, values and announcements for status changes; pair color with text or shape.
- Support window resizing without clipping essential controls; use truncation and scrolling intentionally and preserve transcript reading width.
- Keep the design layer presentation-only. It must not infer runtime status, objective progress, approval or capability availability.

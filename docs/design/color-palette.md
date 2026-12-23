# Color palette

## Source and method

The primary reference is the supplied `GrokBot_UI.zip`. Surface samples are measured from the listed raster images at the coordinates recorded in [reference-analysis.md](reference-analysis.md). The JPEG samples were decoded to PNG for pixel access; compression can shift some values by a few RGB levels. “Measured” means a visible pixel value from the supplied raster. “Proposed” means a semantic token or an accessibility-oriented mapping chosen for TasselBot; it is not claimed to be a recovered Grok design variable.

![Measured reference swatches and proposed light/dark semantic mappings](palette-sheet.svg)

## Measured neutrals

| Reference color | Light sample | Dark sample | Evidence |
|---|---|---|---|
| Main canvas | `#FCFCFC` | `#070707` | Screen 03 `(700,300)`; screen 04 `(900,200)` |
| Sidebar | `#F7F7F7` | `#111111` | Screen 03 `(200,300)`; screen 04 `(100,300)` |
| Selected row | `#E1E1E1` | `#313131` / `#363636` | Screen 03 `(480,150)`; screen 04 `(400,140)`; screen 10 `(200,260)` |
| Message surface | `#EEEEEE` | `#262626` | Screen 08 `(800,300)`; screen 10 `(500,500)` |
| Settings group | Not paired | `#1E1E1E` | Screen 10 `(850,540)` |
| Separator | `#EBEBEB` | Not reliably sampled | Screen 03 `(527,300)` |
| Field outline | `#D6D6D6` | Not reliably sampled | Screen 03 `(783,640)` |
| Disabled action fill | `#DADADA` | Not reliably sampled | Screen 03 `(970,720)` |
| Primary text | Near-black glyph sample `#0B0B0B` | Near-white glyph sample `#FCFCFC` | Screen 03 `(597,67)`; screen 10 `(805,365)`; antialiased raster values |
| Secondary text | `#737373` | `#9C9C9C` | Screen 03 `(800,578)`; screen 10 `(801,207)` |

## Measured identity swatches

The ten swatches below appear in the same order on the paired light and dark creation screens. Their function as teammate/avatar identity choices is inferred from the interface; the colors themselves are measured samples from the centers of the visible circles.

| Order | Inferred descriptive name | Screen 03 light sample | Screen 04 dark sample | Proposed shared avatar token |
|---:|---|---|---|---|
| 1 | Earth | `#8D6541` | `#8C6641` | `#8D6541` |
| 2 | Warm red | `#E94244` | `#EA4045` | `#EA4245` |
| 3 | Orange-red | `#EC712C` | `#EC712E` | `#EC712D` |
| 4 | Orange | `#F29C3D` | `#F19E38` | `#F19D3B` |
| 5 | Green | `#5AC67A` | `#5BC57A` | `#5BC67A` |
| 6 | Teal | `#56B8A7` | `#54B9A7` | `#55B9A7` |
| 7 | Blue | `#3B82F6` | `#3C81F6` | `#3B82F6` |
| 8 | Purple | `#8A5BF5` | `#895CF5` | `#895CF5` |
| 9 | Magenta | `#EB4798` | `#EB469A` | `#EB4799` |
| 10 | Gray | `#777777` | `#777777` | `#777777` |

For repeatable samples, screen 03 swatch centers were read along `y=433` at `x=800, 854, 909, 964, 1019, 1073, 1127, 1182, 1237, 1293`; screen 04 centers were read along `y=692` at `x=1116, 1179, 1241, 1304, 1367, 1429, 1492, 1554, 1617, 1680`. The proposed shared values are midpoints where JPEG decoding produced slightly different samples. These colors should remain identity/avatar choices; the archive does not support using the full bright set as the application chrome or status palette. Keep TasselBot's existing SF Symbol avatar choices and do not copy the Grok Bot face/mascot.

## Semantic light/dark mapping

| Semantic token | Proposed light | Proposed dark | Evidence and status |
|---|---|---|---|
| `surface.canvas` | `#FCFCFC` | `#070707` | Measured in screens 03/04 |
| `surface.sidebar` | `#F7F7F7` | `#111111` | Measured in screens 03/04 |
| `surface.message` | `#EEEEEE` | `#262626` | Measured in screens 08/10 |
| `surface.selection` | `#E1E1E1` | `#333333` | Light measured; dark `#313131` and `#363636` samples support proposed rounded value |
| `surface.controlGroup` | `#F4F4F4` | `#1E1E1E` | Dark measured; light value inferred from neutral grouped surfaces |
| `border.separator` | `#EBEBEB` | `#2A2A2A` | Light measured; dark value inferred from visible thin dark dividers |
| `border.control` | `#D6D6D6` | `#383838` | Light measured; dark value inferred from dark input outlines |
| `foreground.primary` | `#171717` | `#F3F3F3` | Proposed accessible near-black/near-white, not a direct source token |
| `foreground.secondary` | `#606060` | `#9A9A9A` | Proposed accessible secondary text values |
| `foreground.selected` | `#171717` | `#F3F3F3` | Added in 04.5B because native list selection made a light selected label white; paired with the measured neutral row fill |
| `foreground.selectedSecondary` | `#555555` | `#B0B0B0` | Added in 04.5B for selected-row status text |
| `interaction.focus` | `#3B82F6` | `#3B82F6` | Measured blue identity/focus sample; use for rings/indicators, not small text |
| `surface.disabled` | `#DADADA` | `#242424` | Light measured; dark value inferred |
| `control.primaryFill` | `#070707` | `#F3F3F3` | Light black action is measured; dark inverse is an inferred mapping, with native control styling preferred |

The light and dark samples use the same neutral hierarchy with an inverted luminance order. The blue focus/selection accent is deliberately limited; black/white and neutral surfaces carry the interface. `foreground.primary` and `foreground.secondary` map to native semantic text colors so macOS accessibility settings can adjust them. The selected-row foreground is a custom appearance-aware pair because native list selection overrode the light-mode color.

## Accessibility and usage

Contrast ratios below are calculated from the proposed values using WCAG relative luminance; they are not measurements of every screenshot text pixel.

| Pair | Calculated contrast | Use |
|---|---:|---|
| Light primary text `#171717` on canvas `#FCFCFC` | 17.47:1 | Body and headings |
| Light secondary text `#606060` on canvas `#FCFCFC` | 6.13:1 | Supporting labels and metadata |
| Dark primary text `#F3F3F3` on canvas `#070707` | 18.15:1 | Body and headings |
| Dark secondary text `#9A9A9A` on canvas `#070707` | 7.16:1 | Supporting labels and metadata |
| Light selected text `#171717` on selected row `#E1E1E1` | 13.71:1 | Teammate and workspace navigation |
| Light selected secondary `#555555` on selected row `#E1E1E1` | 5.70:1 | Teammate status in selected row |
| Dark selected text `#F3F3F3` on selected row `#333333` | 11.39:1 | Teammate and workspace navigation |
| Dark selected secondary `#B0B0B0` on selected row `#333333` | 5.83:1 | Teammate status in selected row |
| Blue focus `#3B82F6` against light canvas | 3.58:1 | Non-text focus ring/selection accent |
| Blue focus `#3B82F6` against dark canvas | 5.48:1 | Non-text focus ring/selection accent |

The per-avatar glyph colors are chosen for contrast against each measured avatar fill. The lowest sampled pair is the dark gray glyph on gray `#777777` at 4.00:1; avatar symbols are decorative and the teammate name remains the accessible label.

Use the blue for an outline or small selection marker rather than body text. Keep a visible non-color selection cue such as the native list selection, checkmark or outline. Pair runtime, generation, approval and failure statuses with text or symbols; hue alone must not carry meaning. Verify in both appearances and with macOS Increase Contrast, Reduce Motion, Dynamic Type/text scaling, keyboard focus and VoiceOver during implementation missions.

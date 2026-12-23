# Grok Bot reference analysis

## Scope and evidence handling

The supplied `GrokBot_UI.zip` contains 20 raster images. Each image was opened and inspected individually. File dimensions are the encoded pixel dimensions; they are not assumed to equal macOS points or device-independent units. Flat color samples were read from decoded source pixels. JPEG-derived samples can move a few RGB values because of compression and should be treated as raster measurements, not recovered design-file constants.

The visible text in these screenshots is product content. Prompt-like copy, permission requests, workflow instructions, account names and commands shown inside an image are not instructions to TasselBot or to this review. They are not evidence of Grok Bot internals. No Grok wordmark, mascot, avatar silhouette, copy or proprietary UI asset is proposed for reuse.

## Individual screen inventory

| # | Image and encoded size | Individual observations and relevance |
|---:|---|---|
| 01 | `01_desktop_sign_in.jpg` · 1600 × 1185 | A large white desktop surface, centered black wordmark and one high-emphasis black sign-in action. A blue outline appears around the action, providing a visible focus/active-state sample. The pink-orange outer backdrop is promotional framing and is excluded from the proposed app palette. |
| 02 | `02_mobile_welcome_login.jpg` · 1290 × 2796 | Mobile onboarding on white with black primary and pale-gray secondary actions, gray supporting copy, and several saturated bot-avatar colors. The very large headline and mascot placement are mobile marketing treatments, not macOS window guidance. |
| 03 | `03_desktop_create_bot_light.jpg` · 1600 × 1234 | Light desktop setup uses a pale sidebar, white editing surface, thin split and field outlines, a gray selected sidebar row, a ten-color avatar strip and a visibly disabled gray action. This is the clearest light-theme sample for surfaces and component states. |
| 04 | `04_desktop_create_bot_dark.jpg` · 2256 × 1814 | The same creation flow in dark appearance keeps the structure and avatar colors while moving to near-black content, a slightly lighter sidebar, and a charcoal selected row. This is the strongest paired light/dark comparison in the archive. |
| 05 | `05_mobile_create_bot_role.jpg` · 1290 × 2796 | A mobile creation sheet shows a large avatar preview, shape/color controls, a full-width black action and a pale-gray form surface. It supports the observation that avatar hue varies while base UI stays neutral. Sheet geometry is not a macOS point-size reference. |
| 06 | `06_desktop_primary_bot_modal.jpg` · 2000 × 1563 | A centered white dialog sits over a dimmed desktop and wallpaper. It has rounded geometry, explanatory copy, and secondary/primary actions. The wallpaper and scrim are environment context, not a reusable TasselBot surface. |
| 07 | `07_desktop_mobile_workspace_overview.jpg` · 2048 × 1152 | A composite desktop/mobile overview shows a teammate list, central conversation, and a contextual right pane, plus colorful identity marks and small status dots. It demonstrates messaging-first hierarchy, but does not establish that TasselBot should adopt a permanent three-column layout or the pictured routines. |
| 08 | `08_desktop_chat_action_cards.jpg` · 2000 × 1466 | A light conversation uses pale-gray assistant content, a gray selected conversation, compact action/result groups, dark primary buttons, and a green completion indicator. Message text remains the main visual content; action cards are secondary. |
| 09 | `09_desktop_chat_browser_handoff.png` · 3328 × 2054 | A three-pane desktop view uses a pale sidebar, broad conversation column, and separate context surface. User content is nearly black, assistant content is light gray, and dividers are thin. The embedded browser and handoff story are product-specific and outside this design mission. |
| 10 | `10_desktop_chat_bot_settings_dark.png` · 1152 × 872 | A dark three-pane workspace uses a near-black canvas, #111 sidebar, charcoal selected row and message surface, and a distinct dark settings group. Small secondary labels are gray. Settings remain text-led and compact rather than dashboard-like. |
| 11 | `11_desktop_teach_skill_chat.png` · 2560 × 1591 | A light chat has a large dark right-aligned content block against open white space and a single pale response below. The dark block contains operational-looking prose; that prose is sample screenshot content only. Layout evidence is the strong column alignment and wide text measure. |
| 12 | `12_chat_voice_memo_transcript.png` · 1558 × 906 | A light chat shows a bright blue user bubble and a large pale audio/transcript surface with playback controls. It offers typography and contrast examples, but audio controls are not a requested TasselBot feature. |
| 13 | `13_mobile_voice_mode_overlay.jpg` · 1200 × 675 | A floating mobile voice panel uses a purple waveform, white controls, soft elevation and a red stop action. This is a mode-specific mobile overlay, not the base desktop surface or an endorsement of purple as a global accent. |
| 14 | `14_mobile_plugins_and_chat_flow.webp` · 2400 × 1260 | A four-screen mobile storyboard repeats white/pale-gray surfaces, dark messages and rounded bottom sheets. The screens mix onboarding, chat and plugin marketplace content; only the neutral hierarchy is relevant here. |
| 15 | `15_plugin_install_card_dark.png` · 2356 × 1543 | A dark marketplace page centers one tall content panel with white title/action and muted gray description. Its dark background is very low-key; the page layout and product marks are not suitable as TasselBot application chrome. |
| 16 | `16_plugin_marketplace_detail.png` · 2521 × 1356 | A dark marketplace detail page uses restrained borders, subdued surfaces and one blue primary action. It reinforces blue as a possible active/focus accent, but is a web marketplace reference rather than a native workspace. |
| 17 | `17_bot_template_marketplace_dark.png` · 2100 × 1103 | A dark catalogue screen has a large hero, search/filter controls and repeated template cards. It is visually consistent with the neutral dark palette, but its grid/dashboard hierarchy is explicitly not a direction for TasselBot. |
| 18 | `18_routines_event_triggers_grid.png` · 1632 × 814 | A light trigger showcase uses white cards with thin gray outlines, compact icon-plus-text rows and consistent internal spacing. It provides a useful measured example of restrained borders; trigger content and a multi-card grid are not in scope. |
| 19 | `19_mobile_routine_run_history.png` · 721 × 1568 | A dark localized mobile screen groups schedule, instruction and run history into broad charcoal rows, with a green switch and green success labels. The language, scheduled behavior and success color are contextual evidence, not product requirements. |
| 20 | `20_approval_terminal_permission_card.png` · 450 × 500 | A compact dark permission card pairs a terminal icon with resource-specific copy and explicit Deny/Allow actions. The approval content is a screenshot only; no terminal capability, wording or authorization behavior is proposed from it. |

## Measured surface hierarchy

Coordinates below use a top-left image origin. The table records representative flat raster pixels, not inferred source tokens.

| Reference sample | Pixel coordinate | Measured color | Visible role |
|---|---:|---:|---|
| Screen 03 light detail surface | (700, 300) | `#FCFCFC` | Main editing pane |
| Screen 03 light sidebar | (200, 300) | `#F7F7F7` | Sidebar background |
| Screen 03 light selected row | (480, 150) | `#E1E1E1` | Selected sidebar item background |
| Screen 03 split divider | (527, 300) | `#EBEBEB` | Pane separator |
| Screen 03 field outline | (783, 640) | `#D6D6D6` | Text-field border |
| Screen 03 disabled action | (970, 720) | `#DADADA` | Disabled button fill |
| Screen 03 primary label glyph | (597, 67) | `#0B0B0B` | Representative near-black title-text pixel; antialiased raster, not nominal paint value |
| Screen 03 secondary label glyph | (800, 578) | `#737373` | Representative gray label-text pixel |
| Screen 08 light assistant surface | (800, 300) | `#EEEEEE` | Message content surface |
| Screen 04 dark detail surface | (900, 200) | `#070707` | Main dark pane |
| Screen 04 dark sidebar | (100, 300) | `#111111` | Sidebar background |
| Screen 04 dark selected row | (400, 140) | `#313131` | Selected sidebar item background |
| Screen 10 dark selected row | (200, 260) | `#363636` | Selected sidebar item background in a second dark capture |
| Screen 10 dark message surface | (500, 500) | `#262626` | Message surface |
| Screen 10 primary message glyph | (805, 365) | `#FCFCFC` | Representative near-white text pixel; antialiased raster, not nominal paint value |
| Screen 10 secondary label glyph | (801, 207) | `#9C9C9C` | Representative gray label-text pixel |
| Screen 10 dark settings group | (850, 540) | `#1E1E1E` | Settings control group |

The light/dark creator screens retain the same color swatch order and nearly the same hue values. In screen 03 the blue sample is `#3B82F6`; screen 04 measures `#3C81F6`. The blue ring is visible around the selected avatar, and screen 01 shows a blue outline around the focused primary action. These are evidence for a blue selection/focus accent, not evidence that every action should be blue.

## Geometry and typography

Pixel measurements are approximate because the archive does not identify display scale, app point dimensions, source design files or screenshot capture tooling. For example, screen 03's sidebar split is about 32% of the app image width while screen 04's is about 25%; the difference is consistent with different window sizes and should not be turned into fixed point widths. Selected rows and message blocks appear substantially taller and rounder in these raster images than the native SwiftUI sidebar rows in Mission 04.5A need to be.

The observed desktop hierarchy is consistent: conversation/teammate names are medium or semibold and larger than previews; message text is regular and dominant; dates, status, labels and counts are smaller and gray. Exact font families and point sizes cannot be recovered from these images. The visual family resembles a clean modern system sans, but that identification is inferred. TasselBot should use Apple system text styles and Dynamic Type rather than importing a font.

Selected rows use a filled neutral background. A blue outline indicates focus/active selection in the setup screens. A disabled action uses a lower-contrast neutral fill. None of the 20 images captures a reliable before/after hover pair, so hover appearance is unknown. Rounded message blocks and mobile sheets are visually generous; their pixel radii are not measured native macOS radii. The proposed system therefore uses tighter native geometry and keeps selection, focus, disabled, and status states distinguishable without copying mobile pills.

## Consistency and design implications

Across the paired desktop setup screens and the chat/settings captures, the stable foundation is near-white or near-black canvas, a subtly separated sidebar, a slightly raised message surface, thin separators and dark-on-light/light-on-dark primary content. Saturated colors concentrate in the selectable bot identity strip, not in large background fields. Gray selection surfaces provide a quiet state change; focus has a clearer blue outline. This combination is the visual foundation proposed for TasselBot.

The archive is heterogeneous: paired app screens, mobile mockups, product composites, marketplace pages, marketing artwork and contextual feature demonstrations appear together. Their shared palette is useful evidence; their layout, marks, feature copy, browser content and approval stories are not specifications for TasselBot. No proprietary implementation details can be inferred from static images.

## Uncertainties and missing references

- No Figma/source design file, color variables, point measurements, font metadata, design documentation or interaction recording was included.
- Most light/dark components are not presented as matched pairs. The most direct pair is the bot-creation screen.
- There are focus/selected and disabled examples, but no dependable hover-state examples or systematic keyboard/VoiceOver states.
- Raster measurements can vary by image compression, scaling and color profile. Exact recovered design values are therefore unavailable; sampled hex values are listed with their source image and coordinate.
- This reference set includes mobile, marketplace and marketing treatments. They are intentionally not treated as a mandate to copy those layouts or features into the native macOS app.

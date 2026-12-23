# Native component inventory

This inventory is based on `main` at `1dff6ad` (merged PR #10) and records Mission 04.5B presentation work. The application remains a macOS SwiftUI executable using system controls and a Rust-backed authenticated IPC client. No product behavior changed in 04.5B.

## Existing structure

| Current component/file | Responsibility today | Design direction for Missions 04.5B–E |
|---|---|---|
| `TasselBotApp.swift` — `TasselBotApp`, `MainWindow` | Creates the native window, sets initial/minimum size, observes color scheme and Reduce Motion for verification, owns AppKit lifecycle hooks. | **04.5B:** window size now comes from `DesignTokens.Layout`; lifecycle and verification hooks remain unchanged. |
| `ContentView.swift` — `ContentView` | Owns the top-level `NavigationSplitView`, teammate/archive list, Activity/Settings destinations, new-teammate sheet, runtime connection status and refresh control. | **04.5B:** retained navigation/data ownership and applied compact token-based sidebar, selected rows, top header, footer and neutral surfaces. |
| `ContentView.swift` — `DesktopLayout` | Compatibility aliases for inset, gap, corner and reading width. | **04.5B:** values now resolve through named token roles. |
| `ContentView.swift` — `EmptyPane`, `IssueBanner` | Reused empty, error and retry states for the native workspace. | **04.5B:** retained text/retry behavior and applied shared spacing, typography and control-group surface. |
| `ConversationView.swift` — `TeammateWorkspace` | Owns teammate header, conversation list, selection, rename/archive, create actions and conversation split. | **04.5B:** retained `HSplitView` and behavior; applied sidebar/canvas surfaces, neutral selected conversation row, compact separators and avatar palette. |
| `ConversationView.swift` — `ConversationView` | Owns transcript loading, message lifecycle presentation, scroll behavior, composer, send/stop/retry controls and objective entry. | **04.5B:** applied separator, composer, user-message and metadata styles while preserving behavior. Detailed transcript and Markdown styling remains for 04.5C. |
| `MarkdownDocument.swift`, `MarkdownReply.swift` | Parse and render message blocks, fenced code, lists and tables; provide code-copy and table accessibility. | Retain the native parser and renderer. Refine block spacing, code/table surfaces and text styles through tokens; avoid a web renderer or dependency. |
| `TeammateEditor.swift` — `TeammateEditor` | Native grouped `Form` sheet for teammate identity, role, instructions, marker permission and model override. | Retain the `Form`, keyboard-default save and secure/runtime boundaries. Refine section spacing and form width only after testing small windows and large text. |
| `ProviderSettings.swift` — `ProviderSettingsView` and editors | Native provider inventory, connection state, search, credentials, discovery, model routing, fallbacks and provider-specific sheets. | Retain the existing native tabs, forms and controls. Refine search/list hierarchy and status readability; do not imply unsupported routes are operational. |
| `ActivityView.swift` — `ActivityView`, `RunDetail`, `MarkerObjectiveEditor` | Native objective list/detail, approval states, evidence/artifacts, event history and pause/resume/cancel controls. | Retain the runtime-derived list/detail structure. Use consistent section headings and state treatments without adding fabricated progress or new activity types. |
| `WorkspaceRecords.swift`, `ConversationSnapshots.swift`, `RuntimeClient.swift` | Typed app records, runtime snapshots, IPC coordination and presentation state inputs. | Keep unchanged. The design layer must consume current view state and must not own persisted values or infer authority. |

## Existing strengths to preserve

- Native `NavigationSplitView`, `HSplitView`, `List`, `Form`, `TabView`, system buttons, menus and system SF Symbols.
- Separate teammate, conversation, Activity and Settings experiences with a resizable window.
- Explicit accessibility labels, keyboard shortcuts, focus state, selectable message text and status/recovery controls.
- Message rendering is already native SwiftUI, including Markdown lists, tables and code.
- Light/dark adaptation already uses system semantic styles in places (`.bar`, `.secondary`, `.quaternary`).

## Remaining gaps outside Mission 04.5B

- Spacing, font weights, surfaces and corner values remain inline in provider settings, activity, teammate editor and parts of the transcript.
- Some feature panes combine custom spacing with native semantic colors; their migration is deferred to later phases.
- Message and settings sections do not yet share explicit roles for surface, border, selection, disabled state, or emphasis.
- Hover styling is not expressed as a shared state pattern. No hover reference is supplied, so use native control behavior unless a later review demonstrates a need.
- A visible selected row and a keyboard focus ring should remain separate concepts. The selected background should not replace the native focus indication.

## Retain, refine and replace

**Retain** every current product component and its runtime behavior. **Refine** presentation through shared semantic tokens and reusable native row/surface styles. Mission 04.5B makes no changes to runtime source, IPC, persistence, credentials, authorization or provider behavior. No component needs a wholesale rewrite based on the supplied images.

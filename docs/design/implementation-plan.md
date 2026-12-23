# Mission 04.5B–04.5E implementation plan

## Approval and scope

The founder approved Mission 04.5A's Grok Bot-derived neutral surfaces, measured avatar palette, semantic token direction and phased plan. Mission 04.5B is complete on `codex/04.5-native-design-system`. The work is limited to native SwiftUI presentation and application shell structure; it adds no dependencies and changes no Rust source, IPC contract, persistence or authorization behavior.

## 04.5B — Native application shell (complete)

**Implemented:** a centralized `DesignTokens` layer for appearance-aware surfaces, foreground roles, borders, restrained focus blue, avatar colors, typography, spacing, radii, icon sizing, window/pane layout and motion. Applied the tokens to the native window, top-level sidebar and navigation rows, runtime footer, empty/error surfaces, teammate and conversation headers, conversation list and composer/message surfaces.

**Preserved:** `NavigationSplitView`, `HSplitView`, existing routes, runtime refresh, teammate creation/editing, conversation selection, keyboard shortcuts and existing destination behavior. The selected sidebar row uses a neutral fill and explicit appearance-aware foreground for legibility.

**Reviewed:** packaged app in Light and Dark appearance; teammate and conversation state survived a packaged-app restart; Activity and Settings destinations opened. The OS appearance was returned to its original Dark setting. The two actual packaged-app screenshots are attached in the review conversation. The system screenshot export command could not save from the display, so the captures are not stored as repository files.

## 04.5C — Conversation and teammate presentation

Refine the transcript, message lifecycle, Markdown/code surfaces, composer and teammate editor with the approved tokens. Keep the native parser, renderer, structured content, stream and cancellation behavior, all permissions and runtime state ownership.

Review streamed and long responses, structured Markdown, code copy, cancellation, retries, errors, archived conversations, loading states, small windows, larger text, keyboard navigation, VoiceOver and Reduce Motion. Do not add execution or content types.

## 04.5D — Activity and provider settings presentation

Apply the semantic token roles to the existing Activity and provider settings experiences. Preserve provider availability claims, model routing and credential boundaries, runtime-derived objective state, approvals and control semantics.

Review unavailable, disconnected, authentication-required, approval and failure states in both appearances. Keep status visible in text and icons as well as color.

## 04.5E — Accessibility and release polish

Run the full packaged-app review across both appearances, keyboard-only and VoiceOver use, increased contrast, Reduce Motion, window resizing and runtime/provider failure states. Capture final repository-backed screenshots and acceptance evidence. Measure startup and rendering before making performance claims. No additional feature behavior is in scope.

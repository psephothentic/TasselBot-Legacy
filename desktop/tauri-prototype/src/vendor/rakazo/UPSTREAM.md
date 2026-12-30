# Rakazo frontend source

Selected frontend source from Rakazo is vendored under Apache License 2.0. Each vendored TypeScript, TSX, and CSS file names the pinned revision and points to this file. Files with a second `Modified for TasselBot` header contain local compatibility changes.

- Upstream repository: <https://github.com/elie222/rakazo>
- Pinned revision: `bc27b42d7e90795f964dedb69f84bbfe762c6af0`
- Revision resolved from upstream `main`: 2026-12-22
- License and preserved upstream notices: [LICENSE](./LICENSE), [NOTICE](./NOTICE)

## Source adopted

The vendor directory contains source from Rakazo's `packages/ui-web`, `packages/chat-ui`, `packages/ui-tokens`, `packages/core`, and `packages/contracts` packages. The UI uses these source implementations directly:

- `BotAvatar` and `BotShapePreview`, with Rakazo's shape paths, coordinated eye geometry, identity-stable phases, gaze, blink and idle motion, working-state animation, visibility scheduling, and reduced-motion behavior.
- The Base UI wrappers for sidebar, menu, dialog, fields, buttons, text areas, popovers, tooltips, tabs, checkboxes, and related interaction primitives.
- `ChatMarkdown` and its GFM table, streamed-fence, code-copy, KaTeX, and safe Mermaid rendering paths.
- The associated core geometry, contracts, token helpers, and layout utilities needed by those source components.

TasselBot keeps its approved Grok-derived neutral surface tokens. The local token adapter maps Rakazo semantic names into TasselBot's light and dark palette. Avatar appearance maps the Rust-persisted avatar IDs to Rakazo shape indices without adding a second profile store.

## Local adaptations

Adaptations are limited to the desktop boundary and are documented in the affected source headers. They include Vite-compatible package aliases and relative imports, a smaller compatibility type for message blocks, a token mapping for TasselBot's palette, separating the avatar stylesheet, and replacing browser-specific copy transport with the WebKit clipboard API plus a user-visible selection fallback.

The full Rakazo application pages are not transplanted. Its `apps/web/src/pages/shell/` orchestration expects Rakazo's own account, space, server RPC/query, meeting, computer, and agent services. TasselBot uses Rakazo's source components while keeping navigation state, durable records, model settings, credentials, permissions, and runtime activity in the existing Rust runtime. The app-level adapters call named Tauri commands; the Rust host sends those operations through the authenticated `IpcClient`. No generic IPC passthrough or Rakazo backend is included.

The `contracts/index.ts`, `core/index.ts`, `ui-tokens/index.ts`, `ui-tokens/tokens.css`, and `ui-web/index.ts` files provide compatibility exports. These adapters do not own teammate, conversation, provider, or objective state.

## Capability boundary

Teammate profiles, avatar IDs, conversations, ordered message pages, stream state, model routes, provider credentials, objectives, approval state, and runtime lifecycle continue to come from TasselBot's Rust contracts and authenticated commands. Rakazo UI that depends on unrelated services is not wired to a mock. Computer use, routines, and integrations remain labeled as unavailable because TasselBot has no corresponding runtime action engine or connectors.

## Dependencies and assets

The exact direct and transitive npm package versions and their license metadata are recorded in [the dependency and license inventory](../../../../../docs/verification/rakazo-dependency-licenses.md). A narrow npm override keeps every installed KaTeX consumer on the already-used `0.19.1` release because upstream transitive ranges otherwise retain an audited older copy. The inventory records the audit result and any package metadata that needed manual license-file inspection.

No Grok Bot image, logo, recording, or proprietary visual asset is copied into this directory. Avatar art is rendered from the vendored Rakazo source; the TasselBot app icon remains the existing project asset.

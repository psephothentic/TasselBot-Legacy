# Old Tassel avatar adoption

Source directory: `/Users/robin/Documents/antigravity/Project001` (read only during this worktree's implementation).

The source package metadata identifies `packages/core` and `packages/ui-web` as Apache-2.0. The corresponding root `LICENSE` and `NOTICE` are retained beside these files. The source directory had no Git metadata, so no commit SHA is claimed. SHA-256 values below identify the exact source files read before local import-path and motion-adapter changes:

| Original source | SHA-256 |
| --- | --- |
| `packages/core/src/avatars/tassel-avatar.ts` | `72025da8623c50a604d05b3a969e1b077f20aff229e269a18ab18b0ecbe6fe61` |
| `packages/ui-web/src/tassel-avatar.tsx` | `55d8969cce1601742ec90d4e0c0fe65bacfcdb02224ea370707ffdfaf948bad3` |
| `packages/ui-web/src/tassel-avatar.css` | `61a6a1ae571ac9693eaf36ab47036f279a472f6410fc775e68d39ed92aa16729` |

Local changes are limited to resolving source imports against the pinned Rakazo core and UI token files, adding a motion enable flag, and connecting the existing shared visibility/reduced-motion hook so visible roster avatars animate and offscreen avatars pause. The authored Tassel silhouettes, eye-center geometry, state expressions, timing, and keyframes remain source-derived. The adapter maps TasselBot's already-supported persisted avatar IDs to these shape IDs; it does not change the Rust protocol or stored records.

The app continues to use the Rakazo React shell primitives, sidebar, Markdown renderer, and typed UI components. This small avatar module is adopted from Old Tassel because its shape-aware face and state system is the compatible source implementation needed by TasselBot's existing profile contract.

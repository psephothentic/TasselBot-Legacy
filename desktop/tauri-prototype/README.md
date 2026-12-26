# TasselBot Tauri frontend prototype

Mission 04.6 prototype. It is isolated from the production Rust runtime and SwiftUI application. All teammate, conversation, and message content comes from `src/fixtures.ts`; submitted composer text remains in React memory and is discarded when the app closes. No model inference or runtime requests occur.

## Run

From this directory:

```sh
source ../../../scripts/activate.sh
export CARGO_TARGET_DIR="$TASSELBOT_WORKSPACE/builds/mission-04.6-tauri/cargo"
npm ci
npm run tauri -- dev
```

Run the local fixture and design-contract checks with:

```sh
npm test
```

Build the packaged macOS app with:

```sh
npm run tauri -- build --bundles app
```

The sidebar, roster, conversation, message, composer, inspector, dialogs, primitives, fixture reducer, and semantic styles are separate modules under `src/`. `src/fixtures.ts` is the only initial teammate/conversation content source. Submitted composer text exists only in the fixture reducer's in-memory state.

The footer's first-frame number is a process-start-to-next-`requestAnimationFrame` callback measurement, not a measurement of a composited or visibly presented macOS window. Use `docs/verification/mission-04.6b.md` for the current build and verification status.

The Rust host exposes one prototype-only startup timestamp command. The Tauri capability has no filesystem, shell, credential, or runtime permissions.

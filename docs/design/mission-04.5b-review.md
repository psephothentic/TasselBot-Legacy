# Mission 04.5B — Native application shell review

## Status

The Mission 04.5B source implementation is packaged and has been viewed through LaunchServices in both system appearances. The screenshots below show the exact current bundle at the same 1800 × 1144 pixel window capture size. This is ready for founder visual review; Mission 04.5C has not started and the branch has not been merged.

The dimensioned proposal based on GrokBot_UI images 07 and 10 is in [mission-04.5b-layout-proposal.md](mission-04.5b-layout-proposal.md). Its reference measurements are approximate screenshot pixels because the supplied images do not disclose device scale.

## Packaged screenshots

Both captures show the selected “Onboarding interview synthesis” conversation, the custom teammate roster, and a realistic local fixture response with an ordered list. The fixture also includes a Markdown table and fenced code earlier in the same conversation. The app reports “Runtime connected.”

![Current packaged TasselBot workspace in Light appearance](screenshots/mission-04.5b-light.jpg)

![Current packaged TasselBot workspace in Dark appearance](screenshots/mission-04.5b-dark.jpg)

## Implemented composition

- Replaced sidebar `List` navigation with a custom SwiftUI roster, search, teammate rows, focus and hover states, avatar containers, runtime footer, keyboard navigation, and reusable toolbar actions.
- Removed the permanent conversation directory column. The main workspace is a compact teammate/conversation toolbar and transcript canvas; the existing conversation directory opens from a native popover.
- Added an optional teammate context inspector using the existing profile, marker permission, and model override operations.
- Added reusable toolbar controls, action menus, and conversation selector rows. Selection, archive, create, rename, refresh, and pagination still use the existing IPC operations.
- Centralized the approved Grok-derived neutral colors, avatar palette, restrained interaction blue, system typography, spacing, radii, widths, and motion values in `DesignTokens.swift`.
- Preserved the Rust-owned durable state and execution boundary. No Rust, database, IPC, provider, or authorization source was changed for this visual implementation.

## Toolchain and build evidence

The Rust toolchain was present in the project workspace. The earlier `cargo: command not found` came from invoking the packager without the workspace activation script. `../scripts/activate.sh` sets `CARGO_HOME` and `RUSTUP_HOME` under `.toolchain/`, points `CARGO_TARGET_DIR` and Swift scratch paths to `builds/`, and prepends `.toolchain/cargo/bin` to `PATH`. No toolchain installation or global environment change was needed.

The package was built from commit `1dff6ad161c4ba0f4f0fecadaaef3fcdb5bf002a` plus the current uncommitted Mission 04.5B Swift working-tree changes. The runtime was rebuilt from that source. Fresh check logs are in the workspace’s `logs/mission-04.5b-rust/` directory; prior logs were left intact.

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`: passed.
- `cargo test --locked --workspace`: 98 passed, 0 failed (2 protocol, 85 runtime unit, 1 agent IPC, 10 process-level tests).
- `cargo build --locked --workspace`: passed.
- Swift debug build and all 10 Swift tests: passed using the project-local `builds/swift` scratch/cache paths.
- Current Swift release build and `scripts/package-macos.sh`: passed.
- Packaged `Info.plist` validation: passed.

SwiftPM emitted environment linker warnings for missing Command Line Tools library/framework search paths. These did not fail the release build.

## Bundle and runtime verification

- Bundle: `/Users/robin/Documents/Development/TasselBot/builds/mission-04.5b/TasselBot.app`
- Bundle identifier / executable: `com.tasselbot.desktop` / `TasselBotDesktop`
- Launch method: `open -n` with the exact bundle path, then CUA inspection targeted to that same path.
- A read-only process/executable-path audit confirmed the review process loaded `Contents/MacOS/TasselBotDesktop` from this bundle. Duplicate instances created during appearance capture were closed; the latest current-path review window remains open. Other pre-existing bundle copies were not used as evidence.
- Packaged runtime socket: `/private/tmp/tasselbot-045b-review/run/runtime.sock`, embedded in the bundle’s `TasselBotRuntimeSocketPath` key. No launch environment override was used; `RuntimeClient` selected the packaged endpoint.
- Matching packaged runtime health: protocol 1, database schema 3, runtime instance `3d104e65-1bd2-4a6c-b25f-8fdd7afceef6`.
- Desktop executable SHA-256: `314c4b826f2ff1263498dae7a2fa3f2c1a793d6b19040e4310a127d07617d103`; packaged runtime SHA-256: `32d64c7a1ac15851c678b0f97a75fb69bd354237a2dd809f9d4efd2e7fb11e9d`.
- CUA accessibility state showed the app’s “Runtime connected” status, three teammates, the selected conversation, rendered table/code content, and the existing message composer.

The private temporary SQLite fixture contains three fictional teammates, four conversations, and ten completed local fixture messages. `PRAGMA integrity_check` returned `ok`. No model attribution, provider credentials, objectives, or inferred progress were inserted. No inference was performed.

## Appearance restoration and remaining limits

The machine’s starting appearance was Dark. It was temporarily switched to Light for the second capture and restored to Dark afterward. No other system setting was changed.

The screenshots demonstrate the conversation-focused shell at one available window size. They do not establish visual acceptance; founder review is still required. The optional inspector and conversation switcher are present in the app but are not shown open in these two captures. No additional design changes were made after capture.

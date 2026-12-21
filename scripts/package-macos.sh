#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script must run on macOS; SwiftUI packaging is not available on this host." >&2
  exit 2
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
app_bundle="${TASSELBOT_APP_BUNDLE:-$repo_root/dist/TasselBot.app}"
rust_build_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
swift_args=(--package-path "$repo_root/desktop/macos" -c release)
if [[ -n "${TASSELBOT_SWIFT_BUILD_DIR:-}" ]]; then
  swift_args+=(--scratch-path "$TASSELBOT_SWIFT_BUILD_DIR"
    --cache-path "$TASSELBOT_SWIFT_BUILD_DIR/cache"
    --config-path "$TASSELBOT_SWIFT_BUILD_DIR/config"
    --security-path "$TASSELBOT_SWIFT_BUILD_DIR/security"
    --manifest-cache local)
fi

cargo build --locked --manifest-path "$repo_root/Cargo.toml" --release -p tasselbot-runtime -p tasselbot-cli
swift build "${swift_args[@]}"
swift_bin_dir="$(swift build "${swift_args[@]}" --show-bin-path)"

mkdir -p "$(dirname "$app_bundle")"
staged_bundle="$(mktemp -d "$(dirname "$app_bundle")/.TasselBot.app.XXXXXX")"
trap 'rm -rf -- "$staged_bundle"' EXIT
mkdir -p "$staged_bundle/Contents/MacOS" "$staged_bundle/Contents/Resources"
cp "$swift_bin_dir/TasselBotDesktop" "$staged_bundle/Contents/MacOS/TasselBotDesktop"
cp "$rust_build_dir/release/tasselbot-runtime" "$staged_bundle/Contents/MacOS/tasselbot-runtime"
cp "$rust_build_dir/release/tasselbotctl" "$staged_bundle/Contents/MacOS/tasselbotctl"
cat > "$staged_bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>TasselBotDesktop</string>
  <key>CFBundleIdentifier</key><string>com.tasselbot.desktop</string>
  <key>CFBundleName</key><string>TasselBot</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
# Store the endpoint only. RuntimeClient reads the private token beside the socket.
if [[ "${TASSELBOT_SOCKET_PATH:-}" == /* ]]; then
  plutil -insert TasselBotRuntimeSocketPath -string "$TASSELBOT_SOCKET_PATH" "$staged_bundle/Contents/Info.plist"
fi

plutil -lint "$staged_bundle/Contents/Info.plist"
if [[ -L "$app_bundle" ]] || { [[ -e "$app_bundle" ]] &&
  [[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app_bundle/Contents/Info.plist" 2>/dev/null)" != "com.tasselbot.desktop" ]]; }; then
  echo "Refusing to replace an unrelated bundle at $app_bundle" >&2
  exit 1
fi
if [[ -d "$app_bundle" ]]; then
  rm -rf -- "$app_bundle"
fi
mv -- "$staged_bundle" "$app_bundle"
echo "Packaged unsigned development bundle: $app_bundle"

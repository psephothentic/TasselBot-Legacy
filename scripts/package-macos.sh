#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script must run on macOS; SwiftUI packaging is not available on this host." >&2
  exit 2
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
app_bundle="$repo_root/dist/TasselBot.app"

cargo build --manifest-path "$repo_root/Cargo.toml" --release -p tasselbot-runtime -p tasselbot-cli
swift build --package-path "$repo_root/desktop/macos" -c release

rm -rf "$app_bundle"
mkdir -p "$app_bundle/Contents/MacOS" "$app_bundle/Contents/Resources"
cp "$repo_root/desktop/macos/.build/release/TasselBotDesktop" "$app_bundle/Contents/MacOS/TasselBotDesktop"
cp "$repo_root/target/release/tasselbot-runtime" "$app_bundle/Contents/MacOS/tasselbot-runtime"
cp "$repo_root/target/release/tasselbotctl" "$app_bundle/Contents/MacOS/tasselbotctl"
cat > "$app_bundle/Contents/Info.plist" <<'PLIST'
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
echo "Packaged unsigned development bundle: $app_bundle"

#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script packages a macOS Tauri application and must run on macOS." >&2
  exit 2
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
tauri_root="$repo_root/desktop/tauri-prototype"
target_dir="${CARGO_TARGET_DIR:-$repo_root/builds/rust}"
export CARGO_TARGET_DIR="$target_dir"
app_bundle="${TASSELBOT_TAURI_APP_BUNDLE:-$repo_root/builds/TasselBot.app}"
runtime_source="$target_dir/release/tasselbot-runtime"
runtime_resource="$tauri_root/src-tauri/bundle-resources/tasselbot-runtime"

if ! command -v cargo >/dev/null 2>&1 || ! command -v npm >/dev/null 2>&1; then
  echo "Cargo and npm must be available. Source the project-local toolchain activation script first." >&2
  exit 2
fi

cargo build --locked --manifest-path "$repo_root/Cargo.toml" --release -p tasselbot-runtime
if [[ ! -x "$runtime_source" ]]; then
  echo "The release runtime was not produced at $runtime_source" >&2
  exit 1
fi

mkdir -p "$(dirname "$runtime_resource")" "$(dirname "$app_bundle")"
install -m 755 "$runtime_source" "$runtime_resource"
npm --prefix "$tauri_root" run tauri -- build --bundles app

source_bundle="$target_dir/release/bundle/macos/TasselBot.app"
if [[ ! -d "$source_bundle" ]]; then
  echo "The Tauri bundle was not produced at $source_bundle" >&2
  exit 1
fi

bundle_id="$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$source_bundle/Contents/Info.plist")"
if [[ "$bundle_id" != "com.tasselbot.desktop.prototype" ]]; then
  echo "Refusing to package unexpected bundle identifier $bundle_id" >&2
  exit 1
fi
if [[ -L "$app_bundle" ]] || { [[ -e "$app_bundle" ]] && [[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app_bundle/Contents/Info.plist" 2>/dev/null || true)" != "$bundle_id" ]]; }; then
  echo "Refusing to replace an unrelated bundle at $app_bundle" >&2
  exit 1
fi

rm -rf -- "$app_bundle"
ditto "$source_bundle" "$app_bundle"
codesign --verify --deep --strict "$app_bundle"

executable_name="$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$app_bundle/Contents/Info.plist")"
executable="$app_bundle/Contents/MacOS/$executable_name"
if [[ ! -x "$executable" ]]; then
  echo "The packaged Tauri executable is missing at $executable" >&2
  exit 1
fi

echo "Packaged app: $app_bundle"
echo "Bundle identifier: $bundle_id"
echo "Executable: $executable"
echo "Runtime resource: $app_bundle/Contents/Resources/tasselbot-runtime"
shasum -a 256 "$executable"

#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPOSITORY_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd -P)"
LOCKFILE="$SCRIPT_DIR/package-lock.json"
TOOLCHAIN_ROOT="${TASSELBOT_TOOLCHAIN_ROOT:-/workspace/.toolchain}"

if [[ ! -r "$LOCKFILE" ]]; then
  printf 'Required companion lockfile is missing or unreadable: %s\n' "$LOCKFILE" >&2
  exit 1
fi
case "$TOOLCHAIN_ROOT" in
  /*) ;;
  *) printf 'Toolchain root must be an absolute path: %s\n' "$TOOLCHAIN_ROOT" >&2; exit 1 ;;
esac
mkdir -p -- "$TOOLCHAIN_ROOT"
TOOLCHAIN_ROOT="$(cd -- "$TOOLCHAIN_ROOT" && pwd -P)"
case "$TOOLCHAIN_ROOT/" in
  "$REPOSITORY_ROOT/"*)
    printf 'Refusing to install inside the repository: %s\n' "$TOOLCHAIN_ROOT" >&2
    exit 1
    ;;
esac

DOWNLOADS_DIR="$TOOLCHAIN_ROOT/downloads"
JDK_ROOT="$TOOLCHAIN_ROOT/jdk"
JDK_DIR="$JDK_ROOT/jdk-25.0.5.1+2"
GHIDRA_ROOT="$TOOLCHAIN_ROOT/ghidra"
GHIDRA_DIR="$GHIDRA_ROOT/ghidra_12.2_PUBLIC"
REA_ROOT="$TOOLCHAIN_ROOT/rea"
NPM_CACHE="$TOOLCHAIN_ROOT/npm-cache"
LOGS_DIR="$TOOLCHAIN_ROOT/logs"
PROJECTS_DIR="$TOOLCHAIN_ROOT/projects"
REA_HOME_DIR="$TOOLCHAIN_ROOT/rea-home"
GHIDRA_HOME_DIR="$TOOLCHAIN_ROOT/ghidra-home"
CODEX_HOME_DIR="$TOOLCHAIN_ROOT/codex-home"

JDK_ARCHIVE="$DOWNLOADS_DIR/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz"
GHIDRA_ARCHIVE="$DOWNLOADS_DIR/ghidra_12.2_PUBLIC_20261016.zip"
JDK_SHA256=760f91b22c3efc9bd1b64ff950598231be82928cc807e30691a0e7a2995a62c0
GHIDRA_SHA256=2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67
REA_INTEGRITY='sha512-cI5q3PhNHIhvpKtY3tqkIDcdfo79S2gcM3xtzzkkz1YYqEyfk7uvu20niLCqvMqyS4Eel03cEfxzg3xj8Ku4pg=='
REA_TARBALL_URL='https://registry.npmjs.org/rea-agents/-/rea-agents-7.2.0.tgz'

for required_command in node npm curl sha256sum python3 tar unzip codex uname grep head mktemp date; do
  if ! command -v "$required_command" >/dev/null 2>&1; then
    printf 'Required command is unavailable: %s\n' "$required_command" >&2
    exit 1
  fi
done
if [[ "$(uname -s)" != Linux || "$(uname -m)" != x86_64 ]]; then
  printf 'This pinned toolchain requires Linux x86_64.\n' >&2
  exit 1
fi
python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 11) else "Python 3.11 or newer is required")'

NODE_BIN="$(command -v node)"
NPM_BIN="$(command -v npm)"
NODE_DIR="${NODE_BIN%/*}"
python3 - "$(node -p 'process.versions.node')" "$("$NPM_BIN" --version)" <<'PY'
import re
import sys

match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", sys.argv[1])
if not match:
    raise SystemExit(f"Unsupported Node version string: {sys.argv[1]}")
node = tuple(map(int, match.groups()))
supported = (
    (node[0] == 22 and node >= (22, 23, 4))
    or (node[0] == 24 and node >= (24, 22, 1))
    or node >= (26, 12, 1)
)
if not supported:
    raise SystemExit(f"Node {sys.argv[1]} does not satisfy REA 7.2.0's engine requirement")
npm_match = re.match(r"(\d+)", sys.argv[2])
if not npm_match or int(npm_match.group(1)) < 9:
    raise SystemExit(f"npm 9 or newer is required for lockfileVersion 3: {sys.argv[2]}")
print(f"REA-compatible Node/npm: {sys.argv[1]} / {sys.argv[2]}")
PY

python3 - "$LOCKFILE" "$REA_INTEGRITY" "$REA_TARBALL_URL" <<'PY'
import json
import pathlib
import sys
import urllib.parse

lock = json.loads(pathlib.Path(sys.argv[1]).read_text())
packages = lock.get("packages", {})
root = packages.get("", {})
rea = packages.get("node_modules/rea-agents", {})
if lock.get("lockfileVersion") != 3:
    raise SystemExit("The REA npm lockfile must use lockfileVersion 3")
if root.get("dependencies", {}).get("rea-agents") != "7.2.0":
    raise SystemExit("The lockfile root does not pin rea-agents@7.2.0")
if rea.get("version") != "7.2.0" or rea.get("integrity") != sys.argv[2]:
    raise SystemExit("The REA lockfile version or SRI differs from the reviewed release")
if rea.get("resolved") != sys.argv[3]:
    raise SystemExit("The REA lockfile does not use the official npm tarball")
for package_path, package in packages.items():
    resolved = package.get("resolved")
    if not resolved:
        continue
    parsed = urllib.parse.urlparse(resolved)
    if parsed.scheme != "https" or parsed.netloc != "registry.npmjs.org":
        raise SystemExit(f"Unexpected package source at {package_path}: {resolved}")
    if not package.get("integrity"):
        raise SystemExit(f"Missing npm integrity metadata at {package_path}")
print(f"REA lockfile validated ({len(packages)} package records)")
PY
REA_LOCK_SHA256="$(python3 - "$LOCKFILE" <<'PY'
import hashlib
import pathlib
import sys

print(hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest())
PY
)"

mkdir -p -- "$DOWNLOADS_DIR" "$JDK_ROOT" "$GHIDRA_ROOT" "$NPM_CACHE" \
  "$LOGS_DIR" "$PROJECTS_DIR" "$REA_HOME_DIR" "$GHIDRA_HOME_DIR" "$CODEX_HOME_DIR"

ACTIVE_TEMP=""
ACTIVE_STAGE=""
cleanup() {
  if [[ -n "$ACTIVE_TEMP" ]]; then
    rm -f -- "$ACTIVE_TEMP"
  fi
  if [[ -n "$ACTIVE_STAGE" ]]; then
    rm -rf -- "$ACTIVE_STAGE"
  fi
}
trap cleanup EXIT

verify_sha256() {
  local expected="$1"
  local file="$2"
  printf '%s  %s\n' "$expected" "$file" | sha256sum --check --status -
}

download_verified() {
  local name="$1"
  local url="$2"
  local expected="$3"
  local destination="$4"

  if [[ -f "$destination" ]] && verify_sha256 "$expected" "$destination"; then
    printf 'Verified cached artifact: %s\n' "$name"
    return
  fi

  ACTIVE_TEMP="$(mktemp "$DOWNLOADS_DIR/.${name}.part.XXXXXX")"
  curl -fL --retry 3 --connect-timeout 30 --max-time 900 \
    --output "$ACTIVE_TEMP" "$url"
  if ! verify_sha256 "$expected" "$ACTIVE_TEMP"; then
    printf 'SHA-256 verification failed for %s\n' "$name" >&2
    return 1
  fi
  mv -f -- "$ACTIVE_TEMP" "$destination"
  ACTIVE_TEMP=""
  printf 'Downloaded and verified: %s\n' "$name"
}

quarantine_incomplete() {
  local path="$1"
  local label="$2"
  local quarantine
  if [[ -e "$path" || -L "$path" ]]; then
    quarantine="${path}.incomplete.$(date -u +%Y%m%dT%H%M%SZ).$$"
    mv -- "$path" "$quarantine"
    printf 'Preserved incomplete %s at %s\n' "$label" "$quarantine" >&2
  fi
}

download_verified \
  OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz \
  'https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz' \
  "$JDK_SHA256" "$JDK_ARCHIVE"
download_verified \
  ghidra_12.2_PUBLIC_20261016.zip \
  'https://github.com/NationalSecurityAgency/ghidra/releases/download/Ghidra_12.2_build/ghidra_12.2_PUBLIC_20261016.zip' \
  "$GHIDRA_SHA256" "$GHIDRA_ARCHIVE"

if [[ -x "$JDK_DIR/bin/java" ]] && "$JDK_DIR/bin/java" -version 2>&1 | head -1 | grep -q '25\.0\.5\.1'; then
  printf 'Using verified JDK at %s\n' "$JDK_DIR"
else
  ACTIVE_STAGE="$(mktemp -d "$JDK_ROOT/.stage.XXXXXX")"
  tar -xzf "$JDK_ARCHIVE" -C "$ACTIVE_STAGE"
  jdk_candidate="$ACTIVE_STAGE/jdk-25.0.5.1+2"
  if [[ ! -x "$jdk_candidate/bin/java" ]] || ! "$jdk_candidate/bin/java" -version 2>&1 | head -1 | grep -q '25\.0\.5\.1'; then
    printf 'Extracted JDK did not report the pinned version.\n' >&2
    exit 1
  fi
  quarantine_incomplete "$JDK_DIR" JDK
  mv -- "$jdk_candidate" "$JDK_DIR"
  rm -rf -- "$ACTIVE_STAGE"
  ACTIVE_STAGE=""
  printf 'Installed verified JDK at %s\n' "$JDK_DIR"
fi

if [[ -x "$GHIDRA_DIR/support/analyzeHeadless" ]] && \
   grep -Fxq 'application.version=12.2' "$GHIDRA_DIR/Ghidra/application.properties"; then
  printf 'Using verified Ghidra at %s\n' "$GHIDRA_DIR"
else
  ACTIVE_STAGE="$(mktemp -d "$GHIDRA_ROOT/.stage.XXXXXX")"
  unzip -q "$GHIDRA_ARCHIVE" -d "$ACTIVE_STAGE"
  ghidra_candidate="$ACTIVE_STAGE/ghidra_12.2_PUBLIC"
  if [[ ! -x "$ghidra_candidate/support/analyzeHeadless" ]] || \
     ! grep -Fxq 'application.version=12.2' "$ghidra_candidate/Ghidra/application.properties"; then
    printf 'Extracted Ghidra did not report the pinned version or headless entry point.\n' >&2
    exit 1
  fi
  quarantine_incomplete "$GHIDRA_DIR" Ghidra
  mv -- "$ghidra_candidate" "$GHIDRA_DIR"
  rm -rf -- "$ACTIVE_STAGE"
  ACTIVE_STAGE=""
  printf 'Installed verified Ghidra at %s\n' "$GHIDRA_DIR"
fi

REA_BIN="$REA_ROOT/node_modules/.bin/rea"
rea_usable=false
rea_marker=""
if [[ -r "$REA_ROOT/.toolchain-lock-sha256" ]]; then
  IFS= read -r rea_marker < "$REA_ROOT/.toolchain-lock-sha256"
fi
if [[ -x "$REA_BIN" ]] && \
   [[ "$("$REA_BIN" --version 2>/dev/null || true)" == 7.2.0 ]] && \
   [[ "$rea_marker" == "$REA_LOCK_SHA256" ]]; then
  rea_usable=true
fi
if [[ "$rea_usable" == true ]]; then
  printf 'Using REA 7.2.0 at %s\n' "$REA_ROOT"
else
  ACTIVE_STAGE="$(mktemp -d "$TOOLCHAIN_ROOT/.rea-stage.XXXXXX")"
  python3 - "$ACTIVE_STAGE/package.json" <<'PY'
import json
import pathlib
import sys

manifest = {
    "name": "tasselbot-rea-toolchain",
    "version": "1.0.0",
    "private": True,
    "dependencies": {"rea-agents": "7.2.0"},
}
pathlib.Path(sys.argv[1]).write_text(json.dumps(manifest, indent=2) + "\n")
PY
  cp -- "$LOCKFILE" "$ACTIVE_STAGE/package-lock.json"
  "$NPM_BIN" ci --prefix "$ACTIVE_STAGE" --omit=optional --ignore-scripts \
    --no-audit --no-fund --cache="$NPM_CACHE" --loglevel=error
  if [[ ! -x "$ACTIVE_STAGE/node_modules/.bin/rea" ]] || \
     [[ "$("$ACTIVE_STAGE/node_modules/.bin/rea" --version)" != 7.2.0 ]]; then
    printf 'Staged npm install did not produce REA 7.2.0.\n' >&2
    exit 1
  fi
  printf '%s\n' "$REA_LOCK_SHA256" > "$ACTIVE_STAGE/.toolchain-lock-sha256"
  quarantine_incomplete "$REA_ROOT" REA
  mv -- "$ACTIVE_STAGE" "$REA_ROOT"
  ACTIVE_STAGE=""
  printf 'Installed REA 7.2.0 at %s\n' "$REA_ROOT"
fi

export JAVA_HOME="$JDK_DIR"
export GHIDRA_INSTALL_DIR="$GHIDRA_DIR"
export REA_ANALYSIS_PROVIDER=ghidra
export REA_MCP_TOOL_FAMILIES=direct,enhanced,session
export REA_MCP_TOOL_CATALOG_PROFILE=full
export CODEX_HOME="$CODEX_HOME_DIR"
export HOME="$REA_HOME_DIR"
export JAVA_TOOL_OPTIONS="-Duser.home=$GHIDRA_HOME_DIR"
export TMPDIR="$PROJECTS_DIR"
export PATH="$JAVA_HOME/bin:$REA_ROOT/node_modules/.bin:$NODE_DIR:/usr/bin:/bin:${PATH:-}"

"$REA_BIN" setup --client codex --skill=false \
  --tool-families "$REA_MCP_TOOL_FAMILIES" \
  --tool-catalog-profile "$REA_MCP_TOOL_CATALOG_PROFILE" --yes --json \
  > "$LOGS_DIR/rea-setup.json"

python3 - "$CODEX_HOME_DIR/config.toml" "$NODE_BIN" "$REA_BIN" "$REA_ROOT" \
  "$GHIDRA_DIR" "$JDK_DIR" "$PROJECTS_DIR" "$REA_HOME_DIR" \
  "$GHIDRA_HOME_DIR" "$NODE_DIR" <<'PY'
import json
import pathlib
import re
import sys
import tomllib

(config_path, node_bin, rea_bin, rea_root, ghidra_dir, jdk_dir,
 projects_dir, rea_home, ghidra_home, node_dir) = sys.argv[1:]
path = pathlib.Path(config_path)
text = path.read_text() if path.exists() else ""
headers = list(re.finditer(r"(?m)^\[([^\]]+)\]\s*$", text))
for index in range(len(headers) - 1, -1, -1):
    header = headers[index]
    if header.group(1) not in {"mcp_servers.rea", "mcp_servers.rea.env"}:
        continue
    end = headers[index + 1].start() if index + 1 < len(headers) else len(text)
    text = text[:header.start()] + text[end:]

allowed = [
    "open_binary",
    "binary_session",
    "close_binary",
    "binary_overview",
    "list_procedures",
    "procedure_pseudo_code",
    "search_strings",
]
env = {
    "GHIDRA_INSTALL_DIR": ghidra_dir,
    "JAVA_HOME": jdk_dir,
    "REA_ANALYSIS_PROVIDER": "ghidra",
    "REA_MCP_TOOL_CATALOG_PROFILE": "full",
    "REA_MCP_TOOL_FAMILIES": "direct,enhanced,session",
    "HOME": rea_home,
    "TMPDIR": projects_dir,
    "JAVA_TOOL_OPTIONS": f"-Duser.home={ghidra_home}",
    "PATH": f"{jdk_dir}/bin:{rea_root}/node_modules/.bin:{node_dir}:/usr/bin:/bin",
}
server_lines = [
    "[mcp_servers.rea]",
    f"command = {json.dumps(node_bin)}",
    f"args = {json.dumps([rea_bin, 'mcp'])}",
    "startup_timeout_sec = 30",
    "tool_timeout_sec = 450",
    "enabled_tools = [",
    *[f"  {json.dumps(tool)}," for tool in allowed],
    "]",
    "",
    "[mcp_servers.rea.env]",
    *[f"{key} = {json.dumps(value)}" for key, value in env.items()],
]
path.parent.mkdir(parents=True, exist_ok=True)
path.write_text(text.rstrip() + "\n\n" + "\n".join(server_lines) + "\n")

loaded = tomllib.loads(path.read_text())
server = loaded["mcp_servers"]["rea"]
if server.get("command") != node_bin or server.get("args") != [rea_bin, "mcp"]:
    raise SystemExit("Codex REA command does not match the installed Node and REA paths")
if server.get("enabled_tools") != allowed:
    raise SystemExit("Codex REA allowlist differs from the approved seven-tool set")
if server.get("env") != env:
    raise SystemExit("Codex REA environment does not match the dedicated toolchain scope")
PY

env CODEX_HOME="$CODEX_HOME_DIR" codex mcp get rea > "$LOGS_DIR/codex-mcp-get.txt"
env CODEX_HOME="$CODEX_HOME_DIR" "$REA_BIN" doctor --client codex --json \
  > "$LOGS_DIR/doctor-codex.json"
"$REA_BIN" doctor --provider ghidra --json > "$LOGS_DIR/doctor-ghidra.json"
"$REA_BIN" mcp doctor --json > "$LOGS_DIR/mcp-doctor-scoped.json"

python3 - "$LOGS_DIR/doctor-codex.json" "$LOGS_DIR/doctor-ghidra.json" \
  "$LOGS_DIR/mcp-doctor-scoped.json" <<'PY'
import json
import pathlib
import sys

codex, ghidra, mcp = [json.loads(pathlib.Path(p).read_text()) for p in sys.argv[1:]]
for label, report in (("Codex", codex), ("Ghidra", ghidra), ("MCP", mcp)):
    if not report.get("healthy", False):
        raise SystemExit(f"{label} health check failed")
for label, report in (("Codex", codex), ("Ghidra", ghidra)):
    failed = [check.get("name") for check in report.get("scope_checks", []) if not check.get("ok")]
    if failed:
        raise SystemExit(f"{label} scoped checks failed: {failed}")
provider = next((item for item in ghidra.get("providerInspections", []) if item.get("id") == "ghidra"), None)
if not provider or provider.get("providerVersion") != "12.2" or not provider.get("available"):
    raise SystemExit("Ghidra 12.2 did not pass provider readiness")
tools = mcp.get("inventory", {}).get("tools", {})
if tools.get("expected") != 84 or tools.get("observed") != 84:
    raise SystemExit(f"REA MCP inventory mismatch: {tools}")
PY

REA_VERSION="$("$REA_BIN" --version)"
JAVA_VERSION_OUTPUT="$("$JAVA_HOME/bin/java" -version 2>&1)"
if [[ "$REA_VERSION" != 7.2.0 ]] || ! grep -q 'openjdk version "25\.0\.5\.1"' <<< "$JAVA_VERSION_OUTPUT"; then
  printf 'Installed REA or Java version differs from the pinned release.\n' >&2
  exit 1
fi
if ! grep -Fxq 'application.version=12.2' "$GHIDRA_DIR/Ghidra/application.properties" || \
   [[ ! -x "$GHIDRA_DIR/support/analyzeHeadless" ]]; then
  printf 'Installed Ghidra version or headless entry point is invalid.\n' >&2
  exit 1
fi
printf 'Toolchain setup complete under %s\nREA %s\n%s\nGhidra 12.2\n' \
  "$TOOLCHAIN_ROOT" "$REA_VERSION" "$(head -1 <<< "$JAVA_VERSION_OUTPUT")"

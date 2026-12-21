# Reverse-engineering toolchain

This directory contains the reproducible installer and npm lockfile for the
TasselBot Codex Cloud research environment. It does not contain installed
binaries, npm caches, analysis projects, fixture files, logs, credentials, or
application runtime code.

## Pinned components

| Component | Pinned release | Official source | Integrity |
|---|---|---|---|
| Eclipse Temurin JDK | 25.0.5.1+2 | [Adoptium release](https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz) | SHA-256 760f91b22c3efc9bd1b64ff950598231be82928cc807e30691a0e7a2995a62c0 |
| Ghidra | 12.2 | [NSA release](https://github.com/NationalSecurityAgency/ghidra/releases/download/Ghidra_12.2_build/ghidra_12.2_PUBLIC_20261016.zip) | SHA-256 2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67 |
| REA | rea-agents@7.2.0 | [npm registry tarball](https://registry.npmjs.org/rea-agents/-/rea-agents-7.2.0.tgz) | SRI sha512-cI5q3PhNHIhvpKtY3tqkIDcdfo79S2gcM3xtzzkkz1YYqEyfk7uvu20niLCqvMqyS4Eel03cEfxzg3xj8Ku4pg== |

package-lock.json pins the npm dependency graph. The setup script checks its
direct REA version, official tarball URL, and SRI before npm ci runs. npm
validates package integrity during installation. Optional dependencies are
omitted and package install scripts are disabled.

## Installation locations

By default, the script installs all components outside the checkout under
/workspace/.toolchain/:

- JDK: /workspace/.toolchain/jdk/jdk-25.0.5.1+2
- Ghidra: /workspace/.toolchain/ghidra/ghidra_12.2_PUBLIC
- REA and its locked npm tree: /workspace/.toolchain/rea
- npm cache: /workspace/.toolchain/npm-cache
- Codex configuration: /workspace/.toolchain/codex-home
- REA, Ghidra, and temporary analysis data: /workspace/.toolchain/*-home,
  /workspace/.toolchain/logs, and /workspace/.toolchain/projects

TASSELBOT_TOOLCHAIN_ROOT can select another absolute directory outside the
checkout. The script stages downloads and installations before promotion,
preserves an invalid previous installation under an .incomplete.* name, and
reuses version-checked installs on reruns.

The installer requires a Linux x86_64 environment with Node matching the REA
7.2.0 engine range, npm 9 or newer, Python 3.11 or newer, the codex CLI,
curl, sha256sum, tar, and unzip. It does not install system packages or use
sudo.

## Codex configuration

The installer uses a dedicated CODEX_HOME and writes the exact seven-tool
allowlist previously validated for REA:

- open_binary
- binary_session
- close_binary
- binary_overview
- list_procedures
- procedure_pseudo_code
- search_strings

The REA server uses Ghidra 12.2 as its provider. The script does not write to
the default Codex home. It sets CODEX_HOME only for the REA setup and doctor
subprocesses so those commands use /workspace/.toolchain/codex-home.

Do not add an environment-wide CODEX_HOME override based on this installer.
The active Cloud task has a platform-provided CODEX_HOME, and overriding it
would direct Codex CLI commands to a different configuration directory. The
current Cloud tooling does not confirm that such an override is compatible
with the task's Codex process. The isolated tests validate the dedicated
configuration and REA doctors, but do not prove that the Cloud task host loads
that configuration. If TASSELBOT_TOOLCHAIN_ROOT is changed, the script still
uses that root's codex-home directory for its own setup and doctor commands.

## Codex Cloud Install script

The minimal command, assuming the repository checkout exists at the specified
path when the Install script runs, is:

    bash /workspace/TasselBot/infrastructure/reverse-engineering/setup.sh

The current Cloud task has /workspace/TasselBot checked out, but the available
Cloud status interface does not expose the Install script execution order or
whether the checkout is mounted before that script runs. Therefore checkout
availability in the startup phase is unverified. Do not rely on the command
until that ordering is confirmed in the Cloud Environment editor.

If Install scripts run before the repository is checked out, the documented
Cloud alternative is to prepare the toolchain in a setup chat using the
environment setup workflow, apply and verify it there, then save the reviewed
environment for future chats. That snapshot route is separate from this
repository installer and still needs a fresh-task check.

## Validation performed by the installer

The setup script runs version checks, verifies the Ghidra headless entry
point, checks the dedicated Codex configuration, and runs:

- rea doctor --client codex --json
- rea doctor --provider ghidra --json
- rea mcp doctor --json

It fails when the scoped Codex/Ghidra/MCP checks fail or when the expected
Ghidra provider version or MCP inventory differs. The broader REA doctor can
report unrelated unconfigured providers; those do not change the seven-tool
Codex allowlist.

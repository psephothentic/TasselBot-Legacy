# Production-Grade Model Provider Framework

TasselBot implements its production provider subsystem in `crates/runtime/src/model_framework/`, `crates/protocol/src/lib.rs`, and `crates/runtime/src/runtime.rs`. It preserves the Rust-native durable agent runtime, SQLite persistence, signed execution permits, and deterministic approval broker.

## Architecture & Versioned IPC Contracts

- **Protocol Families (`protocols.rs`, `wire.rs`)**:
  - `openai` / `compatible` (Chat Completions SSE, tool-schema scrubbing with original-schema local validation, leading `<think>` suppression, usage-only & duplicate-terminal SSE handling)
  - `openai_responses` (OpenAI Responses API SSE)
  - `anthropic` (Anthropic Messages API SSE with adaptive thinking opt-in)
  - `google_gemini` & `google_vertex` (`streamGenerateContent?alt=sse`, `x-goog-api-key` / ADC Bearer, regional & `global` Vertex endpoints)
  - `amazon_bedrock` (`converse-stream` with AWS SigV4 signing and binary `application/vnd.amazon.eventstream` frame decoder)
  - `azure_openai` (`api-key` header and `api-version` query parameter)
  - `local_cli` (explicitly disabled / fail-closed)
- **Credential Lifecycle (`auth.rs`)**:
  - `MacOsKeychainStore`: Direct `Security.framework` + `CoreFoundation.framework` FFI (`SecItemAdd`, `SecItemUpdate`, `SecItemCopyMatching`, `SecItemDelete`). No secrets are passed via CLI arguments or subprocesses.
  - Per-connection `tokio::sync::Mutex<()>` serializes OAuth `refresh_token` rotation so concurrent requests never race single-use refresh tokens.
  - All OAuth HTTP requests route through SSRF-safe `Endpoint::new` clients (HTTPS + `PublicDns` + no redirects + no ambient proxy; literal loopback only for tests).
- **Registry Persistence & Role Routing (`roles.rs`, `runtime.rs`)**:
  - `ModelRegistryManager` persists non-secret configuration (`models.json` with `0600` atomic write + symlink rejection) in `paths.data_dir`.
  - **Explicit model selection**: Adding a provider connection never activates inference; `sync_default_route` and `build_framework` require an explicit `roles.main` target.
  - **Transactional IPC updates**: `UpsertModelConnection`, `DisconnectModelConnection`, and `SetModelRoleRouting` validate configuration first, snapshot previous registry/credential state, and roll back `CredentialStore`, `models.json`, and `active_model_override` on any failure so persisted and active states never disagree.
  - Role routing supports `main` + `main_fallbacks`, `approval` + `approval_fallbacks` (advisory-only `ApprovalAssessment { advisory_only: true }`), `image`, `video`, and `agent_overrides`.
  - Versioned IPC (`PROTOCOL_VERSION = 1`): `ListProviderInventory`, `ListModelConnections`, `UpsertModelConnection`, `DisconnectModelConnection`, `SetModelRoleRouting`, `GetModelRoleRouting`, `EvaluateApprovalAdvisory`.
- **Media Generation (`media.rs`)**:
  - `MediaGenerationProvider` (`OpenAiImagesProvider`, `OpenRouterMediaProvider`) with PNG/JPEG/WebP/MP4/WebM magic-byte validation, 25 MiB download cap, `watch::Receiver<bool>` cancellation, `zero_data_retention` routing, `free_only` enforcement, and atomic `0600` artifact persistence with SHA-256 digests.

## Threat Model & Mitigations

| Threat | Mitigation |
|---|---|
| Credential leakage in config/IPC/logs | Secrets stored only in `CredentialStore` (macOS Keychain FFI) or `TASSELBOT_MODEL_KEY_*`; `models.json` and IPC responses omit secrets; `HeaderValue::set_sensitive(true)`. |
| Cross-provider credential reuse | `ModelFramework::from_json_with_store` binds each `credential_env` to a single origin; `MacOsKeychainStore` scopes items by `connection_id`. |
| SSRF / DNS rebinding / redirects | `Endpoint::new` forbids redirects, ambient proxies, userinfo/query/fragment, and private/metadata/transition IPs via custom `PublicDns` resolver. |
| OAuth endpoint manipulation | `oauth_client_for` enforces `Endpoint::new` HTTPS + `PublicDns` (loopback only for literal `127.0.0.1`/`::1`). |
| Unexpected paid routing under `free_only` | `free_only: true` requires `:free` model ID, explicit `0/0` pricing metadata, provider `supports_free_only == true`, no mixed paid fallbacks, and enforceable bounded-freshness live catalog verification (`ensure_free_model_verified`, `FREE_CATALOG_TTL = 300s`) before inference. |
| Malformed / oversized / stalled streams | 8 MiB discovery cap, 4 MiB SSE/EventStream cap, 256 KiB SSE line/event cap, 15s idle timeout, 120s overall deadline, strict terminal-event checks. |
| External CLI policy bypass | `Protocol::LocalCli` (`claude-code`) is blocked at config load and execution (`Error::InvalidRequest`). |

## 49-Entry Provider Capability Matrix

| Status | Count | Providers |
|---|---:|---|
| **Live-verified** | 1 | `openrouter` (`nvidia/nemotron-3.5-super-vl:free`: discovery, auth, streaming, approval boundary, marker completion, usage, cancellation) |
| **Implemented & mock-tested** | 10 | `openai`, `anthropic`, `google`, `google-vertex`, `amazon-bedrock`, `azure`, `cloudflare-ai-gateway`, `cloudflare-workers-ai`, `openai-compatible`, `local` |
| **Requires user credentials** | 34 | `ant-ling`, `baseten`, `cerebras`, `concentrate-ai`, `deepinfra`, `deepseek`, `fireworks`, `groq`, `huggingface`, `kimi-coding`, `meta`, `minimax`, `minimax-cn`, `mistral`, `moonshotai`, `moonshotai-cn`, `nvidia`, `ollama-cloud`, `opencode-go`, `opencode`, `qwen-token-plan-individual`, `qwen-token-plan-individual-cn`, `qwen-token-plan`, `qwen-token-plan-cn`, `together`, `vercel-ai-gateway`, `xai`, `xiaomi`, `xiaomi-token-plan-ams`, `xiaomi-token-plan-cn`, `xiaomi-token-plan-sgp`, `zai`, `zai-coding-cn`, `digitalocean` |
| **Requires external authorization** | 2 | `github-copilot` (operator OAuth app `client_id` or `COPILOT_GITHUB_TOKEN`), `radius` (operator Radius gateway URL + OAuth) |
| **Unsupported / Blocked** | 2 | `openai-codex` (ChatGPT subscription: no third-party OAuth client; prohibits copying Codex CLI `client_id`), `claude-code` (external CLI disabled until runtime isolation/cancellation/broker contracts are met) |

## Resource Limits & Operational Notes

- **Limits**: `MAX_CONFIG = 256 KiB`, `MAX_DISCOVERY = 8 MiB` (2,048 parsed / 512 returned IDs), `IDLE = 15s`, `wall_budget <= 120s`, `MAX_MEDIA_BYTES = 25 MiB`, `retries_per_target <= 1`, `tries <= 4`.
- **Known Blockers**: ChatGPT subscription (`openai-codex`) cannot be enabled without an officially issued OpenAI third-party OAuth client; `claude-code` remains disabled by policy.

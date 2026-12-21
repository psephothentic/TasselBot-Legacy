# Rust model framework

TasselBot implements the framework in \`crates/runtime/src/model_framework\`. The runtime accepts it through the existing \`ModelProvider\` interface. SQLite, IPC authentication, approval, signed permits, and worker fencing continue to govern execution. Without model configuration the runtime uses the scripted provider.

## Source and notices

The reference checkout was [Rakazo at e201452a92969b4eef5af2976d4b54f8ce257468](https://github.com/elie222/rakazo/tree/e201452a92969b4eef5af2976d4b54f8ce257468). The upstream [Apache-2.0 license](../third-party/rakazo/LICENSE) and [NOTICE](../third-party/rakazo/NOTICE) are included. The NOTICE describes upstream Grok import code. This port does not incorporate that code or its plugin.

The port was written in Rust from the following implementation behavior and test cases. It includes no copied TypeScript implementation or Node runtime.

| Rakazo implementation and tests | Rust adaptation |
|---|---|
| \`models/model-provider-registry.ts\`, \`model-provider-conformance.test.ts\`, \`pi/models/pi-live-catalog.ts\`, \`pi-live-catalog.test.ts\` | Connection registry, configured model cards, bounded discovery, and explicitly ordered routes. Discovered IDs do not change configured limits or routes. |
| \`pi/models/pi-openai-compatible-provider.ts\`, its connection tests and \`pi-local-provider-wire.test.ts\` | Bind credentials to configured origins, validate the addresses delivered to the connector, prohibit redirects, and keep the wire model ID distinct from connection identity. Local mode accepts only literal loopback. |
| \`chat-completions-compat.ts\` and \`pi-runtime-message-order.test.ts\` | Merge adjacent plain messages and strip unsupported \`uniqueItems\` keywords from compatible tool schemas, preserving property names and validating against the original schema locally. |
| \`pi/pi-runtime-models.ts\`, \`pi/models/pi-model-compat.ts\`, and their tests | Model-specific output ceilings, wire token fields and opt-in reasoning controls. Compatibility flags come from model cards. |
| \`pi/stream/pi-runtime-stream.ts\`, \`pi-think-tags.ts\`, cancellation, idle and truncated-stream tests | Idle and overall time limits, cancellation, terminal-event validation and suppression of reasoning deltas and leading think blocks. |
| \`pi/pi-runtime-fallback.ts\` and \`pi-runtime-fallback.test.ts\` | Explicit fallback order, bounded pre-stream retry and original-deadline enforcement. A partial stream never triggers transport-level fallback. |
| \`provider-request-shape.ts\` | Error reports retain a bounded classification and HTTP status. The Rust port omits payload snapshots, remote error text and headers. |

## Configure and verify

Store the following example outside the checkout in an operator-controlled file. Replace \`loopback-model-id\` with the server's wire ID and set limits to values the model supports. The local server must implement streaming Chat Completions and listen on the explicit loopback address. Plain HTTP is keyless.

\`\`\`json
{
  "connections": [
    {
      "id": "local",
      "protocol": "compatible",
      "base_url": "http://127.0.0.1:11434/v1",
      "loopback": true,
      "models": [
        {
          "id": "loopback-model-id",
          "context_tokens": 16384,
          "output_tokens": 1024
        }
      ]
    }
  ],
  "route": [{"connection": "local", "model": "loopback-model-id"}],
  "retries_per_target": 0
}
\`\`\`

Run \`tasselbot-runtime --model-config /path/to/models.json --list-models local\` to list the first page of model IDs. Discovery keeps up to 512 unique IDs. Run the runtime without \`--list-models\` to serve IPC with that route. Use the [controlled marker workflow](0003-agent-intelligence.md#try-a-controlled-objective) with the runtime and CLI pointed at the same private data and socket paths. Formatting, Clippy, tests and builds can be verified with the existing workspace scripts. Run \`cargo test -p tasselbot-runtime model_framework\` for the deterministic mock HTTP and IPC conformance tests.

For OpenAI or Anthropic, use \`"protocol": "openai"\` or \`"anthropic"\`, omit \`base_url\` and set \`credential_env\` to a dedicated \`TASSELBOT_MODEL_KEY_*\` variable. Built-in routes are OpenAI Chat Completions and Anthropic Messages. Set \`"protocol": "compatible"\` for an explicit remote HTTPS base URL. Configure each destination with its own credential reference. Then list the targets in the desired fallback order. The route can send objective data to every listed destination. The key value is read only when constructing the request. The config and SQLite contain no model key values.

## Contract and constraints

- Connections can share protocol adapters and use different model cards. The registry accepts up to 32 connections and four explicit route entries. Strict request-ID validation and agent decision validation remain in the runtime.
- Chat Completions and Messages streaming normalize text, usage, terminal reasons and proposed tool calls. Tool arguments and structured JSON are checked against local schemas. Existing agent decisions use prompted JSON and local validation. The adapter's typed tool-call entry point returns proposals only.
- Set \`reasoning_effort\` only on cards with known support. Chat Completions sends that field directly. Anthropic uses adaptive thinking and \`output_config.effort\` on configured cards. Compatible gateways can opt in to \`max_completion_tokens\`, \`stream_usage\` and \`json_mode\`. The adapter does not renegotiate rejected fields.
- The known model-card minimum guides agent context assembly. The HTTP adapter enforces a conservative UTF-8 byte estimate and output reservation per target. With configured microdollar prices per million tokens it returns a cost estimate from reported usage. Missing usage and price data leave the estimate absent. Anthropic cache input counts contribute to total input. The estimate does not apply cache discounts.
- HTTP transport disables redirects, ambient proxies and library retries. Public endpoints require HTTPS and an entirely public address set. Local endpoints require a literal loopback address. Header and idle limits, an overall deadline and stream size limits apply. A route allows at most one configured retry per target and four total HTTP attempts. Only pre-stream transient errors are eligible. Accepted streams are never replayed by the transport.
- The runtime uses HTTP error categories for its separate bounded decision retries. No tool execution occurs until a complete validated model decision reaches the existing broker. Reported usage on a rejected structured response still counts against the run budget.

OAuth and subscription tokens, other protocol adapters, provider-specific schema or reasoning negotiation, private-LAN endpoints, custom CA management, catalog pagination and live inference checks are deferred. Protocol evidence in this mission comes from mock HTTP servers and real runtime marker artifacts.

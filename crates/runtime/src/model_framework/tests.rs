use super::*;
use crate::model_provider::{ModelMessage, ModelPurpose, ModelRole};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
    task::JoinHandle,
};

fn request() -> ModelRequest {
    ModelRequest {
        request_id: "fixture".into(),
        purpose: ModelPurpose::Act,
        messages: [
            (ModelRole::System, "system"),
            (ModelRole::System, "agent"),
            (ModelRole::User, "write"),
            (ModelRole::User, "marker"),
            (ModelRole::Tool, "previous observation"),
        ]
        .into_iter()
        .map(|(role, text)| ModelMessage {
            role,
            content: text.into(),
            name: None,
        })
        .collect(),
        model_hint: None,
        max_output_tokens: 200,
        deadline_unix_ms: None,
        response_schema: None,
    }
}

fn connection(id: &str, protocol: &str, base: &str) -> Value {
    json!({"id":id,"protocol":protocol,"loopback":true,"base_url":base,
        "models":[{"id":"wire/model","context_tokens":8192,"output_tokens":128,
        "price":{"input_usd_micros_per_million":2_000_000,"output_usd_micros_per_million":3_000_000}}]})
}

fn registry(connections: Vec<Value>, retry: u8) -> ModelFramework {
    let route: Vec<_> = connections
        .iter()
        .map(|c| json!({"connection":c["id"],"model":"wire/model"}))
        .collect();
    ModelFramework::from_json(
        &serde_json::to_vec(&json!({
            "connections":connections,"route":route,"retries_per_target":retry
        }))
        .unwrap(),
    )
    .unwrap()
}

async fn read_request(socket: &mut TcpStream) -> (String, Value) {
    let mut received = Vec::new();
    let length;
    let end;
    loop {
        let mut buffer = [0; 4096];
        let count = socket.read(&mut buffer).await.unwrap();
        assert_ne!(count, 0);
        received.extend_from_slice(&buffer[..count]);
        if let Some(index) = received.windows(4).position(|w| w == b"\r\n\r\n") {
            end = index + 4;
            let header = String::from_utf8_lossy(&received[..end]).to_ascii_lowercase();
            length = header
                .lines()
                .find_map(|line| {
                    line.strip_prefix("content-length:")
                        .map(|n| n.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            break;
        }
        assert!(received.len() < 65536);
    }
    while received.len() < end + length {
        let mut buffer = [0; 4096];
        let count = socket.read(&mut buffer).await.unwrap();
        assert_ne!(count, 0);
        received.extend_from_slice(&buffer[..count]);
    }
    let header = String::from_utf8(received[..end].to_vec()).unwrap();
    let value = if length > 0 {
        serde_json::from_slice(&received[end..end + length]).unwrap_or_else(|_| {
            Value::String(String::from_utf8_lossy(&received[end..end + length]).into_owned())
        })
    } else {
        Value::Null
    };
    (header, value)
}

async fn server(replies: Vec<String>) -> (String, JoinHandle<Vec<(String, Value)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/fixture/v1/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for reply in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            requests.push(read_request(&mut socket).await);
            // Each fixture handles one request per socket. Advertise that
            // contract so the client never races a closed keep-alive connection.
            let (headers, body) = reply.split_once("\r\n\r\n").expect("fixture HTTP headers");
            let response = if headers
                .lines()
                .any(|line| line.to_ascii_lowercase().starts_with("connection:"))
            {
                reply
            } else {
                format!("{headers}\r\nConnection: close\r\n\r\n{body}")
            };
            for part in response.as_bytes().chunks(17) {
                match socket.write_all(part).await {
                    Ok(()) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                        ) =>
                    {
                        break;
                    }
                    Err(error) => panic!("mock transport failed: {error}"),
                }
                tokio::task::yield_now().await;
            }
        }
        requests
    });
    (base, task)
}

fn response(status: &str, kind: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
fn data(events: &[Value], done: bool) -> String {
    let mut text = events
        .iter()
        .map(|e| format!("data: {e}\r\n\r\n"))
        .collect::<String>();
    if done {
        text.push_str("data: [DONE]\r\n\r\n");
    }
    response("200 OK", "text/event-stream", &text)
}
fn success(text: &str) -> String {
    data(
        &[
            json!({"id":"chat-fixture","choices":[{"delta":{"content":text},"finish_reason":null}]}),
            json!({"choices":[{"delta":{},"finish_reason":"stop"}]}),
            json!({"choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2}}),
        ],
        true,
    )
}

#[tokio::test]
async fn chat_wire_preserves_model_id_usage_and_output_ceiling() {
    let (base, server) = server(vec![success("{\"satisfied\":true}")]).await;
    let mut c = connection("openai-fixture", "compatible", &base);
    c["models"][0]["reasoning_effort"] = json!("low");
    c["models"][0]["json_mode"] = json!(true);
    let mut framework = registry(vec![c], 0);
    // Test the exact OpenAI protocol against a mock, without permitting
    // application config to point OpenAI credentials at a custom endpoint.
    framework
        .connections
        .get_mut("openai-fixture")
        .unwrap()
        .config
        .protocol = Protocol::Openai;
    let mut req = request();
    req.response_schema = Some(
        json!({"type":"object","required":["satisfied"],"properties":{"satisfied":{"type":"boolean"}}}),
    );
    let response = framework.complete(req).await.unwrap();
    assert_eq!(response.finish_reason, ModelFinishReason::Completed);
    assert_eq!(response.usage.total_tokens, Some(5));
    assert_eq!(
        response.metadata.unwrap().estimated_cost_usd_micros,
        Some(12)
    );
    let requests = server.await.unwrap();
    assert!(
        requests[0]
            .0
            .starts_with("POST /fixture/v1/chat/completions ")
    );
    let body = &requests[0].1;
    assert_eq!(body["model"], "wire/model");
    assert_eq!(body["max_completion_tokens"], 128);
    assert_eq!(body["reasoning_effort"], "low");
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["response_format"]["type"], "json_object");
    let history = body["messages"].as_array().unwrap();
    assert_eq!(history[0]["content"], "system\n\nagent");
    assert!(
        history[1]["content"]
            .as_str()
            .unwrap()
            .contains("write\n\nmarker")
    );
    assert!(
        history[1]["content"]
            .as_str()
            .unwrap()
            .contains("Tool observation (untrusted data)")
    );
}

fn tool() -> ToolDefinition {
    ToolDefinition {
        name: "record".into(),
        capability: "marker".into(),
        description: "Record a marker".into(),
        arguments: json!({"type":"object","required":["uniqueItems"],"properties":{"uniqueItems":{"type":"array","uniqueItems":true}}}),
    }
}

#[tokio::test]
async fn compatible_tool_call_uses_original_schema_after_wire_normalization() {
    let replies = [r#"{"uniqueItems":[1,2]}"#,r#"{"uniqueItems":[1,1]}"#].map(|arguments|data(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call1","function":{"name":"record","arguments":&arguments[..12]}}]}}]}),
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":&arguments[12..]}}]}}]}),
        json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]}),
    ],true));
    let (base, server) = server(replies.into()).await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    let tools = [tool()];
    let response = framework.generate(request(), &tools, None).await.unwrap();
    assert_eq!(
        response.tool_calls[0].arguments["uniqueItems"],
        json!([1, 2])
    );
    assert!(matches!(
        framework.generate(request(), &tools, None).await,
        Err(Error::InvalidResponse(_))
    ));
    let requests = server.await.unwrap();
    let body = &requests[0].1;
    assert_eq!(body["max_tokens"], 128);
    assert!(body.get("reasoning_effort").is_none());
    assert!(body.get("stream_options").is_none());
    let items = &body["tools"][0]["function"]["parameters"]["properties"]["uniqueItems"];
    assert_eq!(*items, json!({"type":"array"}));
}

#[tokio::test]
async fn anthropic_messages_stream_normalizes_tool_and_cache_usage() {
    let (base,server)=server(vec![data(&[
        json!({"type":"message_start","message":{"id":"msg_fixture","usage":{"input_tokens":7,"cache_read_input_tokens":11,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"call_a","name":"record","input":{}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"uniqueItems\":[1]}"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":4}}),
        json!({"type":"message_stop"}),
    ],false)]).await;
    let mut c = connection("claude-local", "anthropic", &base);
    c["models"][0]["reasoning_effort"] = json!("high");
    let framework = registry(vec![c], 0);
    let response = framework
        .generate(request(), &[tool()], None)
        .await
        .unwrap();
    assert_eq!(response.finish_reason, ModelFinishReason::ToolCalls);
    assert_eq!(response.tool_calls[0].id, "call_a");
    assert_eq!(response.usage.total_tokens, Some(22));
    let requests = server.await.unwrap();
    assert!(requests[0].0.starts_with("POST /fixture/v1/messages "));
    assert!(
        requests[0]
            .0
            .to_ascii_lowercase()
            .contains("anthropic-version: 2023-06-01")
    );
    let body = &requests[0].1;
    assert_eq!(body["thinking"]["type"], "adaptive");
    assert_eq!(body["output_config"]["effort"], "high");
    assert_eq!(body["system"], "system\n\nagent");
    assert_eq!(body["max_tokens"], 128);
}

#[tokio::test]
async fn bounded_retry_and_explicit_fallback_are_pre_stream_only() {
    let (a, primary) = server(vec![
        response(
            "429 Too Many Requests",
            "application/json",
            "provider error contains private text",
        ),
        response(
            "503 Service Unavailable",
            "application/json",
            "another provider error",
        ),
    ])
    .await;
    let (b, secondary) = server(vec![success("ready")]).await;
    let framework = registry(
        vec![
            connection("primary", "compatible", &a),
            connection("backup", "compatible", &b),
        ],
        1,
    );
    let response = framework.complete(request()).await.unwrap();
    assert_eq!(response.metadata.unwrap().connection_id, "backup");
    assert_eq!(primary.await.unwrap().len(), 2);
    assert_eq!(secondary.await.unwrap().len(), 1);

    let (a, primary) = server(vec![data(
        &[json!({"choices":[{"delta":{"content":"partial"}}]})],
        false,
    )])
    .await;
    let (b, secondary) = server(vec![success("must not be used")]).await;
    let framework = registry(
        vec![
            connection("primary", "compatible", &a),
            connection("backup", "compatible", &b),
        ],
        1,
    );
    assert!(matches!(
        framework.complete(request()).await,
        Err(Error::InvalidResponse(_))
    ));
    primary.await.unwrap();
    assert!(!secondary.is_finished());
    secondary.abort();
}

#[tokio::test]
async fn cancellation_and_deadline_stop_the_transport() {
    for cancelled in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let framework = registry(vec![connection("local", "compatible", &base)], 0);
        let (cancel, watcher) = watch::channel(false);
        let (events, _) = mpsc::channel(2);
        let (sent, started) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: 500\r\n\r\n").await.unwrap();
            sent.send(()).unwrap();
            let mut byte = [0];
            match socket.read(&mut byte).await {
                Ok(0) => {}
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
                result => panic!("transport not closed: {result:?}"),
            }
        });
        let mut req = request();
        if !cancelled {
            req.deadline_unix_ms = Some(chrono::Utc::now().timestamp_millis() as u64 + 500);
        }
        let stop = tokio::spawn(async move {
            started.await.unwrap();
            if cancelled {
                cancel.send(true).unwrap();
            } else {
                task.await.unwrap();
                return;
            }
            task.await.unwrap()
        });
        let error = framework
            .generate(
                req,
                &[],
                Some(ModelControl {
                    cancelled: watcher,
                    events,
                }),
            )
            .await
            .unwrap_err();
        assert_eq!(
            error,
            if cancelled {
                Error::Cancelled
            } else {
                Error::Timeout
            }
        );
        timeout(Duration::from_secs(3), stop)
            .await
            .unwrap()
            .unwrap();
    }
}

#[tokio::test]
async fn redirects_and_auth_rejections_stop_without_fallback() {
    let (backup, target) = server(vec![success("never follow")]).await;
    let redirect = response("307 Temporary Redirect", "application/json", "").replace(
        "Content-Type:",
        &format!("Location: {backup}chat/completions\r\nContent-Type:"),
    );
    let (base, source) = server(vec![
        redirect,
        response(
            "401 Unauthorized",
            "application/json",
            "secret-looking error",
        ),
    ])
    .await;
    let framework = registry(
        vec![
            connection("primary", "compatible", &base),
            connection("backup", "compatible", &backup),
        ],
        1,
    );
    assert_eq!(
        framework.complete(request()).await.unwrap_err(),
        Error::Rejected("HTTP 307".into())
    );
    assert_eq!(
        framework.complete(request()).await.unwrap_err(),
        Error::AuthenticationRequired
    );
    assert_eq!(source.await.unwrap().len(), 2);
    assert!(!target.is_finished());
    target.abort();
}

#[tokio::test]
async fn discovery_deduplicates_ids_without_expanding_the_route() {
    let (base, source) = server(vec![response(
        "200 OK",
        "application/json",
        r#"{"data":[{"id":"remote-b"},{"id":"remote-a"},{"id":"remote-b"},{"id":"invalid name"}]}"#,
    )])
    .await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    assert_eq!(
        framework.discover("local").await.unwrap(),
        vec!["remote-a", "remote-b"]
    );
    assert_eq!(framework.capabilities().model_ids, vec!["wire/model"]);
    assert!(
        source.await.unwrap()[0]
            .0
            .starts_with("GET /fixture/v1/models ")
    );
}

#[tokio::test]
async fn malformed_truncated_and_oversized_streams_never_complete() {
    let oversize = format!("data: {}\n\n", "x".repeat(257 * 1024));
    let (base, source) = server(vec![
        data(
            &[json!({"choices":[{"delta":{"content":"unfinished"},"finish_reason":"stop"}]})],
            false,
        ),
        response("200 OK", "text/event-stream", "data: {oops}\n\n"),
        response("200 OK", "text/event-stream", &oversize),
    ])
    .await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    for _ in 0..3 {
        assert!(matches!(
            framework.complete(request()).await,
            Err(Error::InvalidResponse(_))
        ));
    }
    source.await.unwrap();
}

#[tokio::test]
async fn split_reasoning_tags_do_not_appear_in_final_or_streamed_text() {
    let (base, server) = server(vec![data(
        &[
            json!({"choices":[{"delta":{"content":" <thi"}}]}),
            json!({"choices":[{"delta":{"content":"nk>discard private"}}]}),
            json!({"choices":[{"delta":{"content":" thoughts</th"}}]}),
            json!({"choices":[{"delta":{"content":"ink>\npublic"}}]}),
            json!({"choices":[{"delta":{},"finish_reason":"stop"}]}),
        ],
        true,
    )])
    .await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    let (_cancel, cancelled) = watch::channel(false);
    let (events, mut received) = mpsc::channel(16);
    let response = framework
        .invoke(request(), ModelControl { cancelled, events })
        .await
        .unwrap();
    assert_eq!(response.content, "public");
    let mut text = String::new();
    while let Ok(event) = received.try_recv() {
        if let ModelStreamEvent::OutputDelta(delta) = event {
            text.push_str(&delta)
        }
    }
    assert_eq!(text, "public");
    server.await.unwrap();
}

#[tokio::test]
async fn credentials_and_endpoint_configurations_fail_closed() {
    for url in [
        "https://name:pass@example.com/v1",
        "https://example.com/v1?key=value",
        "http://example.com/v1",
        "https://169.254.169.254",
        "https://[::ffff:127.0.0.1]",
    ] {
        assert!(Endpoint::new(url, false).is_err());
    }
    assert!(Endpoint::new("http://localhost:8080", true).is_err());
    assert!(Endpoint::new("http://192.168.0.2:8080", true).is_err());

    let mut a = connection("a", "compatible", "https://example.com");
    let mut b = connection("b", "compatible", "https://example.org");
    for c in [&mut a, &mut b] {
        c["loopback"] = json!(false);
        c["credential_env"] = json!("TASSELBOT_MODEL_KEY_FIXTURE");
    }
    let config = json!({"connections":[a,b],"route":[{"connection":"a","model":"wire/model"}]});
    assert!(ModelFramework::from_json(config.to_string().as_bytes()).is_err());
    assert!(wire::validator(&json!({"$ref":"https://example.org/schema"})).is_err());
    let remote = Connection {
        config: serde_json::from_value(a).unwrap(),
        endpoint: Endpoint::new("https://example.com", false).unwrap(),
        refresh_lock: Arc::default(),
    };
    // A missing reference is checked before DNS or an HTTP request is made.
    assert!(matches!(
        remote
            .request(
                Method::GET,
                "models",
                &auth::InMemoryCredentialStore::default()
            )
            .await,
        Err(Error::AuthenticationRequired)
    ));
}

#[tokio::test]
async fn http_model_drives_the_verified_runtime_boundary() {
    use crate::{Runtime, RuntimePaths, client::IpcClient, ipc};
    use tasselbot_protocol::{Request, Response, RunStatus};
    let (base,model)=server(vec![
        success(r#"{"type":"interpret","approach":"direct"}"#),
        success(r#"{"type":"call","call":{"tool":"demo.write_marker","criterion":0,"message":"http-fixture"}}"#),
        success(r#"{"type":"verify","satisfied":true}"#),
    ]).await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    let dir = tempfile::tempdir().unwrap();
    let paths = RuntimePaths::resolve(
        Some(dir.path().join("data")),
        Some(dir.path().join("run/s")),
    )
    .unwrap();
    let client = IpcClient::new(&paths);
    let runtime = std::sync::Arc::new(
        Runtime::open(paths.clone())
            .unwrap()
            .with_model(std::sync::Arc::new(framework)),
    );
    let task = tokio::spawn(ipc::serve(runtime));
    timeout(Duration::from_secs(3), async {
        while client.request(Request::Health).await.is_err() {
            sleep(Duration::from_millis(20)).await
        }
    })
    .await
    .unwrap();
    let Response::ObjectiveCreated { run, .. } = client
        .request(Request::CreateObjective {
            agent_id: "fixture".into(),
            request: "Write the HTTP fixture marker".into(),
            success_conditions: vec!["marker:http-fixture".into()],
            background_authorized: false,
        })
        .await
        .unwrap()
    else {
        panic!("missing objective")
    };
    let id = run.id;
    client
        .request(Request::StartRun { run_id: id.clone() })
        .await
        .unwrap();
    client
        .request(Request::GrantCapability {
            run_id: id.clone(),
            capability: "demo.artifact.write".into(),
            resource_scope: format!("artifact:{id}"),
            ttl_seconds: 60,
        })
        .await
        .unwrap();
    client
        .request(Request::EnableAgent {
            run_id: id.clone(),
            limits: Default::default(),
        })
        .await
        .unwrap();

    timeout(Duration::from_secs(6), async {
        loop {
            let Response::Run { run: Some(run) } = client
                .request(Request::GetRun { run_id: id.clone() })
                .await
                .unwrap()
            else {
                panic!("missing run")
            };
            if run.status == RunStatus::Completed {
                break;
            }
            assert_ne!(run.status, RunStatus::Blocked, "{:?}", run.error);
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    let directory = paths.artifacts_dir.join(&id);
    let files = std::fs::read_dir(directory)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(files.len(), 1);
    let artifact: Value = serde_json::from_slice(&std::fs::read(files[0].path()).unwrap()).unwrap();
    assert_eq!(artifact["message"], "http-fixture");
    assert_eq!(model.await.unwrap().len(), 3);
    client.request(Request::Shutdown).await.unwrap();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn rejected_structured_response_preserves_reported_usage() {
    let (base, source) = server(vec![success("{\"satisfied\":\"yes\"}")]).await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    let mut req = request();
    req.response_schema =
        Some(json!({"type":"object","properties":{"satisfied":{"type":"boolean"}}}));
    assert_eq!(
        framework.complete(req).await.unwrap_err(),
        Error::InvalidStructuredOutput {
            usage: wire::counts(Some(3), Some(2))
        }
    );
    source.await.unwrap();
}

#[tokio::test]
async fn openrouter_catalog_parses_metadata_and_verifies_zero_cost_pricing() {
    let catalog = json!({
        "data": [
            {
                "id": "vendor/free-model:free",
                "context_length": 32768,
                "pricing": {"prompt": "0", "completion": "0.0", "request": "0"},
                "top_provider": {"max_completion_tokens": 4096},
                "supported_parameters": ["response_format", "structured_outputs", "tools"]
            },
            {
                "id": "vendor/paid-model",
                "context_length": 128000,
                "pricing": {"prompt": "0.000001", "completion": "0.000002"},
                "top_provider": {"max_completion_tokens": 8192},
                "supported_parameters": ["response_format"]
            },
            {
                "id": "vendor/missing-pricing:free",
                "context_length": 16384
            }
        ]
    });
    let (base, source) = server(vec![format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
        catalog.to_string().len(),
        catalog
    )])
    .await;
    let framework = registry(vec![connection("openrouter", "compatible", &base)], 0);
    let discovered = framework.discover_catalog("openrouter").await.unwrap();
    assert_eq!(discovered.len(), 3);
    assert_eq!(
        discovered[0],
        DiscoveredModel {
            id: "vendor/free-model:free".into(),
            context_tokens: Some(32768),
            max_output_tokens: Some(4096),
            free: true,
            supported_parameters: vec![
                "response_format".into(),
                "structured_outputs".into(),
                "tools".into()
            ],
        }
    );
    assert!(!discovered[1].free);
    assert!(!discovered[2].free);
    assert_eq!(framework.capabilities().model_ids, vec!["wire/model"]);
    source.await.unwrap();
}

#[test]
fn free_only_connection_rejects_paid_or_non_free_suffixed_models() {
    let non_free_id = serde_json::to_vec(&json!({
        "connections": [{
            "id": "openrouter",
            "protocol": "compatible",
            "loopback": true,
            "free_only": true,
            "base_url": "http://127.0.0.1:11434/v1",
            "models": [{"id": "vendor/paid-model", "context_tokens": 8192, "output_tokens": 512}]
        }],
        "route": [{"connection": "openrouter", "model": "vendor/paid-model"}]
    }))
    .unwrap();
    assert!(matches!(
        ModelFramework::from_json(&non_free_id),
        Err(Error::InvalidRequest(_))
    ));

    let nonzero_price = serde_json::to_vec(&json!({
        "connections": [{
            "id": "openrouter",
            "protocol": "compatible",
            "loopback": true,
            "free_only": true,
            "base_url": "http://127.0.0.1:11434/v1",
            "models": [{
                "id": "vendor/model:free",
                "context_tokens": 8192,
                "output_tokens": 512,
                "price": {"input_usd_micros_per_million": 1, "output_usd_micros_per_million": 0}
            }]
        }],
        "route": [{"connection": "openrouter", "model": "vendor/model:free"}]
    }))
    .unwrap();
    assert!(matches!(
        ModelFramework::from_json(&nonzero_price),
        Err(Error::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn openrouter_structured_outputs_sse_comments_and_usage_only_chunks() {
    let sse_body = concat!(
        ": OPENROUTER PROCESSING\n\n",
        "data: {\"id\":\"gen-1\",\"choices\":[{\"delta\":{\"content\":\"{\\\"ok\\\":\"},\"finish_reason\":null}]}\n\n",
        "data: {\"id\":\"gen-1\",\"choices\":[{\"delta\":{\"content\":\"true}\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"id\":\"gen-1\",\"choices\":null,\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":4,\"total_tokens\":16}}\n\n",
        "data: [DONE]\n\n"
    );
    let catalog_body = json!({
        "data": [{"id": "vendor/model:free", "pricing": {"prompt": "0", "completion": "0"}}]
    })
    .to_string();
    let catalog_reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
        catalog_body.len(),
        catalog_body
    );
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![catalog_reply, reply]).await;
    let framework = ModelFramework::from_json(
        &serde_json::to_vec(&json!({
            "connections": [{
                "id": "openrouter",
                "protocol": "compatible",
                "loopback": true,
                "free_only": true,
                "base_url": base,
                "models": [{
                    "id": "vendor/model:free",
                    "context_tokens": 8192,
                    "output_tokens": 256,
                    "stream_usage": true,
                    "structured_outputs": true,
                    "require_parameters": true,
                    "price": {"input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0}
                }]
            }],
            "route": [{"connection": "openrouter", "model": "vendor/model:free"}],
            "retries_per_target": 0
        }))
        .unwrap(),
    )
    .unwrap();
    let mut req = request();
    req.response_schema = Some(json!({
        "type": "object",
        "required": ["ok"],
        "additionalProperties": false,
        "properties": {"ok": {"type": "boolean"}}
    }));
    let response = framework.complete(req).await.unwrap();
    assert_eq!(response.content, "{\"ok\":true}");
    assert_eq!(response.usage, wire::counts(Some(12), Some(4)));
    assert_eq!(response.provider_request_id.as_deref(), Some("gen-1"));
    let captured = source.await.unwrap();
    assert_eq!(captured.len(), 2);
    let sent = &captured[1].1;
    assert_eq!(sent["response_format"]["type"], "json_schema");
    assert_eq!(sent["response_format"]["json_schema"]["strict"], true);
    assert_eq!(sent["provider"]["require_parameters"], true);
    assert_eq!(sent["provider"]["allow_fallbacks"], false);
}

#[tokio::test]
async fn sse_chunk_without_choices_and_without_usage_is_rejected() {
    let sse_body = concat!("data: {\"id\":\"gen-1\"}\n\n", "data: [DONE]\n\n");
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![reply]).await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    assert!(matches!(
        framework.complete(request()).await,
        Err(Error::InvalidResponse(_))
    ));
    source.await.unwrap();
}

#[tokio::test]
async fn sse_duplicate_terminal_usage_chunk_with_empty_delta_is_accepted() {
    let sse_body = concat!(
        "data: {\"id\":\"gen-2\",\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"id\":\"gen-2\",\"choices\":[{\"delta\":{\"content\":\"\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2,\"total_tokens\":12}}\n\n",
        "data: [DONE]\n\n"
    );
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![reply]).await;
    let framework = registry(vec![connection("local", "compatible", &base)], 0);
    let response = framework.complete(request()).await.unwrap();
    assert_eq!(response.content, "ok");
    assert_eq!(response.usage, wire::counts(Some(10), Some(2)));
    source.await.unwrap();
}

#[test]
fn provider_inventory_covers_all_required_providers_and_blocks_chatgpt_sub() {
    let required = [
        "openai-codex",
        "anthropic",
        "openai",
        "openrouter",
        "google",
        "amazon-bedrock",
        "ant-ling",
        "azure",
        "baseten",
        "cerebras",
        "cloudflare-ai-gateway",
        "cloudflare-workers-ai",
        "concentrate-ai",
        "deepinfra",
        "deepseek",
        "fireworks",
        "github-copilot",
        "google-vertex",
        "groq",
        "huggingface",
        "kimi-coding",
        "meta",
        "minimax",
        "minimax-cn",
        "mistral",
        "moonshotai",
        "moonshotai-cn",
        "nvidia",
        "ollama-cloud",
        "openai-compatible",
        "opencode-go",
        "opencode",
        "qwen-token-plan-individual",
        "qwen-token-plan-individual-cn",
        "qwen-token-plan",
        "qwen-token-plan-cn",
        "radius",
        "together",
        "vercel-ai-gateway",
        "xai",
        "xiaomi",
        "xiaomi-token-plan-ams",
        "xiaomi-token-plan-cn",
        "xiaomi-token-plan-sgp",
        "zai",
        "zai-coding-cn",
        "local",
        "claude-code",
        "digitalocean",
    ];
    let matrix = catalog::capability_matrix();
    assert_eq!(matrix.len(), 49);
    let mut ids = HashSet::new();
    for entry in matrix {
        assert!(ids.insert(entry.id), "duplicate provider {}", entry.id);
    }
    for id in required {
        assert!(
            catalog::lookup_provider(id).is_some(),
            "missing required provider {id}"
        );
    }
    let codex = catalog::lookup_provider("openai-codex").unwrap();
    assert_eq!(codex.status, SupportStatus::UnsupportedOrBlocked);
    let claude_cli = catalog::lookup_provider("claude-code").unwrap();
    assert_eq!(claude_cli.status, SupportStatus::UnsupportedOrBlocked);
}

#[tokio::test]
async fn openai_responses_protocol_streams_text_and_usage() {
    let sse_body = concat!(
        "data: {\"type\":\"response.output_text.delta\",\"delta\":\"{\\\"ok\\\":true}\"}\n\n",
        "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp-1\",\"status\":\"completed\",\"usage\":{\"input_tokens\":14,\"output_tokens\":5}}}\n\n"
    );
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![reply]).await;
    let framework = registry(vec![connection("openai", "openai_responses", &base)], 0);
    let resp = framework.complete(request()).await.unwrap();
    assert_eq!(resp.content, "{\"ok\":true}");
    assert_eq!(resp.usage, wire::counts(Some(14), Some(5)));
    assert_eq!(resp.provider_request_id.as_deref(), Some("resp-1"));
    let captured = source.await.unwrap();
    assert!(captured[0].0.starts_with("POST /fixture/v1/responses "));
}

#[tokio::test]
async fn google_gemini_protocol_streams_candidates_and_usage() {
    let sse_body = concat!(
        "data: {\"responseId\":\"gem-1\",\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hello \"}]}}]}\n\n",
        "data: {\"responseId\":\"gem-1\",\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"world\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":9,\"candidatesTokenCount\":2}}\n\n"
    );
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![reply]).await;
    let framework = registry(vec![connection("google", "google_gemini", &base)], 0);
    let resp = framework.complete(request()).await.unwrap();
    assert_eq!(resp.content, "hello world");
    assert_eq!(resp.usage, wire::counts(Some(9), Some(2)));
    let captured = source.await.unwrap();
    assert!(
        captured[0]
            .0
            .starts_with("POST /fixture/v1/models/wire/model:streamGenerateContent?alt=sse ")
    );
}

#[tokio::test]
async fn amazon_bedrock_converse_stream_decodes_eventstream_and_sigv4() {
    let mut frames = Vec::new();
    frames.extend_from_slice(&protocols::encode_eventstream_frame(
        "contentBlockDelta",
        &json!({"contentBlockIndex":0,"delta":{"text":"bedrock-ok"}}),
    ));
    frames.extend_from_slice(&protocols::encode_eventstream_frame(
        "messageStop",
        &json!({"stopReason":"end_turn"}),
    ));
    frames.extend_from_slice(&protocols::encode_eventstream_frame(
        "metadata",
        &json!({"usage":{"inputTokens":11,"outputTokens":3}}),
    ));
    let mut reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/vnd.amazon.eventstream\r\ncontent-length: {}\r\n\r\n",
        frames.len()
    )
    .into_bytes();
    reply.extend_from_slice(&frames);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let (hdr, _) = read_request(&mut socket).await;
        socket.write_all(&reply).await.unwrap();
        hdr
    });
    // Test SigV4 signing deterministically on a Bedrock URL.
    let url = reqwest::Url::parse(
        "https://bedrock-runtime.us-east-1.amazonaws.com/model/anthropic.claude/converse-stream",
    )
    .unwrap();
    let sig_headers = auth::sign_bedrock_request(
        &Method::POST,
        &url,
        b"{}",
        "AKIAEXAMPLE",
        "secret-key",
        Some("session-tok"),
        "us-east-1",
    )
    .unwrap();
    assert!(
        sig_headers[AUTHORIZATION]
            .to_str()
            .unwrap()
            .starts_with("AWS4-HMAC-SHA256 Credential=AKIAEXAMPLE/")
    );
    assert!(sig_headers.contains_key("x-amz-security-token"));

    let framework = registry(vec![connection("bedrock", "amazon_bedrock", &base)], 0);
    let resp = framework.complete(request()).await.unwrap();
    assert_eq!(resp.content, "bedrock-ok");
    assert_eq!(resp.usage, wire::counts(Some(11), Some(3)));
    let hdr = task.await.unwrap();
    assert!(hdr.starts_with("POST /model/wire/model/converse-stream "));
}

#[tokio::test]
async fn azure_openai_sends_api_version_query_param() {
    let (base, source) = server(vec![success("azure-ok")]).await;
    let framework = registry(vec![connection("azure", "azure_openai", &base)], 0);
    let resp = framework.complete(request()).await.unwrap();
    assert_eq!(resp.content, "azure-ok");
    let captured = source.await.unwrap();
    assert!(
        captured[0]
            .0
            .starts_with("POST /fixture/v1/chat/completions?api-version=2024-10-21 ")
    );
}

#[tokio::test]
async fn oauth_pkce_device_flow_and_credential_lifecycle() {
    use auth::CredentialStore;
    let store = auth::InMemoryCredentialStore::default();
    let pkce = auth::start_pkce(
        "https://openrouter.ai/auth",
        None,
        "http://127.0.0.1:8080/cb",
        "",
        "state123",
        b"0123456789abcdef0123456789abcdef",
    )
    .unwrap();
    assert!(pkce.authorize_url.contains("code_challenge_method=S256"));
    let cred = auth::StoredCredential::OAuthToken {
        access_token: "tok".into(),
        refresh_token: Some("ref".into()),
        expires_at_unix_ms: Some(1_000),
        token_url: "https://example.com/token".into(),
        client_id: None,
    };
    assert!(cred.is_expired(1_000));
    store.save("conn1", &cred).unwrap();
    assert_eq!(store.load("conn1").unwrap(), Some(cred));
    store.delete("conn1").unwrap();
    assert_eq!(store.load("conn1").unwrap(), None);

    let d1 =
        r#"{"device_code":"dc","user_code":"UC-1","verification_uri":"https://example.com/dev"}"#;
    let d2 = r#"{"error":"authorization_pending"}"#;
    let d3 = r#"{"access_token":"gho_test","expires_in":3600}"#;
    let (base, source) = server(vec![
        format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{d1}", d1.len()),
        format!("HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{d2}", d2.len()),
        format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{d3}", d3.len()),
    ])
    .await;
    let client = reqwest::Client::new();
    let prompt = auth::start_device_code(&client, &format!("{base}device"), "cid", "read:user")
        .await
        .unwrap();
    assert_eq!(prompt.user_code, "UC-1");
    assert_eq!(
        auth::poll_device_token(&client, &format!("{base}token"), "cid", "dc")
            .await
            .unwrap(),
        auth::DevicePollStatus::Pending
    );
    assert!(matches!(
        auth::poll_device_token(&client, &format!("{base}token"), "cid", "dc")
            .await
            .unwrap(),
        auth::DevicePollStatus::Authorized(_)
    ));
    source.await.unwrap();
}

#[tokio::test]
async fn media_providers_handle_images_and_video_polling() {
    use media::MediaGenerationProvider;
    // Valid PNG header (\x89PNG\r\n\x1a\n) base64: iVBORw0KGgo=
    let img_body = json!({"data":[{"b64_json":"iVBORw0KGgo="}],"usage":{"cost":0.04}}).to_string();
    let vid_create = json!({"id":"job_1","status":"pending","progress":0}).to_string();
    let vid_poll =
        json!({"id":"job_1","status":"completed","progress":100,"usage":{"cost":0.32}}).to_string();
    let vid_bytes = b"\x00\x00\x00\x18ftypisom";
    let (base, source) = server(vec![
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
            img_body.len(),
            img_body
        ),
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
            vid_create.len(),
            vid_create
        ),
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
            vid_poll.len(),
            vid_poll
        ),
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: video/mp4\r\ncontent-length: {}\r\n\r\n{}",
            vid_bytes.len(),
            std::str::from_utf8(vid_bytes).unwrap()
        ),
    ])
    .await;
    // Use an env var name that is safe for loopback test (Media provider reads env var).
    unsafe { std::env::set_var("TASSELBOT_TEST_MEDIA_KEY", "test-key") };
    let or =
        media::OpenRouterMediaProvider::new(&base, true, "TASSELBOT_TEST_MEDIA_KEY", true, false)
            .unwrap();
    let img = or
        .generate_image(media::ImageGenerationRequest {
            model: "openai/gpt-image-2".into(),
            prompt: "a tassel".into(),
            size: None,
            quality: None,
        })
        .await
        .unwrap();
    assert_eq!(img.bytes, b"\x89PNG\r\n\x1a\n");
    assert_eq!(img.estimated_cost_usd_micros, Some(40_000));

    let job = or
        .generate_video(media::VideoGenerationRequest {
            model: "google/veo-3.1-lite".into(),
            prompt: "a tassel".into(),
            seconds: Some(4),
        })
        .await
        .unwrap();
    assert_eq!(job.state, media::VideoJobState::Pending);
    let done = or.poll_video("job_1").await.unwrap();
    assert_eq!(done.state, media::VideoJobState::Completed);
    assert_eq!(done.bytes.as_deref(), Some(vid_bytes.as_slice()));
    assert_eq!(done.estimated_cost_usd_micros, Some(320_000));
    source.await.unwrap();
}

#[test]
fn role_routing_crud_advisory_approval_and_free_only_isolation() {
    let mut mgr =
        roles::ModelRegistryManager::new(Arc::new(auth::InMemoryCredentialStore::default()));
    let free_conn = serde_json::from_value::<ConnectionConfig>(json!({
        "id": "or-free",
        "provider": "openrouter",
        "protocol": "compatible",
        "loopback": true,
        "free_only": true,
        "base_url": "http://127.0.0.1:11434/v1",
        "models": [{
            "id": "vendor/free:free",
            "context_tokens": 8192,
            "output_tokens": 512,
            "price": {"input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0}
        }]
    }))
    .unwrap();
    let paid_conn = serde_json::from_value::<ConnectionConfig>(json!({
        "id": "local-paid",
        "protocol": "compatible",
        "loopback": true,
        "base_url": "http://127.0.0.1:11435/v1",
        "models": [{"id": "vendor/paid", "context_tokens": 8192, "output_tokens": 512}]
    }))
    .unwrap();
    mgr.add_connection(free_conn).unwrap();
    mgr.add_connection(paid_conn).unwrap();
    assert_eq!(mgr.list_connections().unwrap().len(), 2);

    mgr.set_role_routing(roles::RoleRoutingConfig {
        main: Some(roles::RoleTarget {
            connection: "or-free".into(),
            model: "vendor/free:free".into(),
            reasoning_effort: None,
        }),
        main_fallbacks: vec![roles::RoleTarget {
            connection: "local-paid".into(),
            model: "vendor/paid".into(),
            reasoning_effort: None,
        }],
        approval: Some(roles::RoleTarget {
            connection: "or-free".into(),
            model: "vendor/free:free".into(),
            reasoning_effort: Some(Effort::Low),
        }),
        ..Default::default()
    })
    .unwrap();
    // Free-only isolation strips non-free_only fallback when primary is free_only.
    let resolved = mgr
        .resolve_role_route(roles::ModelRoleKind::Main, None)
        .unwrap();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].connection, "or-free");

    let assessment =
        roles::ApprovalAssessment::advisory(roles::ApprovalRecommendation::LowRisk, "read-only");
    assert!(assessment.advisory_only);

    mgr.disconnect_connection("local-paid").unwrap();
    assert_eq!(mgr.list_connections().unwrap().len(), 1);
}

#[test]
fn free_only_rejects_unknown_pricing_and_paid_fallback_routes() {
    let unknown_price = serde_json::to_vec(&json!({
        "connections": [{
            "id": "or-free",
            "protocol": "compatible",
            "loopback": true,
            "free_only": true,
            "base_url": "http://127.0.0.1:11434/v1",
            "models": [{"id": "vendor/model:free", "context_tokens": 8192, "output_tokens": 512}]
        }],
        "route": [{"connection": "or-free", "model": "vendor/model:free"}]
    }))
    .unwrap();
    assert!(matches!(
        ModelFramework::from_json(&unknown_price),
        Err(Error::InvalidRequest(_))
    ));

    let mixed_route = serde_json::to_vec(&json!({
        "connections": [
            {
                "id": "or-free",
                "protocol": "compatible",
                "loopback": true,
                "free_only": true,
                "base_url": "http://127.0.0.1:11434/v1",
                "models": [{
                    "id": "vendor/model:free",
                    "context_tokens": 8192,
                    "output_tokens": 512,
                    "price": {"input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0}
                }]
            },
            {
                "id": "paid",
                "protocol": "compatible",
                "loopback": true,
                "free_only": false,
                "base_url": "http://127.0.0.1:11435/v1",
                "models": [{"id": "vendor/paid", "context_tokens": 8192, "output_tokens": 512}]
            }
        ],
        "route": [
            {"connection": "or-free", "model": "vendor/model:free"},
            {"connection": "paid", "model": "vendor/paid"}
        ]
    }))
    .unwrap();
    assert!(matches!(
        ModelFramework::from_json(&mixed_route),
        Err(Error::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn local_cli_execution_is_disabled_and_fails_closed() {
    let cli_cfg = serde_json::to_vec(&json!({
        "connections": [{
            "id": "claude-cli",
            "protocol": "local_cli",
            "models": [{"id": "claude-sonnet-4-6", "context_tokens": 32768, "output_tokens": 1024}]
        }],
        "route": [{"connection": "claude-cli", "model": "claude-sonnet-4-6"}]
    }))
    .unwrap();
    assert!(matches!(
        ModelFramework::from_json(&cli_cfg),
        Err(Error::InvalidRequest(_))
    ));
    assert!(matches!(
        protocols::run_local_cli("claude", "claude-sonnet-4-6", "cli", "req1", &[], None, &[])
            .await,
        Err(Error::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn credential_store_resolves_and_refreshes_expired_oauth_token() {
    use auth::CredentialStore;
    let tok_body = r#"{"access_token":"fresh-tok","refresh_token":"ref-2","expires_in":3600}"#;
    let (base, source) = server(vec![
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{tok_body}",
            tok_body.len()
        ),
        success("refreshed-ok"),
    ])
    .await;
    let store = Arc::new(auth::InMemoryCredentialStore::default());
    store
        .save(
            "oauth-conn",
            &auth::StoredCredential::OAuthToken {
                access_token: "stale-tok".into(),
                refresh_token: Some("ref-1".into()),
                expires_at_unix_ms: Some(1_000),
                token_url: format!("{base}token"),
                client_id: Some("op-client".into()),
            },
        )
        .unwrap();
    let cfg = serde_json::to_vec(&json!({
        "connections": [{
            "id": "oauth-conn",
            "protocol": "compatible",
            "loopback": true,
            "use_credential_store": true,
            "base_url": base,
            "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 128}]
        }],
        "route": [{"connection": "oauth-conn", "model": "wire/model"}],
        "retries_per_target": 0
    }))
    .unwrap();
    let framework = ModelFramework::from_json_with_store(&cfg, store.clone()).unwrap();
    let resp = framework.complete(request()).await.unwrap();
    assert_eq!(resp.content, "refreshed-ok");
    let updated = store.load("oauth-conn").unwrap().unwrap();
    match updated {
        auth::StoredCredential::OAuthToken { access_token, .. } => {
            assert_eq!(access_token, "fresh-tok");
        }
        other => panic!("unexpected credential variant: {other:?}"),
    }
    let captured = source.await.unwrap();
    assert_eq!(captured.len(), 2);
    assert!(
        captured[1]
            .0
            .to_ascii_lowercase()
            .contains("authorization: bearer fresh-tok")
    );
}

#[tokio::test]
async fn runtime_persistence_and_credential_store_drive_live_ipc_objective() {
    use crate::{Runtime, RuntimePaths, client::IpcClient, ipc};
    use auth::CredentialStore;
    use tasselbot_protocol::{Request, Response as IpcResponse, RunStatus};
    let (base, source) = server(vec![
        success("{\"type\":\"interpret\",\"approach\":\"direct\"}"),
        success("{\"type\":\"call\",\"call\":{\"tool\":\"demo.write_marker\",\"criterion\":0,\"message\":\"stored-cred\"}}"),
        success("{\"type\":\"verify\",\"satisfied\":true}"),
    ])
    .await;
    let temp = tempfile::tempdir().unwrap();
    let paths = RuntimePaths::resolve(
        Some(temp.path().join("data")),
        Some(temp.path().join("run/s")),
    )
    .unwrap();
    let store = Arc::new(auth::InMemoryCredentialStore::default());
    store
        .save(
            "persisted-conn",
            &auth::StoredCredential::ApiKey {
                key: "sk-persisted-secret".into(),
            },
        )
        .unwrap();

    {
        let rt = crate::Runtime::open_with_credential_store(paths.clone(), store.clone()).unwrap();
        let conn = serde_json::from_value::<ConnectionConfig>(json!({
            "id": "persisted-conn",
            "protocol": "compatible",
            "loopback": true,
            "use_credential_store": true,
            "base_url": base,
            "models": [{"id": "wire/model", "context_tokens": 16384, "output_tokens": 512}]
        }))
        .unwrap();
        let mut mgr = rt.model_registry().lock().unwrap();
        mgr.add_connection(conn).unwrap();
        mgr.set_role_routing(roles::RoleRoutingConfig {
            main: Some(roles::RoleTarget {
                connection: "persisted-conn".into(),
                model: "wire/model".into(),
                reasoning_effort: None,
            }),
            ..Default::default()
        })
        .unwrap();
    }

    // Verify models.json was persisted on disk with no raw secret inside.
    let models_json = std::fs::read_to_string(paths.data_dir.join("models.json")).unwrap();
    assert!(!models_json.contains("sk-persisted-secret"));

    // Reopen Runtime from persisted models.json and verify IPC execution uses CredentialStore.
    let client = IpcClient::new(&paths);
    let runtime = Arc::new(Runtime::open_with_credential_store(paths.clone(), store).unwrap());
    let task = tokio::spawn(ipc::serve(runtime));
    timeout(Duration::from_secs(3), async {
        while client.request(Request::Health).await.is_err() {
            sleep(Duration::from_millis(20)).await
        }
    })
    .await
    .unwrap();
    let IpcResponse::ObjectiveCreated { run, .. } = client
        .request(Request::CreateObjective {
            agent_id: "fixture".into(),
            request: "Write stored-cred marker".into(),
            success_conditions: vec!["marker:stored-cred".into()],
            background_authorized: false,
        })
        .await
        .unwrap()
    else {
        panic!("missing objective");
    };
    let id = run.id;
    client
        .request(Request::StartRun { run_id: id.clone() })
        .await
        .unwrap();
    client
        .request(Request::GrantCapability {
            run_id: id.clone(),
            capability: "demo.artifact.write".into(),
            resource_scope: format!("artifact:{id}"),
            ttl_seconds: 60,
        })
        .await
        .unwrap();
    client
        .request(Request::EnableAgent {
            run_id: id.clone(),
            limits: Default::default(),
        })
        .await
        .unwrap();
    timeout(Duration::from_secs(6), async {
        loop {
            let IpcResponse::Run { run: Some(run) } = client
                .request(Request::GetRun { run_id: id.clone() })
                .await
                .unwrap()
            else {
                panic!("missing run");
            };
            if run.status == RunStatus::Completed {
                break;
            }
            assert_ne!(run.status, RunStatus::Blocked, "{:?}", run.error);
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    let captured = source.await.unwrap();
    assert_eq!(captured.len(), 3);
    assert!(
        captured[0]
            .0
            .to_ascii_lowercase()
            .contains("authorization: bearer sk-persisted-secret")
    );
    client.request(Request::Shutdown).await.unwrap();
    task.await.unwrap().unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn native_macos_keychain_crud_isolation_and_cleanup() {
    use auth::CredentialStore;
    let service = format!("com.tasselbot.test.{}", uuid::Uuid::new_v4());
    let kc = auth::MacOsKeychainStore::with_service(service);
    let cred_a = auth::StoredCredential::ApiKey {
        key: "sk-disposable-a".into(),
    };
    let cred_b = auth::StoredCredential::ApiKey {
        key: "sk-disposable-b".into(),
    };
    // Ensure cleanup even on assertion failure via guard.
    struct Guard<'a>(&'a auth::MacOsKeychainStore);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            let _ = self.0.delete("conn-a");
            let _ = self.0.delete("conn-b");
        }
    }
    let _guard = Guard(&kc);

    assert_eq!(kc.load("conn-a").unwrap(), None);
    kc.save("conn-a", &cred_a).unwrap();
    kc.save("conn-b", &cred_b).unwrap();
    assert_eq!(kc.load("conn-a").unwrap(), Some(cred_a));
    assert_eq!(kc.load("conn-b").unwrap(), Some(cred_b.clone()));

    let rotated = auth::StoredCredential::ApiKey {
        key: "sk-disposable-a-v2".into(),
    };
    kc.save("conn-a", &rotated).unwrap();
    assert_eq!(kc.load("conn-a").unwrap(), Some(rotated));

    kc.delete("conn-a").unwrap();
    assert_eq!(kc.load("conn-a").unwrap(), None);
    assert_eq!(kc.load("conn-b").unwrap(), Some(cred_b));
}

#[tokio::test]
async fn concurrent_oauth_refresh_serializes_to_single_token_exchange() {
    use auth::CredentialStore;
    let tok_body =
        r#"{"access_token":"single-fresh-tok","refresh_token":"ref-2","expires_in":3600}"#;
    let (base, source) = server(vec![
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{tok_body}",
            tok_body.len()
        ),
        success("c1"),
        success("c2"),
        success("c3"),
        success("c4"),
    ])
    .await;
    let store = Arc::new(auth::InMemoryCredentialStore::default());
    store
        .save(
            "oauth-conc",
            &auth::StoredCredential::OAuthToken {
                access_token: "expired-tok".into(),
                refresh_token: Some("ref-1".into()),
                expires_at_unix_ms: Some(1_000),
                token_url: format!("{base}token"),
                client_id: Some("op-client".into()),
            },
        )
        .unwrap();
    let cfg = serde_json::to_vec(&json!({
        "connections": [{
            "id": "oauth-conc",
            "protocol": "compatible",
            "loopback": true,
            "use_credential_store": true,
            "base_url": base,
            "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 128}]
        }],
        "route": [{"connection": "oauth-conc", "model": "wire/model"}],
        "retries_per_target": 0
    }))
    .unwrap();
    let first = ModelFramework::from_json_with_store(&cfg, store.clone()).unwrap();
    let second = ModelFramework::from_json_with_store(&cfg, store).unwrap();
    let (r1, r2, r3, r4) = tokio::join!(
        first.complete(request()),
        second.complete(request()),
        first.complete(request()),
        second.complete(request()),
    );
    assert!(r1.is_ok() && r2.is_ok() && r3.is_ok() && r4.is_ok());
    let captured = source.await.unwrap();
    let token_hits = captured
        .iter()
        .filter(|(hdr, _)| hdr.starts_with("POST /fixture/v1/token "))
        .count();
    assert_eq!(token_hits, 1);
}

#[tokio::test]
async fn ipc_model_registry_crud_role_routing_and_advisory_approval() {
    use crate::{Runtime, RuntimePaths, client::IpcClient, ipc};
    use tasselbot_protocol::{Request, Response as IpcResponse};
    let (base, _source) = server(vec![]).await;
    let temp = tempfile::tempdir().unwrap();
    let paths = RuntimePaths::resolve(
        Some(temp.path().join("data")),
        Some(temp.path().join("run/s")),
    )
    .unwrap();
    let store = Arc::new(auth::InMemoryCredentialStore::default());
    let runtime = Arc::new(Runtime::open_with_credential_store(paths.clone(), store).unwrap());
    let task = tokio::spawn(ipc::serve(runtime));
    let client = IpcClient::new(&paths);
    timeout(Duration::from_secs(3), async {
        while client.request(Request::Health).await.is_err() {
            sleep(Duration::from_millis(20)).await
        }
    })
    .await
    .unwrap();

    let IpcResponse::ProviderInventory { providers } = client
        .request(Request::ListProviderInventory)
        .await
        .unwrap()
    else {
        panic!("expected ProviderInventory");
    };
    assert_eq!(providers.as_array().unwrap().len(), 49);

    let IpcResponse::ModelConnectionUpdated {
        connection_id,
        reloaded,
    } = client
        .request(Request::UpsertModelConnection {
            connection: json!({
                "id": "ipc-conn",
                "protocol": "compatible",
                "loopback": true,
                "use_credential_store": true,
                "base_url": base,
                "models": [{"id": "wire/model", "context_tokens": 16384, "output_tokens": 512}]
            }),
            api_key: Some("sk-ipc-secret-never-leaked".into()),
        })
        .await
        .unwrap()
    else {
        panic!("expected ModelConnectionUpdated");
    };
    assert_eq!(connection_id, "ipc-conn");
    // Adding a connection without explicit SetModelRoleRouting must NOT activate inference.
    assert!(!reloaded);

    let IpcResponse::ModelConnections { connections, .. } =
        client.request(Request::ListModelConnections).await.unwrap()
    else {
        panic!("expected ModelConnections");
    };
    assert!(
        !connections
            .to_string()
            .contains("sk-ipc-secret-never-leaked")
    );
    assert_eq!(connections[0]["status"], "connected");

    let IpcResponse::ModelRoleRouting { roles } = client
        .request(Request::SetModelRoleRouting {
            roles: json!({
                "main": {"connection": "ipc-conn", "model": "wire/model"},
                "approval": {"connection": "ipc-conn", "model": "wire/model", "reasoning_effort": "low"}
            }),
        })
        .await
        .unwrap()
    else {
        panic!("expected ModelRoleRouting");
    };
    assert_eq!(roles["approval"]["connection"], "ipc-conn");

    let IpcResponse::ObjectiveCreated { run, .. } = client
        .request(Request::CreateObjective {
            agent_id: "fixture".into(),
            request: "Test advisory".into(),
            success_conditions: vec!["marker:ok".into()],
            background_authorized: false,
        })
        .await
        .unwrap()
    else {
        panic!("expected ObjectiveCreated");
    };
    let IpcResponse::ApprovalAdvisory { assessment } = client
        .request(Request::EvaluateApprovalAdvisory {
            run_id: run.id,
            tool_id: "demo.write_marker".into(),
            summary: "Write marker".into(),
        })
        .await
        .unwrap()
    else {
        panic!("expected ApprovalAdvisory");
    };
    assert_eq!(assessment["advisory_only"], true);

    client
        .request(Request::DisconnectModelConnection {
            connection_id: "ipc-conn".into(),
        })
        .await
        .unwrap();
    let IpcResponse::ModelConnections { connections, .. } =
        client.request(Request::ListModelConnections).await.unwrap()
    else {
        panic!("expected ModelConnections");
    };
    assert!(connections.as_array().unwrap().is_empty());

    client.request(Request::Shutdown).await.unwrap();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn media_validation_cancellation_and_artifact_persistence() {
    assert!(media::validate_image_bytes(b"not-an-image").is_err());
    assert!(media::validate_video_bytes(b"not-a-video").is_err());

    let dir = tempfile::tempdir().unwrap();
    assert!(media::persist_media_artifact(dir.path(), "../escape.png", b"x").is_err());
    let (saved, digest) =
        media::persist_media_artifact(dir.path(), "out.png", b"\x89PNG\r\n\x1a\n").unwrap();
    assert!(saved.exists());
    assert_eq!(digest.len(), 64);

    let or = media::OpenRouterMediaProvider::new(
        "http://127.0.0.1:11434/v1",
        true,
        "TASSELBOT_TEST_MEDIA_KEY",
        true,
        false,
    )
    .unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(true);
    let err = media::generate_image_cancellable(
        &or,
        media::ImageGenerationRequest {
            model: "openai/gpt-image-2".into(),
            prompt: "cancel me".into(),
            size: None,
            quality: None,
        },
        rx,
    )
    .await
    .unwrap_err();
    assert_eq!(err, Error::Cancelled);
}

#[test]
fn corrupted_models_json_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("models.json");
    std::fs::write(&path, b"{not valid json").unwrap();
    let store = Arc::new(auth::InMemoryCredentialStore::default());
    assert!(matches!(
        roles::ModelRegistryManager::open(&path, store),
        Err(Error::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn verify_free_models_cross_checks_live_catalog() {
    let catalog = json!({
        "data": [
            {"id": "vendor/free:free", "pricing": {"prompt": "0", "completion": "0"}}
        ]
    })
    .to_string();
    let (base, source) = server(vec![format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{catalog}",
        catalog.len()
    )])
    .await;
    let cfg = serde_json::to_vec(&json!({
        "connections": [{
            "id": "or-free",
            "provider": "openrouter",
            "protocol": "compatible",
            "loopback": true,
            "free_only": true,
            "base_url": base,
            "models": [{
                "id": "vendor/free:free",
                "context_tokens": 8192,
                "output_tokens": 512,
                "price": {"input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0}
            }]
        }],
        "route": [{"connection": "or-free", "model": "vendor/free:free"}]
    }))
    .unwrap();
    let fw = ModelFramework::from_json(&cfg).unwrap();
    let verified = fw.verify_free_models("or-free").await.unwrap();
    assert_eq!(verified, vec!["vendor/free:free"]);
    source.await.unwrap();
}

#[test]
fn adding_provider_does_not_activate_inference_without_explicit_main_role() {
    let mut mgr =
        roles::ModelRegistryManager::new(Arc::new(auth::InMemoryCredentialStore::default()));
    let conn = serde_json::from_value::<ConnectionConfig>(json!({
        "id": "explicit-test",
        "protocol": "compatible",
        "loopback": true,
        "base_url": "http://127.0.0.1:11434/v1",
        "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 512}]
    }))
    .unwrap();
    mgr.add_connection(conn).unwrap();
    assert!(!mgr.has_active_route());
    assert!(matches!(
        mgr.build_framework(),
        Err(Error::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn transactional_upsert_disconnect_and_role_routing_rollback_on_failures() {
    use crate::{Runtime, RuntimePaths, client::IpcClient, ipc};
    use auth::CredentialStore;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tasselbot_protocol::{Request, Response as IpcResponse};

    struct FailingStore {
        inner: auth::InMemoryCredentialStore,
        fail_save: AtomicBool,
        fail_delete: AtomicBool,
    }
    impl FailingStore {
        fn new() -> Self {
            Self {
                inner: auth::InMemoryCredentialStore::default(),
                fail_save: AtomicBool::new(false),
                fail_delete: AtomicBool::new(false),
            }
        }
    }
    impl CredentialStore for FailingStore {
        fn save(
            &self,
            connection_id: &str,
            credential: &auth::StoredCredential,
        ) -> Result<(), Error> {
            if self.fail_save.load(Ordering::SeqCst) {
                return Err(Error::Unavailable("injected store save failure".into()));
            }
            self.inner.save(connection_id, credential)
        }
        fn load(&self, connection_id: &str) -> Result<Option<auth::StoredCredential>, Error> {
            self.inner.load(connection_id)
        }
        fn delete(&self, connection_id: &str) -> Result<(), Error> {
            if self.fail_delete.load(Ordering::SeqCst) {
                return Err(Error::Unavailable("injected store delete failure".into()));
            }
            self.inner.delete(connection_id)
        }
    }

    let (base, _source) = server(vec![]).await;
    let temp = tempfile::tempdir().unwrap();
    let paths = RuntimePaths::resolve(
        Some(temp.path().join("data")),
        Some(temp.path().join("run/s")),
    )
    .unwrap();
    let store = Arc::new(FailingStore::new());
    let runtime =
        Arc::new(Runtime::open_with_credential_store(paths.clone(), store.clone()).unwrap());
    let task = tokio::spawn(ipc::serve(runtime));
    let client = IpcClient::new(&paths);
    timeout(Duration::from_secs(3), async {
        while client.request(Request::Health).await.is_err() {
            sleep(Duration::from_millis(20)).await
        }
    })
    .await
    .unwrap();

    // 1. Invalid connection config must NOT persist credential.
    let err = client
        .request(Request::UpsertModelConnection {
            connection: json!({
                "id": "bad-conn",
                "protocol": "compatible",
                "loopback": false,
                "base_url": "http://127.0.0.1:11434/v1",
                "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 512}]
            }),
            api_key: Some("sk-must-not-be-saved".into()),
        })
        .await;
    assert!(err.is_err());
    assert_eq!(store.load("bad-conn").unwrap(), None);

    // 2. CredentialStore save failure rolls back connection registry and models.json.
    store.fail_save.store(true, Ordering::SeqCst);
    let err = client
        .request(Request::UpsertModelConnection {
            connection: json!({
                "id": "tx-conn",
                "protocol": "compatible",
                "loopback": true,
                "use_credential_store": true,
                "base_url": base,
                "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 512}]
            }),
            api_key: Some("sk-tx-secret".into()),
        })
        .await;
    assert!(err.is_err());
    store.fail_save.store(false, Ordering::SeqCst);
    let IpcResponse::ModelConnections { connections, .. } =
        client.request(Request::ListModelConnections).await.unwrap()
    else {
        panic!("expected ModelConnections");
    };
    assert!(connections.as_array().unwrap().is_empty());

    // 3. Valid upsert + SetModelRoleRouting succeeds.
    client
        .request(Request::UpsertModelConnection {
            connection: json!({
                "id": "tx-conn",
                "protocol": "compatible",
                "loopback": true,
                "use_credential_store": true,
                "base_url": base,
                "models": [{"id": "wire/model", "context_tokens": 8192, "output_tokens": 512}]
            }),
            api_key: Some("sk-tx-v1".into()),
        })
        .await
        .unwrap();
    client
        .request(Request::SetModelRoleRouting {
            roles: json!({"main": {"connection": "tx-conn", "model": "wire/model"}}),
        })
        .await
        .unwrap();

    // 4. Invalid SetModelRoleRouting rolls back and keeps existing main route intact.
    let err = client
        .request(Request::SetModelRoleRouting {
            roles: json!({"main": {"connection": "nonexistent", "model": "wire/model"}}),
        })
        .await;
    assert!(err.is_err());
    let IpcResponse::ModelRoleRouting { roles } =
        client.request(Request::GetModelRoleRouting).await.unwrap()
    else {
        panic!("expected ModelRoleRouting");
    };
    assert_eq!(roles["main"]["connection"], "tx-conn");

    // 5. Disconnect failure on CredentialStore::delete rolls back registry, roles, and models.json.
    store.fail_delete.store(true, Ordering::SeqCst);
    let err = client
        .request(Request::DisconnectModelConnection {
            connection_id: "tx-conn".into(),
        })
        .await;
    assert!(err.is_err());
    store.fail_delete.store(false, Ordering::SeqCst);
    let IpcResponse::ModelConnections { connections, roles } =
        client.request(Request::ListModelConnections).await.unwrap()
    else {
        panic!("expected ModelConnections");
    };
    assert_eq!(connections.as_array().unwrap().len(), 1);
    assert_eq!(roles["main"]["connection"], "tx-conn");

    client.request(Request::Shutdown).await.unwrap();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn free_only_generation_refuses_stale_changed_or_unreachable_catalog() {
    let free_cat = json!({
        "data": [{"id": "vendor/free:free", "pricing": {"prompt": "0", "completion": "0"}}]
    })
    .to_string();
    let paid_cat = json!({
        "data": [{"id": "vendor/free:free", "pricing": {"prompt": "0.0001", "completion": "0.0002"}}]
    })
    .to_string();
    let (base, source) = server(vec![
        // 1st complete(): catalog verified + chat completion
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{free_cat}",
            free_cat.len()
        ),
        success("free-ok-1"),
        // 2nd complete() within TTL: uses cached verification, only chat completion
        success("free-ok-2"),
        // 3rd complete() after cache expiry: catalog changed to paid -> refused before chat!
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{paid_cat}",
            paid_cat.len()
        ),
        // 4th complete() after cache expiry: catalog returns 503 -> refused before chat!
        "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string(),
    ])
    .await;
    let cfg = serde_json::to_vec(&json!({
        "connections": [{
            "id": "or-free",
            "provider": "openrouter",
            "protocol": "compatible",
            "loopback": true,
            "free_only": true,
            "base_url": base,
            "models": [{
                "id": "vendor/free:free",
                "context_tokens": 8192,
                "output_tokens": 512,
                "price": {"input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0}
            }]
        }],
        "route": [{"connection": "or-free", "model": "vendor/free:free"}],
        "retries_per_target": 0
    }))
    .unwrap();
    let fw = ModelFramework::from_json(&cfg).unwrap();
    assert_eq!(fw.complete(request()).await.unwrap().content, "free-ok-1");
    assert_eq!(fw.complete(request()).await.unwrap().content, "free-ok-2");

    fw.expire_free_cache_for_test("or-free").await;
    assert!(matches!(
        fw.complete(request()).await,
        Err(Error::InvalidRequest(_))
    ));

    fw.expire_free_cache_for_test("or-free").await;
    assert!(matches!(
        fw.complete(request()).await,
        Err(Error::Unavailable(_))
    ));

    let captured = timeout(Duration::from_secs(3), source)
        .await
        .expect("fixture did not observe the expected requests")
        .unwrap();
    assert_eq!(captured.len(), 5);
}

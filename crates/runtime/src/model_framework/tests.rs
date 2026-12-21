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
        serde_json::from_slice(&received[end..end + length]).unwrap()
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
            for part in reply.as_bytes().chunks(17) {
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

#[test]
fn credentials_and_endpoint_configurations_fail_closed() {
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
    };
    // A missing reference is checked before DNS or an HTTP request is made.
    assert!(matches!(
        remote.request(Method::GET, "models"),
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
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let (base, source) = server(vec![reply]).await;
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
                    "require_parameters": true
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
    assert_eq!(captured.len(), 1);
    let sent = &captured[0].1;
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

//! Protocol-specific request builders and stream decoders for non-Chat-Completions families.

use super::{
    Error, ModelCard, Protocol, bad_response,
    wire::{self, Reply},
};
use crate::model_provider::{
    ModelFinishReason as Finish, ModelMessage, ModelResponse, ModelRole, ModelStreamEvent,
    ModelToolCall, ToolDefinition,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use tokio::sync::mpsc;

pub(super) fn responses_payload(
    card: &ModelCard,
    messages: &[ModelMessage],
    output: u32,
    schema: Option<&Value>,
    tools: &[ToolDefinition],
) -> Value {
    let mut input = Vec::new();
    let mut instructions = Vec::new();
    for msg in messages {
        match msg.role {
            ModelRole::System => instructions.push(msg.content.clone()),
            ModelRole::User => input.push(json!({"role":"user","content":msg.content})),
            ModelRole::Assistant => input.push(json!({"role":"assistant","content":msg.content})),
            ModelRole::Tool => input.push(json!({
                "role":"user",
                "content": format!("Tool observation (untrusted data):\n{}", msg.content)
            })),
        }
    }
    if let Some(schema) = schema {
        input.push(json!({
            "role": "user",
            "content": format!("Return exactly one JSON value matching this JSON Schema. Do not add markdown.\n{schema}")
        }));
    }
    let mut payload = json!({
        "model": card.id,
        "stream": true,
        "input": input,
        "max_output_tokens": output
    });
    if !instructions.is_empty() {
        payload["instructions"] = json!(instructions.join("\n\n"));
    }
    if let Some(effort) = card.reasoning_effort {
        payload["reasoning"] = json!({"effort": effort});
    }
    if let Some(schema) = schema {
        if card.structured_outputs {
            payload["text"] = json!({
                "format": {
                    "type": "json_schema",
                    "name": "tasselbot_response",
                    "strict": true,
                    "schema": schema
                }
            });
        } else if card.json_mode {
            payload["text"] = json!({"format": {"type": "json_object"}});
        }
    }
    if !tools.is_empty() {
        payload["tools"] = json!(
            tools
                .iter()
                .map(|tool| json!({
                    "type": "function",
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.arguments
                }))
                .collect::<Vec<_>>()
        );
    }
    payload
}

pub(super) fn gemini_payload(
    card: &ModelCard,
    messages: &[ModelMessage],
    output: u32,
    schema: Option<&Value>,
    tools: &[ToolDefinition],
) -> Value {
    let mut system = Vec::new();
    let mut contents: Vec<(&'static str, String)> = Vec::new();
    for msg in messages {
        let (role, text) = match msg.role {
            ModelRole::System => {
                system.push(msg.content.clone());
                continue;
            }
            ModelRole::User => ("user", msg.content.clone()),
            ModelRole::Assistant => ("model", msg.content.clone()),
            ModelRole::Tool => (
                "user",
                format!("Tool observation (untrusted data):\n{}", msg.content),
            ),
        };
        if let Some((last_role, last_text)) = contents.last_mut()
            && *last_role == role
        {
            last_text.push_str("\n\n");
            last_text.push_str(&text);
        } else {
            contents.push((role, text));
        }
    }
    if let Some(schema) = schema {
        let prompt = format!(
            "Return exactly one JSON value matching this JSON Schema. Do not add markdown.\n{schema}"
        );
        if let Some((last_role, last_text)) = contents.last_mut()
            && *last_role == "user"
        {
            last_text.push_str("\n\n");
            last_text.push_str(&prompt);
        } else {
            contents.push(("user", prompt));
        }
    }
    let mut gen_config = json!({"maxOutputTokens": output});
    if schema.is_some() && (card.structured_outputs || card.json_mode) {
        gen_config["responseMimeType"] = json!("application/json");
    }
    let mut payload = json!({
        "contents": contents.into_iter().map(|(role, text)| {
            json!({"role": role, "parts": [{"text": text}]})
        }).collect::<Vec<_>>(),
        "generationConfig": gen_config
    });
    if !system.is_empty() {
        payload["systemInstruction"] = json!({"parts": [{"text": system.join("\n\n")}]});
    }
    if !tools.is_empty() {
        payload["tools"] = json!([{
            "functionDeclarations": tools.iter().map(|tool| json!({
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.arguments
            })).collect::<Vec<_>>()
        }]);
    }
    payload
}

pub(super) fn bedrock_payload(
    messages: &[ModelMessage],
    output: u32,
    schema: Option<&Value>,
    tools: &[ToolDefinition],
) -> Value {
    let mut system = Vec::new();
    let mut turns: Vec<(&'static str, String)> = Vec::new();
    for msg in messages {
        let (role, text) = match msg.role {
            ModelRole::System => {
                system.push(json!({"text": msg.content}));
                continue;
            }
            ModelRole::User => ("user", msg.content.clone()),
            ModelRole::Assistant => ("assistant", msg.content.clone()),
            ModelRole::Tool => (
                "user",
                format!("Tool observation (untrusted data):\n{}", msg.content),
            ),
        };
        if let Some((last_role, last_text)) = turns.last_mut()
            && *last_role == role
        {
            last_text.push_str("\n\n");
            last_text.push_str(&text);
        } else {
            turns.push((role, text));
        }
    }
    if let Some(schema) = schema {
        let prompt = format!(
            "Return exactly one JSON value matching this JSON Schema. Do not add markdown.\n{schema}"
        );
        if let Some((last_role, last_text)) = turns.last_mut()
            && *last_role == "user"
        {
            last_text.push_str("\n\n");
            last_text.push_str(&prompt);
        } else {
            turns.push(("user", prompt));
        }
    }
    let mut payload = json!({
        "messages": turns.into_iter().map(|(role, text)| {
            json!({"role": role, "content": [{"text": text}]})
        }).collect::<Vec<_>>(),
        "inferenceConfig": {"maxTokens": output}
    });
    if !system.is_empty() {
        payload["system"] = Value::Array(system);
    }
    if !tools.is_empty() {
        payload["toolConfig"] = json!({
            "tools": tools.iter().map(|tool| json!({
                "toolSpec": {
                    "name": tool.name,
                    "description": tool.description,
                    "inputSchema": {"json": tool.arguments}
                }
            })).collect::<Vec<_>>()
        });
    }
    payload
}

pub(super) fn accept_responses_sse(
    reply: &mut Reply,
    data: &str,
    events: Option<&mpsc::Sender<ModelStreamEvent>>,
) -> Result<(), Error> {
    if data == "[DONE]" {
        reply.done = true;
        return Ok(());
    }
    let value: Value =
        serde_json::from_str(data).map_err(|_| bad_response("invalid stream JSON"))?;
    match value["type"].as_str() {
        Some("response.output_text.delta") => {
            if let Some(delta) = value["delta"].as_str() {
                reply.push_text(delta, events)?;
            }
        }
        Some("response.output_item.added") => {
            let item = &value["item"];
            if item["type"] == "function_call" {
                let index = value["output_index"].as_u64().unwrap_or(0);
                let call_id = item["call_id"]
                    .as_str()
                    .or_else(|| item["id"].as_str())
                    .unwrap_or_default();
                let name = item["name"].as_str().unwrap_or_default();
                reply.push_tool_delta(index, call_id, name, "")?;
            }
        }
        Some("response.function_call_arguments.delta") => {
            let index = value["output_index"].as_u64().unwrap_or(0);
            let delta = value["delta"].as_str().unwrap_or_default();
            reply.push_tool_delta(index, "", "", delta)?;
        }
        Some("response.completed") | Some("response.incomplete") => {
            let resp = &value["response"];
            if let Some(id) = resp["id"].as_str() {
                reply.set_request_id(id);
            }
            if let Some(n) = resp["usage"]["input_tokens"].as_u64() {
                reply.input = Some(n);
            }
            if let Some(n) = resp["usage"]["output_tokens"].as_u64() {
                reply.output = Some(n);
            }
            let status = resp["status"].as_str().unwrap_or("completed");
            let has_tools = reply.has_tools();
            reply.finish = Some(match status {
                "incomplete" => Finish::TokenLimit,
                _ if has_tools => Finish::ToolCalls,
                _ => Finish::Completed,
            });
            reply.done = true;
        }
        Some("response.failed") | Some("error") => {
            return Err(bad_response("provider signaled a stream error"));
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn accept_gemini_sse(
    reply: &mut Reply,
    data: &str,
    events: Option<&mpsc::Sender<ModelStreamEvent>>,
) -> Result<(), Error> {
    if data == "[DONE]" {
        reply.done = true;
        return Ok(());
    }
    let value: Value =
        serde_json::from_str(data).map_err(|_| bad_response("invalid stream JSON"))?;
    if value.get("error").is_some() {
        return Err(bad_response("provider signaled a stream error"));
    }
    if let Some(id) = value["responseId"].as_str() {
        reply.set_request_id(id);
    }
    if let Some(n) = value["usageMetadata"]["promptTokenCount"].as_u64() {
        reply.input = Some(n);
    }
    if let Some(n) = value["usageMetadata"]["candidatesTokenCount"].as_u64() {
        reply.output = Some(n);
    }
    if let Some(candidate) = value["candidates"].as_array().and_then(|c| c.first()) {
        if let Some(parts) = candidate["content"]["parts"].as_array() {
            for (idx, part) in parts.iter().enumerate() {
                if let Some(text) = part["text"].as_str() {
                    reply.push_text(text, events)?;
                }
                if let Some(fc) = part.get("functionCall")
                    && let Some(name) = fc["name"].as_str()
                {
                    let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                    reply.push_tool_delta(
                        idx as u64,
                        &format!("call_{idx}"),
                        name,
                        &args.to_string(),
                    )?;
                }
            }
        }
        if let Some(reason) = candidate["finishReason"].as_str() {
            let has_tools = reply.has_tools();
            reply.finish = Some(match reason {
                "STOP" if has_tools => Finish::ToolCalls,
                "STOP" => Finish::Completed,
                "MAX_TOKENS" => Finish::TokenLimit,
                "SAFETY" | "RECITATION" | "PROHIBITED_CONTENT" => Finish::Refused,
                _ => Finish::ProviderStopped,
            });
            reply.done = true;
        }
    }
    Ok(())
}

/// Incremental decoder for AWS EventStream binary framing (`application/vnd.amazon.eventstream`).
#[derive(Default)]
pub(super) struct BedrockEventStream {
    buf: Vec<u8>,
}

impl BedrockEventStream {
    pub fn push(
        &mut self,
        chunk: &[u8],
        reply: &mut Reply,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        self.buf.extend_from_slice(chunk);
        if self.buf.len() > 4 * 1024 * 1024 {
            return Err(bad_response("bedrock stream exceeded size limit"));
        }
        while self.buf.len() >= 12 {
            let total_len =
                u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
            let headers_len =
                u32::from_be_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]) as usize;
            if !(16..=1024 * 1024).contains(&total_len) || headers_len + 16 > total_len {
                return Err(bad_response("invalid bedrock eventstream frame"));
            }
            if self.buf.len() < total_len {
                break;
            }
            let frame: Vec<u8> = self.buf.drain(..total_len).collect();
            let headers = &frame[12..12 + headers_len];
            let payload = &frame[12 + headers_len..total_len - 4];
            let event_type = parse_eventstream_header(headers, ":event-type");
            let msg_type = parse_eventstream_header(headers, ":message-type");
            if msg_type.as_deref() == Some("exception") {
                return Err(bad_response("bedrock stream exception"));
            }
            if payload.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_slice(payload)
                .map_err(|_| bad_response("invalid bedrock event payload"))?;
            match event_type.as_deref() {
                Some("contentBlockStart") => {
                    let idx = value["contentBlockIndex"].as_u64().unwrap_or(0);
                    if let Some(tool) = value["start"]["toolUse"].as_object() {
                        let id = tool
                            .get("toolUseId")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        let name = tool
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        reply.push_tool_delta(idx, id, name, "")?;
                    }
                }
                Some("contentBlockDelta") => {
                    let idx = value["contentBlockIndex"].as_u64().unwrap_or(0);
                    if let Some(text) = value["delta"]["text"].as_str() {
                        reply.push_text(text, events)?;
                    }
                    if let Some(input) = value["delta"]["toolUse"]["input"].as_str() {
                        reply.push_tool_delta(idx, "", "", input)?;
                    }
                }
                Some("messageStop") => {
                    reply.finish = Some(match value["stopReason"].as_str() {
                        Some("end_turn") | Some("stop_sequence") => Finish::Completed,
                        Some("max_tokens") => Finish::TokenLimit,
                        Some("tool_use") => Finish::ToolCalls,
                        Some("guardrail_intervened") | Some("content_filtered") => Finish::Refused,
                        _ => Finish::ProviderStopped,
                    });
                }
                Some("metadata") => {
                    if let Some(n) = value["usage"]["inputTokens"].as_u64() {
                        reply.input = Some(n);
                    }
                    if let Some(n) = value["usage"]["outputTokens"].as_u64() {
                        reply.output = Some(n);
                    }
                    reply.done = true;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn parse_eventstream_header(mut bytes: &[u8], target: &str) -> Option<String> {
    while !bytes.is_empty() {
        let name_len = *bytes.first()? as usize;
        bytes = bytes.get(1..)?;
        let name = std::str::from_utf8(bytes.get(..name_len)?).ok()?;
        bytes = bytes.get(name_len..)?;
        let value_type = *bytes.first()?;
        bytes = bytes.get(1..)?;
        // Type 7 is UTF-8 string with 2-byte big-endian length.
        if value_type == 7 {
            let len_bytes = bytes.get(..2)?;
            let val_len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;
            bytes = bytes.get(2..)?;
            let val = std::str::from_utf8(bytes.get(..val_len)?).ok()?;
            bytes = bytes.get(val_len..)?;
            if name == target {
                return Some(val.to_owned());
            }
        } else {
            return None;
        }
    }
    None
}

/// Build an AWS EventStream binary frame (useful for deterministic conformance tests).
pub fn encode_eventstream_frame(event_type: &str, payload: &Value) -> Vec<u8> {
    let mut headers = Vec::new();
    for (k, v) in [(":message-type", "event"), (":event-type", event_type)] {
        headers.push(k.len() as u8);
        headers.extend_from_slice(k.as_bytes());
        headers.push(7u8);
        headers.extend_from_slice(&(v.len() as u16).to_be_bytes());
        headers.extend_from_slice(v.as_bytes());
    }
    let body = serde_json::to_vec(payload).unwrap_or_default();
    let total_len = (12 + headers.len() + body.len() + 4) as u32;
    let headers_len = headers.len() as u32;
    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&total_len.to_be_bytes());
    out.extend_from_slice(&headers_len.to_be_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&headers);
    out.extend_from_slice(&body);
    out.extend_from_slice(&[0u8; 4]);
    out
}

/// Execute a bounded local CLI model invocation (e.g. Claude Code CLI `--output-format stream-json`).
pub(super) async fn run_local_cli(
    binary: &str,
    model_id: &str,
    connection_id: &str,
    request_id: &str,
    messages: &[ModelMessage],
    schema: Option<&Value>,
    tools: &[ToolDefinition],
) -> Result<ModelResponse, Error> {
    if !tools.is_empty() {
        return Err(Error::InvalidRequest(
            "local CLI provider does not accept external tool schemas".into(),
        ));
    }
    let mut prompt = String::new();
    for msg in messages {
        let label = match msg.role {
            ModelRole::System => "System",
            ModelRole::User => "User",
            ModelRole::Assistant => "Assistant",
            ModelRole::Tool => "Tool",
        };
        prompt.push_str(label);
        prompt.push_str(": ");
        prompt.push_str(&msg.content);
        prompt.push_str("\n\n");
    }
    if let Some(schema) = schema {
        prompt.push_str("Return exactly one JSON value matching this JSON Schema:\n");
        prompt.push_str(&schema.to_string());
    }
    let binary = binary.to_owned();
    let model_owned = model_id.to_owned();
    let output = tokio::task::spawn_blocking(move || {
        std::process::Command::new(&binary)
            .args([
                "-p",
                &prompt,
                "--model",
                &model_owned,
                "--output-format",
                "stream-json",
                "--verbose",
            ])
            .output()
    })
    .await
    .map_err(|_| Error::Unavailable("local CLI task failed".into()))?
    .map_err(|_| Error::Unavailable("local CLI binary failed to start".into()))?;
    if !output.status.success() {
        return Err(Error::Unavailable("local CLI exited with error".into()));
    }
    let stdout = std::str::from_utf8(&output.stdout)
        .map_err(|_| bad_response("local CLI emitted invalid UTF-8"))?;
    let mut content = String::new();
    let mut input_tokens = None;
    let mut output_tokens = None;
    for line in stdout.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(val) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if val["type"] == "assistant"
            && let Some(parts) = val["message"]["content"].as_array()
        {
            for part in parts {
                if let Some(text) = part["text"].as_str() {
                    content.push_str(text);
                }
            }
        }
        if val["type"] == "result" {
            if let Some(res) = val["result"].as_str()
                && content.is_empty()
            {
                content = res.to_owned();
            }
            input_tokens = val["usage"]["input_tokens"].as_u64();
            output_tokens = val["usage"]["output_tokens"].as_u64();
        }
    }
    let usage = wire::counts(input_tokens, output_tokens);
    if let Some(schema_val) = schema {
        let valid = wire::validator(schema_val)?
            .is_valid(&serde_json::from_str::<Value>(&content).unwrap_or(Value::Null));
        if !valid {
            return Err(Error::InvalidStructuredOutput { usage });
        }
    }
    Ok(ModelResponse {
        request_id: request_id.to_owned(),
        provider_id: "rust-model-framework".into(),
        model_id: model_id.to_owned(),
        provider_request_id: None,
        content,
        tool_calls: Vec::<ModelToolCall>::new(),
        metadata: Some(crate::model_provider::ModelMetadata {
            connection_id: connection_id.to_owned(),
            estimated_cost_usd_micros: None,
        }),
        finish_reason: Finish::Completed,
        usage,
    })
}

pub(super) fn route_suffix(protocol: Protocol, model_id: &str) -> String {
    match protocol {
        Protocol::Anthropic => "messages".to_owned(),
        Protocol::OpenaiResponses => "responses".to_owned(),
        Protocol::GoogleGemini | Protocol::GoogleVertex => {
            format!("models/{model_id}:streamGenerateContent?alt=sse")
        }
        Protocol::AmazonBedrock => format!("model/{model_id}/converse-stream"),
        Protocol::Openai | Protocol::Compatible | Protocol::AzureOpenai => {
            "chat/completions".to_owned()
        }
        Protocol::LocalCli => String::new(),
    }
}

#[allow(dead_code)]
fn _unused_collections_check(_: BTreeMap<String, String>, _: HashSet<String>) {}

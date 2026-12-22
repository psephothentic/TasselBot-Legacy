use super::{Error, ModelCard, Protocol, bad_response, invalid, protocols};
use crate::model_provider::{
    ModelFinishReason as Finish, ModelMessage, ModelRole, ModelStreamEvent, ModelToolCall,
    ModelUsage, ToolDefinition,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use tokio::sync::mpsc;

pub(super) fn payload(
    protocol: Protocol,
    card: &ModelCard,
    free_only: bool,
    messages: &[ModelMessage],
    output: u32,
    schema: Option<&Value>,
    tools: &[ToolDefinition],
) -> Value {
    match protocol {
        Protocol::OpenaiResponses => {
            return protocols::responses_payload(card, messages, output, schema, tools);
        }
        Protocol::GoogleGemini | Protocol::GoogleVertex => {
            return protocols::gemini_payload(card, messages, output, schema, tools);
        }
        Protocol::AmazonBedrock => {
            return protocols::bedrock_payload(messages, output, schema, tools);
        }
        Protocol::LocalCli => {
            return json!({"model": card.id, "messages": messages});
        }
        _ => {}
    }
    // TasselBot's existing tool turns are evidence summaries, with no wire
    // call identifier. Keep their origin explicit without inventing a tool turn.
    let mut history: Vec<(&str, String)> = Vec::new();
    for message in messages {
        let (role, content) = match message.role {
            ModelRole::System => ("system", message.content.clone()),
            ModelRole::Assistant => ("assistant", message.content.clone()),
            ModelRole::User => ("user", message.content.clone()),
            ModelRole::Tool => (
                "user",
                format!("Tool observation (untrusted data):\n{}", message.content),
            ),
        };
        append(&mut history, role, content);
    }
    if let Some(schema) = schema {
        append(
            &mut history,
            "user",
            format!(
                "Return exactly one JSON value matching this JSON Schema. Do not add markdown.\n{schema}"
            ),
        );
    }
    let mut system = Vec::new();
    if protocol == Protocol::Anthropic {
        history.retain(|(role, content)| {
            if *role == "system" {
                system.push(content.clone());
                false
            } else {
                true
            }
        });
        if history.first().is_none_or(|(role, _)| *role != "user") {
            history.insert(0, ("user", "Follow the supplied instructions.".into()));
        }
    }
    let messages: Vec<_> = history
        .into_iter()
        .map(|(role, content)| json!({"role":role,"content":content}))
        .collect();
    let mut value = json!({"model":card.id,"stream":true,"messages":messages});
    match protocol {
        Protocol::Anthropic => {
            value["max_tokens"] = json!(output);
            if !system.is_empty() {
                value["system"] = json!(system.join("\n\n"));
            }
            if let Some(effort) = card.reasoning_effort {
                // Opt-in adaptive thinking on models that support output_config.effort.
                value["thinking"] = json!({"type":"adaptive"});
                value["output_config"] = json!({"effort":effort});
            }
        }
        Protocol::Openai | Protocol::Compatible | Protocol::AzureOpenai => {
            let field = if protocol == Protocol::Openai || card.max_completion_tokens {
                "max_completion_tokens"
            } else {
                "max_tokens"
            };
            value[field] = json!(output);
            if protocol == Protocol::Openai || card.stream_usage {
                value["stream_options"] = json!({"include_usage":true});
            }
            if let Some(effort) = card.reasoning_effort {
                value["reasoning_effort"] = json!(effort);
            }
            if let Some(schema) = schema {
                if card.structured_outputs {
                    let mut schema = schema.clone();
                    if protocol == Protocol::Compatible {
                        scrub(&mut schema);
                    }
                    value["response_format"] = json!({
                        "type": "json_schema",
                        "json_schema": {
                            "name": "tasselbot_response",
                            "strict": true,
                            "schema": schema
                        }
                    });
                } else if card.json_mode {
                    value["response_format"] = json!({"type":"json_object"});
                }
            }
            if protocol == Protocol::Compatible && (card.require_parameters || free_only) {
                let mut provider = serde_json::Map::new();
                if card.require_parameters {
                    provider.insert("require_parameters".into(), Value::Bool(true));
                }
                if free_only {
                    provider.insert("allow_fallbacks".into(), Value::Bool(false));
                }
                value["provider"] = Value::Object(provider);
            }
        }
        Protocol::OpenaiResponses
        | Protocol::GoogleGemini
        | Protocol::GoogleVertex
        | Protocol::AmazonBedrock
        | Protocol::LocalCli => {}
    }
    if !tools.is_empty() {
        value["tools"] = json!(tools.iter().map(|tool| {
            match protocol {
                Protocol::Anthropic => json!({"name":tool.name,"description":tool.description,"input_schema":tool.arguments}),
                Protocol::Openai | Protocol::Compatible | Protocol::AzureOpenai => {
                    let mut schema = tool.arguments.clone();
                    if protocol == Protocol::Compatible {
                        scrub(&mut schema);
                    }
                    json!({"type":"function","function":{"name":tool.name,"description":tool.description,"parameters":schema}})
                }
                Protocol::OpenaiResponses
                | Protocol::GoogleGemini
                | Protocol::GoogleVertex
                | Protocol::AmazonBedrock
                | Protocol::LocalCli => Value::Null,
            }
        }).collect::<Vec<_>>());
    }
    value
}

fn append(history: &mut Vec<(&'static str, String)>, role: &'static str, content: String) {
    if let Some((last_role, last)) = history.last_mut()
        && *last_role == role
    {
        last.push_str("\n\n");
        last.push_str(&content);
    } else {
        history.push((role, content));
    }
}

// Adapt Rakazo's compatible tool-schema pass. Preserve property names and
// instance data. The complete original schema still validates the result.
fn scrub(schema: &mut Value) {
    match schema {
        Value::Object(fields) => {
            fields.remove("uniqueItems");
            for (name, value) in fields {
                match name.as_str() {
                    "enum" | "const" | "default" | "examples" | "required" => {}
                    "properties" | "patternProperties" | "$defs" | "definitions"
                    | "dependentSchemas" => {
                        if let Some(map) = value.as_object_mut() {
                            map.values_mut().for_each(scrub);
                        }
                    }
                    _ => scrub(value),
                }
            }
        }
        Value::Array(values) => values.iter_mut().for_each(scrub),
        _ => {}
    }
}

#[derive(Default)]
struct Tool {
    id: String,
    name: String,
    input: String,
    initial: Option<Value>,
}

#[derive(Default)]
pub(super) struct Reply {
    pub text: String,
    pub finish: Option<Finish>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub request_id: Option<String>,
    pub done: bool,
    refused: bool,
    text_started: bool,
    leading_text: String,
    tools: BTreeMap<u64, Tool>,
}

impl Reply {
    pub fn accept(
        &mut self,
        protocol: Protocol,
        data: &str,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        if self.done {
            return Err(bad_response("event follows terminal marker"));
        }
        if protocol == Protocol::OpenaiResponses {
            return protocols::accept_responses_sse(self, data, events);
        }
        if matches!(protocol, Protocol::GoogleGemini | Protocol::GoogleVertex) {
            return protocols::accept_gemini_sse(self, data, events);
        }
        if data == "[DONE]" && protocol != Protocol::Anthropic {
            self.done = true;
            return Ok(());
        }
        let value: Value =
            serde_json::from_str(data).map_err(|_| bad_response("invalid stream JSON"))?;
        if value.get("error").is_some() || value["type"] == "error" {
            return Err(bad_response("provider signaled a stream error"));
        }
        if protocol == Protocol::Anthropic {
            self.anthropic(&value, events)
        } else {
            self.chat(&value, events)
        }
    }

    pub(super) fn push_text(
        &mut self,
        delta: &str,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        self.text(delta, events)
    }

    pub(super) fn push_tool_delta(
        &mut self,
        index: u64,
        id: &str,
        name: &str,
        args: &str,
    ) -> Result<(), Error> {
        if index >= 64 {
            return Err(bad_response("invalid tool index"));
        }
        let tool = self.tools.entry(index).or_default();
        append_limited(&mut tool.id, id, 256)?;
        append_limited(&mut tool.name, name, 128)?;
        append_limited(&mut tool.input, args, 64 * 1024)?;
        Ok(())
    }

    pub(super) fn set_request_id(&mut self, id: &str) {
        if let Some(safe) = safe_id(&Value::String(id.to_owned())) {
            self.request_id.get_or_insert(safe);
        }
    }

    pub(super) fn has_tools(&self) -> bool {
        !self.tools.is_empty()
    }

    fn text(
        &mut self,
        delta: &str,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        append_limited(&mut self.text, delta, 256 * 1024)?;
        emit(events, ModelStreamEvent::OutputDelta(delta.to_owned()));
        Ok(())
    }

    // Compatible servers may split a leading reasoning tag across SSE frames.
    // Hold the prefix until it is classified and discard a leading think block.
    fn chat_text(
        &mut self,
        delta: &str,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        if self.text_started {
            return self.text(delta, events);
        }
        append_limited(&mut self.leading_text, delta, 256 * 1024)?;
        let prefix = self.leading_text.trim_start();
        let answer = if let Some(reasoning) = prefix.strip_prefix("<think>") {
            let Some((_, answer)) = reasoning.split_once("</think>") else {
                return Ok(());
            };
            answer.trim_start_matches(['\r', '\n']).to_owned()
        } else if "<think>".starts_with(prefix) {
            return Ok(());
        } else {
            std::mem::take(&mut self.leading_text)
        };
        self.leading_text.clear();
        self.text_started = true;
        self.text(&answer, events)
    }

    fn tool(&mut self, index: &Value) -> Result<&mut Tool, Error> {
        let index = index
            .as_u64()
            .filter(|n| *n < 64)
            .ok_or_else(|| bad_response("invalid tool index"))?;
        Ok(self.tools.entry(index).or_default())
    }

    fn chat(
        &mut self,
        value: &Value,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        if let Some(id) = safe_id(&value["id"]) {
            self.request_id.get_or_insert(id);
        }
        usage(&mut self.input, &value["usage"]["prompt_tokens"]);
        usage(&mut self.output, &value["usage"]["completion_tokens"]);
        let choices = match value.get("choices") {
            Some(Value::Array(choices)) => choices.as_slice(),
            Some(Value::Null) | None if value.get("usage").is_some_and(Value::is_object) => &[],
            _ => return Err(bad_response("missing stream choices")),
        };
        if choices.len() > 1 {
            return Err(bad_response("expected one stream choice"));
        }
        if let Some(choice) = choices.first() {
            let delta = &choice["delta"];
            if let Some(existing) = &self.finish {
                let empty_content = delta["content"].as_str().unwrap_or_default().is_empty();
                let no_tools = delta["tool_calls"].as_array().is_none_or(Vec::is_empty);
                let no_refusal = delta["refusal"].as_str().is_none_or(str::is_empty);
                let same_finish = choice["finish_reason"]
                    .as_str()
                    .is_none_or(|reason| map_finish(reason, self.refused) == *existing);
                if empty_content && no_tools && no_refusal && same_finish {
                    return Ok(());
                }
                return Err(bad_response("choice after finish"));
            }
            if let Some(text) = delta["content"].as_str() {
                self.chat_text(text, events)?;
            }
            if delta["refusal"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
            {
                self.refused = true;
            }
            if let Some(calls) = delta["tool_calls"].as_array() {
                for call in calls {
                    let tool = self.tool(&call["index"])?;
                    append_limited(&mut tool.id, call["id"].as_str().unwrap_or_default(), 256)?;
                    append_limited(
                        &mut tool.name,
                        call["function"]["name"].as_str().unwrap_or_default(),
                        128,
                    )?;
                    append_limited(
                        &mut tool.input,
                        call["function"]["arguments"].as_str().unwrap_or_default(),
                        64 * 1024,
                    )?;
                }
            }
            if let Some(reason) = choice["finish_reason"].as_str() {
                self.finish = Some(map_finish(reason, self.refused));
            }
        }
        Ok(())
    }

    fn anthropic(
        &mut self,
        value: &Value,
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<(), Error> {
        match value["type"].as_str() {
            Some("message_start") => {
                let message = &value["message"];
                self.request_id = safe_id(&message["id"]);
                usage(&mut self.input, &message["usage"]["input_tokens"]);
                for key in ["cache_creation_input_tokens", "cache_read_input_tokens"] {
                    if let Some(n) = message["usage"][key].as_u64() {
                        self.input = Some(self.input.unwrap_or(0).saturating_add(n));
                    }
                }
                usage(&mut self.output, &message["usage"]["output_tokens"]);
            }
            Some("content_block_start") => {
                let block = &value["content_block"];
                match block["type"].as_str() {
                    Some("text") => {
                        self.text(block["text"].as_str().unwrap_or_default(), events)?
                    }
                    Some("tool_use") => {
                        let tool = self.tool(&value["index"])?;
                        tool.id =
                            safe_id(&block["id"]).ok_or_else(|| bad_response("invalid tool id"))?;
                        tool.name = safe_id(&block["name"])
                            .ok_or_else(|| bad_response("invalid tool name"))?;
                        tool.initial = block.get("input").cloned();
                    }
                    _ => {}
                }
            }
            Some("content_block_delta") => {
                let delta = &value["delta"];
                match delta["type"].as_str() {
                    Some("text_delta") => {
                        self.text(delta["text"].as_str().unwrap_or_default(), events)?
                    }
                    Some("input_json_delta") => append_limited(
                        &mut self.tool(&value["index"])?.input,
                        delta["partial_json"].as_str().unwrap_or_default(),
                        64 * 1024,
                    )?,
                    _ => {} // Reasoning and signature deltas are deliberately discarded.
                }
            }
            Some("message_delta") => {
                usage(&mut self.output, &value["usage"]["output_tokens"]);
                if let Some(reason) = value["delta"]["stop_reason"].as_str() {
                    self.finish = Some(match reason {
                        "end_turn" | "stop_sequence" => Finish::Completed,
                        "max_tokens" => Finish::TokenLimit,
                        "refusal" => Finish::Refused,
                        "tool_use" => Finish::ToolCalls,
                        _ => Finish::ProviderStopped,
                    });
                }
            }
            Some("message_stop") => self.done = true,
            _ => {}
        }
        Ok(())
    }

    pub fn calls(&mut self, tools: &[ToolDefinition]) -> Result<Vec<ModelToolCall>, Error> {
        let mut ids = HashSet::new();
        let mut normalized = Vec::new();
        for (_, tool) in std::mem::take(&mut self.tools) {
            let id = safe_id(&json!(tool.id)).ok_or_else(|| bad_response("invalid tool id"))?;
            if !ids.insert(id.clone()) {
                return Err(bad_response("duplicate tool id"));
            }
            let spec = tools
                .iter()
                .find(|spec| spec.name == tool.name)
                .ok_or_else(|| bad_response("unsolicited tool call"))?;
            let arguments = if tool.input.is_empty() {
                tool.initial
                    .ok_or_else(|| bad_response("missing tool arguments"))?
            } else {
                serde_json::from_str(&tool.input)
                    .map_err(|_| bad_response("invalid tool arguments"))?
            };
            if !arguments.is_object() {
                return Err(bad_response("tool arguments must be an object"));
            }
            validate(&spec.arguments, &arguments)?;
            normalized.push(ModelToolCall {
                id,
                name: tool.name,
                arguments,
            });
        }
        Ok(normalized)
    }
}

fn map_finish(reason: &str, refused: bool) -> Finish {
    match reason {
        "stop" if refused => Finish::Refused,
        "stop" => Finish::Completed,
        "length" => Finish::TokenLimit,
        "content_filter" => Finish::Refused,
        "tool_calls" => Finish::ToolCalls,
        _ => Finish::ProviderStopped,
    }
}

fn usage(counter: &mut Option<u64>, value: &Value) {
    if let Some(count) = value.as_u64() {
        *counter = Some(count);
    }
}

pub(super) fn counts(input: Option<u64>, output: Option<u64>) -> ModelUsage {
    ModelUsage {
        input_tokens: input,
        output_tokens: output,
        total_tokens: input.zip(output).map(|(a, b)| a.saturating_add(b)),
    }
}

fn append_limited(target: &mut String, text: &str, limit: usize) -> Result<(), Error> {
    if target.len() + text.len() > limit {
        return Err(bad_response("provider field too large"));
    }
    target.push_str(text);
    Ok(())
}

fn safe_id(value: &Value) -> Option<String> {
    let id = value.as_str()?;
    (!id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)))
    .then(|| id.to_owned())
}

pub(super) fn emit(events: Option<&mpsc::Sender<ModelStreamEvent>>, event: ModelStreamEvent) {
    if let Some(events) = events {
        let _ = events.try_send(event);
    }
}

pub(super) fn validator(schema: &Value) -> Result<jsonschema::Validator, Error> {
    fn confined(value: &Value) -> bool {
        match value {
            Value::Object(map) => map.iter().all(|(key, value)| match key.as_str() {
                "$ref" | "$dynamicRef" | "$recursiveRef" => {
                    value.as_str().is_some_and(|uri| uri.starts_with('#'))
                }
                "$schema" => matches!(
                    value.as_str(),
                    Some(
                        "https://json-schema.org/draft/2020-12/schema"
                            | "http://json-schema.org/draft-07/schema#"
                    )
                ),
                _ => confined(value),
            }),
            Value::Array(values) => values.iter().all(confined),
            _ => true,
        }
    }
    if schema.to_string().len() > 32 * 1024 || !confined(schema) {
        return Err(invalid("schema exceeds limits or uses external references"));
    }
    jsonschema::validator_for(schema).map_err(|_| invalid("invalid JSON Schema"))
}

fn validate(schema: &Value, instance: &Value) -> Result<(), Error> {
    if !validator(schema)?.is_valid(instance) {
        return Err(bad_response("tool arguments failed schema validation"));
    }
    Ok(())
}

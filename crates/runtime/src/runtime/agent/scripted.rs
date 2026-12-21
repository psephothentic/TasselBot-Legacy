use super::*;

/// A deterministic context-driven fixture. No inference or external transport.
pub struct ScriptedModel;
impl ModelProvider for ScriptedModel {
    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            provider_id: "scripted".into(),
            provider_version: "1".into(),
            model_ids: vec!["marker-fixture".into()],
            max_context_tokens: Some(32768),
            max_output_tokens: Some(1024),
            structured_output: true,
            tool_call_output: true,
            streaming_output: false,
        }
    }

    fn complete(&self, request: ModelRequest) -> ModelFuture<'_> {
        Box::pin(async move {
            let invalid = || ModelProviderError::InvalidRequest("missing marker context".into());
            let context: Value =
                serde_json::from_str(&request.messages.get(2).ok_or_else(invalid)?.content)
                    .map_err(|_| invalid())?;
            let markers = context["markers"].as_array().ok_or_else(invalid)?;
            let decision = match request.purpose {
                ModelPurpose::Plan if context["approach"].is_null() => {
                    let request = context["objective"].as_str().ok_or_else(invalid)?;
                    let approach = if markers.len() == 1 {
                        Approach::Direct
                    } else if request.to_ascii_lowercase().contains("independent markers") {
                        Approach::Independent
                    } else {
                        Approach::Ordered
                    };
                    Decision::Interpret { approach }
                }
                ModelPurpose::Plan => Decision::Plan {
                    steps: (0..markers.len())
                        .map(|criterion| Step {
                            criterion,
                            requires: if context["approach"] == "ordered" {
                                criterion.checked_sub(1).into_iter().collect()
                            } else {
                                Vec::new()
                            },
                        })
                        .collect(),
                },
                ModelPurpose::Act => {
                    let criterion = context["ready"][0].as_u64().ok_or_else(invalid)? as usize;
                    let message = markers
                        .get(criterion)
                        .and_then(Value::as_str)
                        .ok_or_else(invalid)?
                        .to_owned();
                    Decision::Call {
                        call: ToolCall {
                            tool: DEMO_TOOL_ID.into(),
                            criterion,
                            message,
                        },
                    }
                }
                ModelPurpose::Verify => Decision::Verify {
                    satisfied: context["verified"]
                        .as_array()
                        .is_some_and(|v| v.len() == markers.len()),
                },
                _ => Decision::Blocked,
            };
            let content = json!(decision).to_string();
            Ok(ModelResponse {
                request_id: request.request_id,
                provider_id: "scripted".into(),
                model_id: "marker-fixture".into(),
                provider_request_id: None,
                content,
                tool_calls: Vec::new(),
                metadata: None,
                finish_reason: ModelFinishReason::Completed,
                usage: ModelUsage {
                    input_tokens: None,
                    output_tokens: None,
                    total_tokens: None,
                },
            })
        })
    }
}

use std::{env, ffi::OsString, path::PathBuf};
use tasselbot_protocol::{
    ConversationCursor, MessagePart, RepeatMode, Request, Response, TeammateProfile,
};
use tasselbot_runtime::{RuntimePaths, client::IpcClient};
use tauri::State;

struct RuntimeBridge {
    client: Option<IpcClient>,
    path_error: Option<String>,
}

impl RuntimeBridge {
    fn new() -> Self {
        match resolve_runtime_paths() {
            Ok(paths) => Self {
                client: Some(IpcClient::new(&paths)),
                path_error: None,
            },
            Err(error) => Self {
                client: None,
                path_error: Some(error),
            },
        }
    }

    fn client(&self) -> Result<&IpcClient, String> {
        self.client.as_ref().ok_or_else(|| {
            self.path_error
                .clone()
                .unwrap_or_else(|| "The local runtime path is unavailable.".into())
        })
    }
}

fn configured_path(key: &str, packaged: Option<&str>) -> Option<PathBuf> {
    env::var_os(key)
        .or_else(|| packaged.map(OsString::from))
        .map(PathBuf::from)
}

fn resolve_runtime_paths() -> Result<RuntimePaths, String> {
    RuntimePaths::resolve_with_runtime_dir(
        configured_path("TASSELBOT_DATA_DIR", option_env!("TASSELBOT_DATA_DIR")),
        configured_path("TASSELBOT_RUNTIME_DIR", option_env!("TASSELBOT_RUNTIME_DIR")),
        configured_path("TASSELBOT_SOCKET_PATH", option_env!("TASSELBOT_SOCKET_PATH"))
            .or_else(|| env::var_os("TASSELBOT_RUNTIME_SOCKET").map(PathBuf::from)),
    )
    .map_err(|_| "The configured local runtime path is invalid for this system.".into())
}

async fn runtime_request(bridge: &RuntimeBridge, request: Request) -> Result<Response, String> {
    bridge
        .client()?
        .request(request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn runtime_health(bridge: State<'_, RuntimeBridge>) -> Result<Response, String> {
    runtime_request(&bridge, Request::Health).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_teammates(
    bridge: State<'_, RuntimeBridge>,
    after: Option<String>,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::ListTeammates { after }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn save_teammate(
    bridge: State<'_, RuntimeBridge>,
    teammate_id: Option<String>,
    profile: TeammateProfile,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::SaveTeammate {
            teammate_id,
            profile,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn archive_teammate(
    bridge: State<'_, RuntimeBridge>,
    teammate_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::ArchiveTeammate { teammate_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_conversations(
    bridge: State<'_, RuntimeBridge>,
    teammate_id: String,
    before: Option<ConversationCursor>,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::ListConversations { teammate_id, before }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn get_conversation(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::GetConversation { conversation_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn create_conversation(
    bridge: State<'_, RuntimeBridge>,
    teammate_id: String,
    title: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::CreateConversation { teammate_id, title }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn rename_conversation(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
    title: String,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::RenameConversation {
            conversation_id,
            title,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn archive_conversation(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::ArchiveConversation { conversation_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn read_conversation(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
    before_position: Option<u64>,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::ReadConversation {
            conversation_id,
            before_position,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn send_message(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
    message_id: String,
    parts: Vec<MessagePart>,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::SendMessage {
            conversation_id,
            message_id,
            parts,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn repeat_message(
    bridge: State<'_, RuntimeBridge>,
    message_id: String,
    attempt_id: String,
    mode: RepeatMode,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::RepeatMessage {
            message_id,
            attempt_id,
            mode,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn stop_message(
    bridge: State<'_, RuntimeBridge>,
    message_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::StopMessage { message_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn watch_message(
    bridge: State<'_, RuntimeBridge>,
    message_id: String,
    after_revision: u64,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::WatchMessage {
            message_id,
            after_revision,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_provider_inventory(bridge: State<'_, RuntimeBridge>) -> Result<Response, String> {
    runtime_request(&bridge, Request::ListProviderInventory).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_model_connections(bridge: State<'_, RuntimeBridge>) -> Result<Response, String> {
    runtime_request(&bridge, Request::ListModelConnections).await
}

#[tauri::command(rename_all = "snake_case")]
async fn upsert_model_connection(
    bridge: State<'_, RuntimeBridge>,
    connection: serde_json::Value,
    api_key: Option<String>,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::UpsertModelConnection { connection, api_key },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn disconnect_model_connection(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::DisconnectModelConnection { connection_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn compare_and_set_model_role_routing(
    bridge: State<'_, RuntimeBridge>,
    expected: serde_json::Value,
    roles: serde_json::Value,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::CompareAndSetModelRoleRouting { expected, roles },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn get_model_role_routing(bridge: State<'_, RuntimeBridge>) -> Result<Response, String> {
    runtime_request(&bridge, Request::GetModelRoleRouting).await
}

#[tauri::command(rename_all = "snake_case")]
async fn update_model_credential(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
    api_key: String,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::UpdateModelCredential {
            connection_id,
            api_key,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn set_teammate_model(
    bridge: State<'_, RuntimeBridge>,
    teammate_id: String,
    target: Option<serde_json::Value>,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::SetTeammateModel { teammate_id, target }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn save_model_card(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
    card: serde_json::Value,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::SaveModelCard { connection_id, card }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn discover_models(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::DiscoverModels { connection_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_objectives(
    bridge: State<'_, RuntimeBridge>,
    limit: u32,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::ListObjectives { limit }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_conversation_objective_links(
    bridge: State<'_, RuntimeBridge>,
    objective_ids: Vec<String>,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::ListConversationObjectiveLinks { objective_ids },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn get_run(bridge: State<'_, RuntimeBridge>, run_id: String) -> Result<Response, String> {
    runtime_request(&bridge, Request::GetRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_events(
    bridge: State<'_, RuntimeBridge>,
    run_id: String,
    after_sequence: u64,
    limit: u32,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::ListEvents {
            run_id,
            after_sequence,
            limit,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn get_run_activity(
    bridge: State<'_, RuntimeBridge>,
    run_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::GetRunActivity { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn start_run(bridge: State<'_, RuntimeBridge>, run_id: String) -> Result<Response, String> {
    runtime_request(&bridge, Request::StartRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn pause_run(bridge: State<'_, RuntimeBridge>, run_id: String) -> Result<Response, String> {
    runtime_request(&bridge, Request::PauseRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn resume_run(bridge: State<'_, RuntimeBridge>, run_id: String) -> Result<Response, String> {
    runtime_request(&bridge, Request::ResumeRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn cancel_run(bridge: State<'_, RuntimeBridge>, run_id: String) -> Result<Response, String> {
    runtime_request(&bridge, Request::CancelRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn approve(
    bridge: State<'_, RuntimeBridge>,
    approval_id: String,
    allow: bool,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::Approve { approval_id, allow }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn execute_demo_action(
    bridge: State<'_, RuntimeBridge>,
    run_id: String,
    step_id: String,
    call_id: String,
    message: String,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::ExecuteDemoAction {
            run_id,
            step_id,
            call_id,
            message,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn complete_run(
    bridge: State<'_, RuntimeBridge>,
    run_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::CompleteRun { run_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn create_conversation_objective(
    bridge: State<'_, RuntimeBridge>,
    conversation_id: String,
    request: String,
    success_conditions: Vec<String>,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::CreateConversationObjective {
            conversation_id,
            request,
            success_conditions,
        },
    )
    .await
}

pub fn run() {
    tauri::Builder::default()
        .manage(RuntimeBridge::new())
        .invoke_handler(tauri::generate_handler![
            runtime_health,
            list_teammates,
            save_teammate,
            archive_teammate,
            list_conversations,
            get_conversation,
            create_conversation,
            rename_conversation,
            archive_conversation,
            read_conversation,
            send_message,
            repeat_message,
            stop_message,
            watch_message,
            list_provider_inventory,
            list_model_connections,
            upsert_model_connection,
            disconnect_model_connection,
            compare_and_set_model_role_routing,
            get_model_role_routing,
            update_model_credential,
            set_teammate_model,
            save_model_card,
            discover_models,
            list_objectives,
            list_conversation_objective_links,
            get_run,
            list_events,
            get_run_activity,
            start_run,
            pause_run,
            resume_run,
            cancel_run,
            approve,
            execute_demo_action,
            complete_run,
            create_conversation_objective
        ])
        .run(tauri::generate_context!())
        .expect("error while running TasselBot desktop");
}

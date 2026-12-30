use std::{
    env,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};
use tasselbot_protocol::{
    ConversationCursor, MessagePart, RepeatMode, Request, Response, TeammateProfile,
};
use tasselbot_runtime::{client::IpcClient, RuntimePaths};
use tauri::{Manager, State};
use tokio::sync::Mutex as AsyncMutex;

mod runtime_startup;

struct RuntimeBridge {
    paths: Result<RuntimePaths, String>,
    runtime_executable: Result<PathBuf, String>,
    child: Mutex<Option<Child>>,
    startup: AsyncMutex<()>,
}

impl RuntimeBridge {
    fn new(app: &tauri::AppHandle) -> Self {
        let target_dir = option_env!("TASSELBOT_TARGET_DIR")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target")));
        let resource_dir = app.path().resource_dir().ok();
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        let runtime_executable = crate::runtime_startup::resolve_runtime_executable(
            resource_dir.as_deref(),
            target_dir.as_deref(),
            profile,
        );

        Self {
            paths: resolve_runtime_paths(),
            runtime_executable,
            child: Mutex::new(None),
            startup: AsyncMutex::new(()),
        }
    }

    fn paths(&self) -> Result<&RuntimePaths, String> {
        self.paths.as_ref().map_err(Clone::clone)
    }

    fn client(&self) -> Result<IpcClient, String> {
        Ok(IpcClient::new(self.paths()?))
    }

    fn has_live_child(&self) -> Result<bool, String> {
        let mut child = self
            .child
            .lock()
            .map_err(|_| "The local runtime process state is unavailable.".to_owned())?;
        let Some(process) = child.as_mut() else {
            return Ok(false);
        };
        if process
            .try_wait()
            .map_err(|_| "The local runtime process could not be inspected.".to_owned())?
            .is_some()
        {
            *child = None;
            return Ok(false);
        }
        Ok(true)
    }

    async fn ensure_runtime(&self) -> Result<(), String> {
        let client = self.client()?;
        if runtime_is_ready(&client).await {
            return Ok(());
        }
        let _startup = self.startup.lock().await;
        if runtime_is_ready(&client).await {
            return Ok(());
        }

        // A managed process that no longer answers authenticated health is stale. Stop only the
        // child this host created, then start one replacement; never repeat the caller's request.
        if self.has_live_child()? {
            self.stop_child();
        }

        for _ in 0..5 {
            if runtime_is_ready(&client).await {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        let executable = self.runtime_executable.as_ref().map_err(Clone::clone)?;
        if !executable.is_file() {
            return Err("The packaged TasselBot runtime executable is missing. Rebuild or reinstall TasselBot.".into());
        }
        let paths = self.paths()?;
        let child = Command::new(executable)
            .arg("--data-dir")
            .arg(&paths.data_dir)
            .arg("--runtime-dir")
            .arg(&paths.ipc_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "TasselBot could not start its packaged local runtime.".to_owned())?;
        {
            let mut current = self
                .child
                .lock()
                .map_err(|_| "The local runtime process state is unavailable.".to_owned())?;
            *current = Some(child);
        }

        for _ in 0..100 {
            if runtime_is_ready(&client).await {
                return Ok(());
            }
            if !self.has_live_child()? {
                // Another authorized runtime may have won directory ownership while this
                // process was starting. Accept it only after the authenticated health probe.
                if runtime_is_ready(&client).await {
                    return Ok(());
                }
                return Err("The local runtime exited before it became ready. Check workspace storage access and relaunch TasselBot.".into());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        self.stop_child();
        Err("The local runtime did not become ready. Check workspace storage access and relaunch TasselBot.".into())
    }

    fn stop_child(&self) {
        if let Ok(mut child) = self.child.lock() {
            if let Some(mut process) = child.take() {
                let _ = process.kill();
                let _ = process.wait();
            }
        }
    }
}

impl Drop for RuntimeBridge {
    fn drop(&mut self) {
        self.stop_child();
    }
}

async fn runtime_is_ready(client: &IpcClient) -> bool {
    matches!(
        client
            .clone()
            .with_request_deadline(Duration::from_millis(250))
            .request(Request::Health)
            .await,
        Ok(Response::Health { .. })
    )
}

fn resolve_runtime_paths() -> Result<RuntimePaths, String> {
    RuntimePaths::resolve_with_runtime_dir(
        env::var_os("TASSELBOT_DATA_DIR").map(PathBuf::from),
        env::var_os("TASSELBOT_RUNTIME_DIR").map(PathBuf::from),
        env::var_os("TASSELBOT_SOCKET_PATH")
            .map(PathBuf::from)
            .or_else(|| env::var_os("TASSELBOT_RUNTIME_SOCKET").map(PathBuf::from)),
    )
    .map_err(|_| "The configured local runtime path is invalid for this system.".into())
}

async fn runtime_request(bridge: &RuntimeBridge, request: Request) -> Result<Response, String> {
    bridge.ensure_runtime().await?;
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
    runtime_request(
        &bridge,
        Request::ListConversations {
            teammate_id,
            before,
        },
    )
    .await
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
        Request::UpsertModelConnection {
            connection,
            api_key,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn disconnect_model_connection(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::DisconnectModelConnection { connection_id },
    )
    .await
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
    runtime_request(
        &bridge,
        Request::SetTeammateModel {
            teammate_id,
            target,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn save_model_card(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
    card: serde_json::Value,
) -> Result<Response, String> {
    runtime_request(
        &bridge,
        Request::SaveModelCard {
            connection_id,
            card,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
async fn discover_models(
    bridge: State<'_, RuntimeBridge>,
    connection_id: String,
) -> Result<Response, String> {
    runtime_request(&bridge, Request::DiscoverModels { connection_id }).await
}

#[tauri::command(rename_all = "snake_case")]
async fn list_objectives(bridge: State<'_, RuntimeBridge>, limit: u32) -> Result<Response, String> {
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
    let app = tauri::Builder::default()
        .setup(|app| {
            app.manage(RuntimeBridge::new(app.handle()));
            Ok(())
        })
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
        .build(tauri::generate_context!())
        .expect("error while building TasselBot desktop");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(bridge) = app_handle.try_state::<RuntimeBridge>() {
                bridge.stop_child();
            }
        }
    });
}

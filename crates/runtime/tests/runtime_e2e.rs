use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tasselbot_protocol::{DispatchStatus, PROTOCOL_VERSION, Request, Response, RunStatus};
use tasselbot_runtime::{RuntimePaths, client::IpcClient};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

fn start_runtime(data: &std::path::Path, socket: &std::path::Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_tasselbot-runtime"))
        .arg("--data-dir")
        .arg(data)
        .arg("--socket-path")
        .arg(socket)
        .env("RUST_LOG", "error")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start runtime binary")
}

async fn wait_for_runtime(client: &IpcClient) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if client.request(Request::Health).await.is_ok() {
            return;
        }
        assert!(Instant::now() < deadline, "runtime did not become ready");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn objective_dispatch_pause_crash_restart_resume_and_complete_over_ipc() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;

    let version = client.request(Request::ProtocolVersion).await.unwrap();
    assert!(matches!(
        version,
        Response::ProtocolVersion {
            current: PROTOCOL_VERSION,
            ..
        }
    ));
    let create = client
        .request(Request::CreateObjective {
            agent_id: "agent-default".into(),
            request: "Write a controlled marker".into(),
            success_conditions: vec!["A run-scoped marker artifact exists".into()],
            background_authorized: false,
        })
        .await
        .unwrap();
    let (objective_id, run_id) = match create {
        Response::ObjectiveCreated { objective, run } => {
            assert_eq!(run.status, RunStatus::Queued);
            (objective.id, run.id)
        }
        other => panic!("unexpected create response: {other:?}"),
    };
    let events = client
        .request(Request::ListEvents {
            run_id: run_id.clone(),
            after_sequence: 0,
            limit: 100,
        })
        .await
        .unwrap();
    assert!(matches!(events, Response::Events { events, .. } if events.len() >= 2));

    let started = client
        .request(Request::StartRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    let fencing_token = match started {
        Response::CommandAccepted { run } => {
            assert_eq!(run.status, RunStatus::Running);
            run.fencing_token
        }
        other => panic!("unexpected start response: {other:?}"),
    };
    client
        .request(Request::GrantCapability {
            run_id: run_id.clone(),
            capability: "demo.artifact.write".into(),
            resource_scope: format!("artifact:{run_id}"),
            ttl_seconds: 600,
        })
        .await
        .unwrap();
    let action = Request::ExecuteDemoAction {
        run_id: run_id.clone(),
        step_id: "step-marker".into(),
        call_id: "call-marker".into(),
        message: "TasselBot foundation evidence".into(),
    };
    let dispatch_id = match client.request(action.clone()).await.unwrap() {
        Response::Dispatch { intent, result } => {
            assert_eq!(intent.status, DispatchStatus::Completed);
            let result = result.expect("dispatch result persisted");
            assert_eq!(result.outcome, DispatchStatus::Completed);
            let artifact_path = result.output["artifact_path"]
                .as_str()
                .expect("provider returns artifact location");
            let artifact: serde_json::Value =
                serde_json::from_slice(&std::fs::read(artifact_path).expect("artifact exists"))
                    .expect("artifact JSON is valid");
            assert_eq!(artifact["run_id"], run_id);
            assert_eq!(artifact["dispatch_id"], intent.dispatch_id);
            assert_eq!(artifact["message"], "TasselBot foundation evidence");
            intent.dispatch_id
        }
        other => panic!("unexpected dispatch response: {other:?}"),
    };
    let duplicate = client.request(action).await.unwrap();
    assert!(
        matches!(duplicate, Response::Dispatch { intent, .. } if intent.dispatch_id == dispatch_id)
    );

    let paused = client
        .request(Request::PauseRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    assert!(matches!(paused, Response::CommandAccepted { run } if run.status == RunStatus::Paused));

    runtime.kill().expect("crash runtime process");
    runtime.wait().expect("reap crashed runtime");
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let recovered = client
        .request(Request::GetRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        matches!(recovered, Response::Run { run: Some(run) } if run.status == RunStatus::Paused)
    );
    let resumed = client
        .request(Request::ResumeRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    match resumed {
        Response::CommandAccepted { run } => {
            assert_eq!(run.status, RunStatus::Running);
            assert!(run.fencing_token > fencing_token);
        }
        other => panic!("unexpected resume response: {other:?}"),
    }
    let completed = client
        .request(Request::CompleteRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        matches!(completed, Response::CommandAccepted { run } if run.status == RunStatus::Completed)
    );
    let objective = client
        .request(Request::GetObjective { objective_id })
        .await
        .unwrap();
    assert!(
        matches!(objective, Response::Objective { objective: Some(objective) } if objective.status == tasselbot_protocol::ObjectiveStatus::Completed)
    );
    let all_events = client
        .request(Request::ListEvents {
            run_id,
            after_sequence: 0,
            limit: 100,
        })
        .await
        .unwrap();
    assert!(
        matches!(all_events, Response::Events { events, .. } if events.iter().any(|event| event.event_type == "run.resumed") && events.iter().any(|event| event.event_type == "run.completed"))
    );
    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");
}

#[tokio::test]
async fn ipc_rejects_unsupported_versions_and_malformed_envelopes_predictably() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    assert!(
        client
            .request_with_version(Request::Health, PROTOCOL_VERSION + 1, "unsupported".into())
            .await
            .is_err()
    );

    let mut stream = UnixStream::connect(&socket_path).await.unwrap();
    stream.write_all(b"{ this is not json }\n").await.unwrap();
    stream.shutdown().await.unwrap();
    let mut response = Vec::new();
    BufReader::new(stream)
        .take(10_000)
        .read_until(b'\n', &mut response)
        .await
        .unwrap();
    let envelope: tasselbot_protocol::ResponseEnvelope =
        serde_json::from_slice(&response).expect("typed error envelope");
    assert_eq!(
        envelope.error.unwrap().code,
        tasselbot_protocol::ErrorCode::InvalidRequest
    );
    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");
}

#[tokio::test]
async fn approval_is_bound_to_one_action_and_requires_no_repeat_prompt() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let create = client
        .request(Request::CreateObjective {
            agent_id: "agent-default".into(),
            request: "Create an approved marker".into(),
            success_conditions: vec!["A marker exists".into()],
            background_authorized: false,
        })
        .await
        .unwrap();
    let run_id = match create {
        Response::ObjectiveCreated { run, .. } => run.id,
        other => panic!("unexpected create response: {other:?}"),
    };
    client
        .request(Request::StartRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    let action = Request::ExecuteDemoAction {
        run_id: run_id.clone(),
        step_id: "approved-step".into(),
        call_id: "approved-call".into(),
        message: "approval-bound artifact".into(),
    };
    let approval_id = match client.request(action.clone()).await.unwrap() {
        Response::ApprovalRequired { approval_id, .. } => approval_id,
        other => panic!("expected an approval prompt, got {other:?}"),
    };
    let waiting = client
        .request(Request::GetRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        matches!(waiting, Response::Run { run: Some(run) } if run.status == RunStatus::WaitingForApproval)
    );
    client
        .request(Request::Approve {
            approval_id,
            allow: true,
        })
        .await
        .unwrap();
    let result = client.request(action).await.unwrap();
    assert!(
        matches!(result, Response::Dispatch { intent, .. } if intent.status == DispatchStatus::Completed)
    );
    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");
}

#[tokio::test]
async fn background_policy_recovers_authorized_run_and_disabling_it_pauses() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let created = client
        .request(Request::CreateObjective {
            agent_id: "agent-default".into(),
            request: "Continue after the window is gone".into(),
            success_conditions: vec!["Run remains durably recoverable".into()],
            background_authorized: true,
        })
        .await
        .unwrap();
    let run_id = match created {
        Response::ObjectiveCreated { run, .. } => run.id,
        other => panic!("unexpected create response: {other:?}"),
    };
    client
        .request(Request::SetBackgroundExecution { enabled: true })
        .await
        .unwrap();
    client
        .request(Request::StartRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");

    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let recovered = client
        .request(Request::GetRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        matches!(recovered, Response::Run { run: Some(run) } if run.status == RunStatus::Running)
    );
    client
        .request(Request::SetBackgroundExecution { enabled: false })
        .await
        .unwrap();
    let paused = client.request(Request::GetRun { run_id }).await.unwrap();
    assert!(matches!(paused, Response::Run { run: Some(run) } if run.status == RunStatus::Paused));
    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");
}

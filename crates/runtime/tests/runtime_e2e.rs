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
    let socket_path = directory.path().join("run/runtime.sock");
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
    let socket_path = directory.path().join("run/runtime.sock");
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
async fn ipc_bounds_incomplete_oversized_disconnected_and_concurrent_requests() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("run/runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;

    let mut incomplete = UnixStream::connect(&socket_path).await.unwrap();
    incomplete
        .write_all(b"{\"protocol_version\":1,\"request_id\":\"partial\"")
        .await
        .unwrap();
    incomplete.shutdown().await.unwrap();
    let mut response = Vec::new();
    BufReader::new(incomplete)
        .read_until(b'\n', &mut response)
        .await
        .unwrap();
    let response: tasselbot_protocol::ResponseEnvelope = serde_json::from_slice(&response).unwrap();
    assert_eq!(
        response.error.unwrap().code,
        tasselbot_protocol::ErrorCode::InvalidRequest
    );

    let mut oversized = UnixStream::connect(&socket_path).await.unwrap();
    oversized
        .write_all(&vec![b'x'; tasselbot_protocol::MAX_FRAME_BYTES + 10])
        .await
        .unwrap();
    oversized.shutdown().await.unwrap();
    let mut response = Vec::new();
    BufReader::new(oversized)
        .take(10_000)
        .read_until(b'\n', &mut response)
        .await
        .unwrap();
    let response: tasselbot_protocol::ResponseEnvelope = serde_json::from_slice(&response).unwrap();
    assert_eq!(
        response.error.unwrap().code,
        tasselbot_protocol::ErrorCode::InvalidRequest
    );

    drop(UnixStream::connect(&socket_path).await.unwrap());
    assert!(matches!(
        client.request(Request::Health).await.unwrap(),
        Response::Health { .. }
    ));

    let mut requests = tokio::task::JoinSet::new();
    for _ in 0..24 {
        let client = client.clone();
        requests.spawn(async move { client.request(Request::Health).await });
    }
    let mut successful = 0;
    while let Some(result) = requests.join_next().await {
        if matches!(result.unwrap(), Ok(Response::Health { .. })) {
            successful += 1;
        }
    }
    assert_eq!(successful, 24);

    client.request(Request::Shutdown).await.unwrap();
    runtime
        .wait()
        .expect("runtime exits after protocol shutdown");
}

#[tokio::test]
async fn approval_is_bound_to_one_action_and_requires_no_repeat_prompt() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("run/runtime.sock");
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
    let socket_path = directory.path().join("run/runtime.sock");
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

fn durable_database_snapshot(database: &std::path::Path) -> Vec<String> {
    let connection =
        rusqlite::Connection::open_with_flags(database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let mut snapshot = Vec::new();
    for query in [
        "SELECT id || ':' || status FROM objectives ORDER BY id",
        "SELECT id || ':' || status || ':' || COALESCE(worker_id,'') || ':' || fencing_token FROM runs ORDER BY id",
        "SELECT run_id || ':' || owner_id || ':' || fencing_token FROM worker_leases ORDER BY run_id",
        "SELECT dispatch_id || ':' || status || ':' || COALESCE(permit_consumed_at,'') FROM dispatch_intents ORDER BY dispatch_id",
        "SELECT dispatch_id || ':' || outcome || ':' || effect_state || ':' || output_json FROM dispatch_results ORDER BY dispatch_id",
    ] {
        let mut statement = connection.prepare(query).unwrap();
        snapshot.extend(
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<std::result::Result<Vec<_>, _>>()
                .unwrap(),
        );
    }
    snapshot
}

#[tokio::test]
async fn competing_process_cannot_change_active_objectives_leases_dispatch_or_artifacts() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("active/runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let created = client
        .request(Request::CreateObjective {
            agent_id: "agent-default".into(),
            request: "Protect active runtime state".into(),
            success_conditions: vec!["The committed action stays intact".into()],
            background_authorized: false,
        })
        .await
        .unwrap();
    let run_id = match created {
        Response::ObjectiveCreated { run, .. } => run.id,
        other => panic!("unexpected create response: {other:?}"),
    };
    client
        .request(Request::StartRun {
            run_id: run_id.clone(),
        })
        .await
        .unwrap();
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
        step_id: "ownership-step".into(),
        call_id: "ownership-call".into(),
        message: "one active marker".into(),
    };
    let artifact_path = match client.request(action).await.unwrap() {
        Response::Dispatch {
            result: Some(result),
            ..
        } => result.output["artifact_path"]
            .as_str()
            .expect("artifact output")
            .to_string(),
        other => panic!("unexpected action response: {other:?}"),
    };
    let database = data_dir.join("state.sqlite3");
    let before = durable_database_snapshot(&database);
    assert!(std::path::Path::new(&artifact_path).exists());

    let competitor = Command::new(env!("CARGO_BIN_EXE_tasselbot-runtime"))
        .arg("--data-dir")
        .arg(&data_dir)
        .arg("--socket-path")
        .arg(directory.path().join("competitor/runtime.sock"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("start competing runtime");
    assert!(
        !competitor.success(),
        "second runtime must fail ownership acquisition"
    );
    assert_eq!(durable_database_snapshot(&database), before);
    assert!(std::path::Path::new(&artifact_path).exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let alias_data = directory.path().join("alias-data");
        std::fs::create_dir(&alias_data).unwrap();
        std::fs::set_permissions(&alias_data, std::fs::Permissions::from_mode(0o700)).unwrap();
        symlink(&database, alias_data.join("state.sqlite3")).unwrap();
        let mut aliased_competitor = start_runtime(
            &alias_data,
            &directory.path().join("alias-runtime/runtime.sock"),
        );
        let status = aliased_competitor.wait().expect("aliased runtime exits");
        assert!(!status.success(), "runtime must reject a database symlink");
        assert_eq!(durable_database_snapshot(&database), before);
    }

    assert!(matches!(
        client.request(Request::GetRun { run_id }).await.unwrap(),
        Response::Run { run: Some(run) } if run.status == RunStatus::Running
    ));
    client.request(Request::Shutdown).await.unwrap();
    runtime.wait().expect("owning runtime exits normally");
}

#[tokio::test]
async fn simultaneous_runtime_startup_grants_only_one_owner_and_crash_releases_lock() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let first_socket = directory.path().join("first/runtime.sock");
    let second_socket = directory.path().join("second/runtime.sock");
    let first_paths =
        RuntimePaths::resolve(Some(data_dir.clone()), Some(first_socket.clone())).unwrap();
    let second_paths =
        RuntimePaths::resolve(Some(data_dir.clone()), Some(second_socket.clone())).unwrap();
    let first_client = IpcClient::new(&first_paths);
    let second_client = IpcClient::new(&second_paths);
    let mut first = start_runtime(&data_dir, &first_socket);
    let mut second = start_runtime(&data_dir, &second_socket);

    let deadline = Instant::now() + Duration::from_secs(10);
    let winner = loop {
        let first_ready = first_client.request(Request::Health).await.is_ok();
        let second_ready = second_client.request(Request::Health).await.is_ok();
        if first_ready ^ second_ready {
            break Some(first_ready);
        }
        assert!(
            Instant::now() < deadline,
            "startup race did not select one owner"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let first_exit = first.try_wait().unwrap();
    let second_exit = second.try_wait().unwrap();
    assert!(first_exit.is_some() ^ second_exit.is_some());

    if winner == Some(true) {
        assert!(second_exit.is_some_and(|status| !status.success()));
        first.kill().unwrap();
        first.wait().unwrap();
    } else {
        assert!(first_exit.is_some_and(|status| !status.success()));
        second.kill().unwrap();
        second.wait().unwrap();
    }

    let socket = if winner == Some(true) {
        first_socket
    } else {
        second_socket
    };
    let mut recovered = start_runtime(&data_dir, &socket);
    let recovered_paths = RuntimePaths::resolve(Some(data_dir), Some(socket)).unwrap();
    let recovered_client = IpcClient::new(&recovered_paths);
    wait_for_runtime(&recovered_client).await;
    recovered_client.request(Request::Shutdown).await.unwrap();
    recovered.wait().unwrap();
}

#[tokio::test]
async fn restart_reconciles_durable_dispatch_boundaries_without_blind_reexecution() {
    #[derive(Clone)]
    struct Scenario {
        name: &'static str,
        run_id: String,
        step_id: String,
        call_id: String,
        message: String,
        dispatch_id: Option<String>,
        artifact_path: Option<std::path::PathBuf>,
    }

    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("run/runtime.sock");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;

    let mut scenarios = Vec::new();
    for (name, call_id, message) in [
        ("before-dispatch", "before-call", "before dispatch marker"),
        ("intent-persisted", "intent-call", "authorized marker"),
        ("permit-consumed", "permit-call", "not started marker"),
        (
            "effect-before-result",
            "effect-call",
            "persisted artifact marker",
        ),
        (
            "corrupt-effect",
            "corrupt-call",
            "corrupted artifact marker",
        ),
    ] {
        let created = client
            .request(Request::CreateObjective {
                agent_id: "agent-default".into(),
                request: format!("Fault boundary: {name}"),
                success_conditions: vec!["Recover without blind duplicate execution".into()],
                background_authorized: false,
            })
            .await
            .unwrap();
        let run_id = match created {
            Response::ObjectiveCreated { run, .. } => run.id,
            other => panic!("unexpected create response: {other:?}"),
        };
        client
            .request(Request::StartRun {
                run_id: run_id.clone(),
            })
            .await
            .unwrap();
        client
            .request(Request::GrantCapability {
                run_id: run_id.clone(),
                capability: "demo.artifact.write".into(),
                resource_scope: format!("artifact:{run_id}"),
                ttl_seconds: 600,
            })
            .await
            .unwrap();
        let mut scenario = Scenario {
            name,
            run_id: run_id.clone(),
            step_id: "fault-step".into(),
            call_id: call_id.into(),
            message: message.into(),
            dispatch_id: None,
            artifact_path: None,
        };
        if name != "before-dispatch" {
            let response = client
                .request(Request::ExecuteDemoAction {
                    run_id,
                    step_id: scenario.step_id.clone(),
                    call_id: scenario.call_id.clone(),
                    message: scenario.message.clone(),
                })
                .await
                .unwrap();
            match response {
                Response::Dispatch { intent, result } => {
                    scenario.dispatch_id = Some(intent.dispatch_id);
                    scenario.artifact_path = result
                        .and_then(|value| value.output["artifact_path"].as_str().map(Into::into));
                }
                other => panic!("unexpected dispatch response: {other:?}"),
            }
        }
        scenarios.push(scenario);
    }

    client.request(Request::Shutdown).await.unwrap();
    runtime.wait().unwrap();

    let database = data_dir.join("state.sqlite3");
    let connection = rusqlite::Connection::open(&database).unwrap();
    for scenario in &scenarios {
        let Some(dispatch_id) = &scenario.dispatch_id else {
            continue;
        };
        let (status, consumed): (&str, Option<&str>) = match scenario.name {
            "intent-persisted" => ("authorized", None),
            _ => ("dispatching", Some("2026-12-21T00:00:00Z")),
        };
        connection
            .execute(
                "UPDATE dispatch_intents SET status = ?2, permit_consumed_at = ?3, permit_revoked_at = NULL, updated_at = 'fault-injected' WHERE dispatch_id = ?1",
                rusqlite::params![dispatch_id, status, consumed],
            )
            .unwrap();
        connection
            .execute(
                "DELETE FROM dispatch_results WHERE dispatch_id = ?1",
                [dispatch_id],
            )
            .unwrap();
        if scenario.name == "permit-consumed" {
            std::fs::remove_file(scenario.artifact_path.as_ref().unwrap()).unwrap();
        }
        if scenario.name == "intent-persisted" {
            std::fs::remove_file(scenario.artifact_path.as_ref().unwrap()).unwrap();
        }
        if scenario.name == "corrupt-effect" {
            let path = scenario.artifact_path.as_ref().unwrap();
            let mut artifact: serde_json::Value =
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            artifact["message"] = serde_json::json!("tampered content with stale digest");
            std::fs::write(path, serde_json::to_vec(&artifact).unwrap()).unwrap();
        }
        connection
            .execute(
                "UPDATE runs SET status = 'running', worker_id = 'crashed-worker', paused_from = NULL WHERE id = ?1",
                [&scenario.run_id],
            )
            .unwrap();
    }
    drop(connection);

    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    for scenario in &scenarios {
        let state = client
            .request(Request::GetRun {
                run_id: scenario.run_id.clone(),
            })
            .await
            .unwrap();
        assert!(
            matches!(state, Response::Run { run: Some(run) } if run.status == RunStatus::Paused)
        );
    }
    let pre_dispatch = scenarios
        .iter()
        .find(|item| item.name == "before-dispatch")
        .unwrap();
    let dispatch_count: i64 = rusqlite::Connection::open_with_flags(
        &database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap()
    .query_row(
        "SELECT COUNT(*) FROM dispatch_intents WHERE run_id = ?1",
        [&pre_dispatch.run_id],
        |row| row.get(0),
    )
    .unwrap();
    assert_eq!(
        dispatch_count, 0,
        "interruption before intent leaves no dispatch record"
    );

    let authorized = scenarios
        .iter()
        .find(|item| item.name == "intent-persisted")
        .unwrap();
    let authorized_dispatch = client
        .request(Request::ExecuteDemoAction {
            run_id: authorized.run_id.clone(),
            step_id: authorized.step_id.clone(),
            call_id: authorized.call_id.clone(),
            message: authorized.message.clone(),
        })
        .await;
    assert!(
        authorized_dispatch.is_err(),
        "authorized intent does not execute while the run is paused"
    );
    assert!(!authorized.artifact_path.as_ref().unwrap().exists());
    client
        .request(Request::ResumeRun {
            run_id: authorized.run_id.clone(),
        })
        .await
        .unwrap();
    assert!(matches!(
        client
            .request(Request::ExecuteDemoAction {
                run_id: authorized.run_id.clone(),
                step_id: authorized.step_id.clone(),
                call_id: authorized.call_id.clone(),
                message: authorized.message.clone(),
            })
            .await
            .unwrap(),
        Response::Dispatch { intent, .. } if intent.status == DispatchStatus::Completed
    ));
    assert!(authorized.artifact_path.as_ref().unwrap().exists());

    let not_started = scenarios
        .iter()
        .find(|item| item.name == "permit-consumed")
        .unwrap();
    assert!(matches!(
        client
            .request(Request::ExecuteDemoAction {
                run_id: not_started.run_id.clone(),
                step_id: not_started.step_id.clone(),
                call_id: not_started.call_id.clone(),
                message: not_started.message.clone(),
            })
            .await
            .unwrap(),
        Response::Dispatch { intent, result: Some(result) }
            if intent.status == DispatchStatus::NotStarted && result.outcome == DispatchStatus::NotStarted
    ));
    assert!(!not_started.artifact_path.as_ref().unwrap().exists());

    let effect = scenarios
        .iter()
        .find(|item| item.name == "effect-before-result")
        .unwrap();
    assert!(matches!(
        client
            .request(Request::ExecuteDemoAction {
                run_id: effect.run_id.clone(),
                step_id: effect.step_id.clone(),
                call_id: effect.call_id.clone(),
                message: effect.message.clone(),
            })
            .await
            .unwrap(),
        Response::Dispatch { intent, result: Some(result) }
            if intent.status == DispatchStatus::Completed && result.outcome == DispatchStatus::Completed
    ));
    assert!(effect.artifact_path.as_ref().unwrap().exists());

    let corrupt = scenarios
        .iter()
        .find(|item| item.name == "corrupt-effect")
        .unwrap();
    assert!(matches!(
        client
            .request(Request::ExecuteDemoAction {
                run_id: corrupt.run_id.clone(),
                step_id: corrupt.step_id.clone(),
                call_id: corrupt.call_id.clone(),
                message: corrupt.message.clone(),
            })
            .await
            .unwrap(),
        Response::Dispatch { intent, result: Some(result) }
            if intent.status == DispatchStatus::Unknown && result.outcome == DispatchStatus::Unknown
    ));
    let review = client
        .request(Request::ResumeRun {
            run_id: corrupt.run_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        matches!(review, Response::CommandAccepted { run } if run.status == RunStatus::NeedsReview)
    );

    client
        .request(Request::ResumeRun {
            run_id: pre_dispatch.run_id.clone(),
        })
        .await
        .unwrap();
    assert!(matches!(
        client
            .request(Request::ExecuteDemoAction {
                run_id: pre_dispatch.run_id.clone(),
                step_id: pre_dispatch.step_id.clone(),
                call_id: pre_dispatch.call_id.clone(),
                message: pre_dispatch.message.clone(),
            })
            .await
            .unwrap(),
        Response::Dispatch { intent, .. } if intent.status == DispatchStatus::Completed
    ));

    client.request(Request::Shutdown).await.unwrap();
    runtime.wait().unwrap();
}

#[tokio::test]
async fn conversations_stream_cancel_repeat_and_recover_in_the_runtime_process() {
    use tasselbot_protocol::{
        MessagePart, MessageRecord, MessageStatus, RepeatMode, TeammateProfile,
    };
    use tokio::net::TcpListener;
    use uuid::Uuid;

    async fn watch(client: &IpcClient, message: &MessageRecord) -> MessageRecord {
        let Response::Message { message } = client
            .request(Request::WatchMessage {
                message_id: message.id.clone(),
                after_revision: message.revision,
            })
            .await
            .unwrap()
        else {
            panic!("expected message")
        };
        message
    }

    async fn watch_until(
        client: &IpcClient,
        mut message: MessageRecord,
        ready: impl Fn(&MessageRecord) -> bool,
    ) -> MessageRecord {
        tokio::time::timeout(Duration::from_secs(5), async {
            while !ready(&message) {
                message = watch(client, &message).await;
            }
            message
        })
        .await
        .expect("conversation update deadline")
    }

    async fn send(client: &IpcClient, conversation: &str, text: &str) -> MessageRecord {
        let request = Request::SendMessage {
            conversation_id: conversation.into(),
            message_id: Uuid::new_v4().to_string(),
            parts: vec![MessagePart::Text(text.into())],
        };
        let Response::Message { message } = client.request(request.clone()).await.unwrap() else {
            panic!("expected new stream")
        };
        let Response::Message { message: duplicate } = client.request(request).await.unwrap()
        else {
            panic!("expected idempotent operation")
        };
        assert_eq!(duplicate.id, message.id);
        message
    }

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let provider = tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                use tokio::io::AsyncReadExt;
                let mut socket = BufReader::new(socket);
                let mut content_length = 0;
                loop {
                    let mut line = String::new();
                    if socket.read_line(&mut line).await.unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(length) = line.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        content_length = length.trim().parse().unwrap();
                    }
                }
                let mut data = vec![0; content_length];
                socket.read_exact(&mut data).await.unwrap();
                let request: serde_json::Value = serde_json::from_slice(&data).unwrap();
                assert!(request["tools"].is_null(), "chat must not send tools");
                assert!(
                    request["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("Fixture teammate")
                );
                let model = request["model"].as_str().unwrap();
                let text = request["messages"].as_array().unwrap().last().unwrap()["content"]
                    .as_str()
                    .unwrap();
                let delta = serde_json::json!({"choices": [{"delta": {"content": format!("{model} first")}}]});
                let start = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {delta}\n\n"
                );
                if socket.write_all(start.as_bytes()).await.is_err() {
                    return;
                }
                let wait = if text.contains("slow") { 1_400 } else { 220 };
                tokio::time::sleep(Duration::from_millis(wait)).await;
                if text == "disconnect early" {
                    return;
                }
                let _ = socket.write_all(b"data: {\"choices\":[{\"delta\":{\"content\":\" and last\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":30,\"completion_tokens\":4}}\n\ndata: [DONE]\n\n").await;
            });
        }
    });

    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("run/s");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let startup = Instant::now();
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let startup_ms = startup.elapsed().as_millis();

    let response = client
        .request(Request::SaveTeammate {
            teammate_id: None,
            profile: TeammateProfile {
                name: "Fixture teammate".into(),
                description: "Process test".into(),
                avatar: "leaf".into(),
                role: "Research".into(),
                instructions: "Use short lines.".into(),
                marker_enabled: true,
            },
        })
        .await
        .unwrap();
    let Response::Teammate { teammate } = response else {
        panic!("expected teammate")
    };
    let mut conversations = Vec::new();
    for name in ["First thread", "Second thread"] {
        let Response::Conversation { conversation } = client
            .request(Request::CreateConversation {
                teammate_id: teammate.id.clone(),
                title: name.into(),
            })
            .await
            .unwrap()
        else {
            panic!("expected conversation")
        };
        conversations.push(conversation.id);
    }
    let [one, two] = &conversations[..] else {
        unreachable!()
    };
    assert!(
        client
            .request(Request::SendMessage {
                conversation_id: one.clone(),
                message_id: Uuid::new_v4().to_string(),
                parts: vec![MessagePart::Text("Hello".into())],
            })
            .await
            .is_err()
    );

    for (id, model) in [("first", "fixture/first"), ("second", "fixture/second")] {
        client.request(Request::UpsertModelConnection {
            connection: serde_json::json!({
                "id": id, "protocol": "compatible", "base_url": format!("http://{address}/v1"),
                "loopback": true, "models": [{ "id": model, "context_tokens": 8192, "output_tokens": 256 }]
            }),
            api_key: None,
        }).await.unwrap();
    }
    let routing = |overrides: serde_json::Value| Request::SetModelRoleRouting {
        roles: serde_json::json!({
            "main": { "connection": "first", "model": "fixture/first" },
            "agent_overrides": overrides,
        }),
    };
    client
        .request(routing(serde_json::json!({ teammate.id.clone(): {
            "connection": "second", "model": "fixture/second"
        }})))
        .await
        .unwrap();
    let concurrent = Instant::now();
    let (first, second) = tokio::join!(
        send(&client, one, "slow first"),
        send(&client, two, "slow second")
    );
    let (first, second) = tokio::join!(
        watch_until(&client, first, |m| !m.parts.is_empty()),
        watch_until(&client, second, |m| !m.parts.is_empty())
    );
    let concurrent_first_delta_ms = concurrent.elapsed().as_millis();
    assert_eq!(first.status, MessageStatus::Streaming);
    assert_eq!(second.status, MessageStatus::Streaming);
    assert_eq!(
        first.parts,
        [MessagePart::Text("fixture/second first".into())]
    );
    client
        .request(routing(serde_json::json!({})))
        .await
        .unwrap();
    let started_stop = Instant::now();
    let Response::Message { message: cancelled } = client
        .request(Request::StopMessage {
            message_id: first.id.clone(),
        })
        .await
        .unwrap()
    else {
        panic!("expected cancelled response")
    };
    let stop_ms = started_stop.elapsed().as_millis();
    assert_eq!(cancelled.status, MessageStatus::Cancelled);
    assert_eq!(cancelled.parts, first.parts);
    let second = watch_until(&client, second, |m| m.status != MessageStatus::Streaming).await;
    assert_eq!(second.status, MessageStatus::Completed, "{second:?}");
    assert_eq!(
        second.attribution.as_ref().unwrap().model_id,
        "fixture/second"
    );

    let repeat = Request::RepeatMessage {
        message_id: first.id.clone(),
        attempt_id: Uuid::new_v4().to_string(),
        mode: RepeatMode::Retry,
    };
    let Response::Message { message: retry } = client.request(repeat).await.unwrap() else {
        panic!("expected retry response")
    };
    let retry = watch_until(&client, retry, |m| m.status != MessageStatus::Streaming).await;
    assert_eq!(retry.status, MessageStatus::Completed);
    assert_eq!(retry.replaces_id, Some(first.id));
    assert_eq!(retry.input_id, first.input_id);
    assert_eq!(
        retry.attribution.as_ref().unwrap().model_id,
        "fixture/first"
    );

    let incomplete = send(&client, one, "disconnect early").await;
    let incomplete = watch_until(&client, incomplete, |m| {
        m.status != MessageStatus::Streaming
    })
    .await;
    assert_eq!(incomplete.status, MessageStatus::Failed);
    assert!(!incomplete.parts.is_empty());

    let interrupted = send(&client, two, "slow restart").await;
    let interrupted = watch_until(&client, interrupted, |m| !m.parts.is_empty()).await;
    assert_eq!(interrupted.status, MessageStatus::Streaming);
    let Response::ConversationPage {
        runtime_instance_id: previous_instance,
        messages: before_restart,
        ..
    } = client
        .request(Request::ReadConversation {
            conversation_id: two.clone(),
            before_position: None,
        })
        .await
        .unwrap()
    else {
        panic!("expected scoped transcript")
    };
    assert_eq!(
        before_restart.last().unwrap().status,
        MessageStatus::Streaming
    );
    runtime.kill().unwrap();
    runtime.wait().unwrap();
    let restart_start = Instant::now();
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;
    let restart_ms = restart_start.elapsed().as_millis();
    let listing = Instant::now();
    let Response::ConversationPage {
        runtime_instance_id,
        conversation,
        messages,
        ..
    } = client
        .request(Request::ReadConversation {
            conversation_id: two.clone(),
            before_position: None,
        })
        .await
        .unwrap()
    else {
        panic!("expected persisted scoped history")
    };
    assert_ne!(previous_instance, runtime_instance_id);
    assert_eq!(conversation.id, *two);
    let conversation_load_ms = listing.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(messages.len(), 4);
    assert_eq!(messages.last().unwrap().status, MessageStatus::Interrupted);
    assert_eq!(messages.last().unwrap().parts, interrupted.parts);
    assert!(
        matches!(client.request(Request::ListObjectives { limit: 10 }).await.unwrap(),
        Response::Objectives { objectives } if objectives.is_empty())
    );
    let Response::Teammates { teammates } = client
        .request(Request::ListTeammates { after: None })
        .await
        .unwrap()
    else {
        panic!("expected persisted teammates")
    };
    assert_eq!(teammates[0].id, teammate.id);
    assert!(!teammates[0].generating);

    let Response::ObjectiveCreated { objective, run } = client
        .request(Request::CreateConversationObjective {
            conversation_id: one.clone(),
            request: "Verify a scoped marker".into(),
            success_conditions: vec!["marker:mission four proof".into()],
        })
        .await
        .unwrap()
    else {
        panic!("expected linked objective")
    };
    assert_eq!(objective.agent_id, teammate.id);
    assert!(
        matches!(client.request(Request::ListConversationObjectiveLinks { objective_ids: vec![objective.id] }).await.unwrap(),
        Response::ConversationObjectiveLinks { links } if links[0].conversation_id == *one)
    );
    client
        .request(Request::StartRun {
            run_id: run.id.clone(),
        })
        .await
        .unwrap();
    client
        .request(Request::PauseRun {
            run_id: run.id.clone(),
        })
        .await
        .unwrap();
    client
        .request(Request::ResumeRun {
            run_id: run.id.clone(),
        })
        .await
        .unwrap();
    let operation = Request::ExecuteDemoAction {
        run_id: run.id.clone(),
        step_id: "conversation-marker".into(),
        call_id: "conversation-marker".into(),
        message: "mission four proof".into(),
    };
    let Response::ApprovalRequired { approval_id, .. } =
        client.request(operation.clone()).await.unwrap()
    else {
        panic!("marker write must go through authorization")
    };
    client
        .request(Request::Approve {
            approval_id,
            allow: true,
        })
        .await
        .unwrap();
    assert!(
        matches!(client.request(operation).await.unwrap(), Response::Dispatch { intent, .. } if intent.status == DispatchStatus::Completed)
    );
    assert!(
        matches!(client.request(Request::CompleteRun { run_id: run.id.clone() }).await.unwrap(),
        Response::CommandAccepted { run } if run.status == RunStatus::Completed)
    );
    assert!(
        matches!(client.request(Request::GetRunActivity { run_id: run.id }).await.unwrap(),
        Response::RunActivity { approvals, artifacts } if approvals[0]["status"] == "allowed" && artifacts[0]["path"].is_string())
    );

    client.request(Request::Shutdown).await.unwrap();
    assert!(runtime.wait().unwrap().success());
    provider.abort();
    println!(
        "Process fixture: ready={startup_ms} ms, restart={restart_ms} ms, concurrent first deltas={concurrent_first_delta_ms} ms, stop IPC={stop_ms} ms, four-message load={conversation_load_ms:.3} ms"
    );
}

#[tokio::test]
async fn conversation_snapshot_cursor_stays_scoped_through_archive() {
    use tasselbot_protocol::{ConversationRecord, MessageRecord, TeammateProfile};
    use uuid::Uuid;

    async fn snapshot(
        client: &IpcClient,
        id: &str,
        cursor: Option<u64>,
    ) -> (ConversationRecord, Vec<MessageRecord>, bool) {
        let Response::ConversationPage {
            conversation,
            messages,
            has_older,
            ..
        } = client
            .request(Request::ReadConversation {
                conversation_id: id.into(),
                before_position: cursor,
            })
            .await
            .unwrap()
        else {
            panic!("expected a scoped conversation page");
        };
        (conversation, messages, has_older)
    }

    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let socket_path = directory.path().join("run/s");
    let paths = RuntimePaths::resolve(Some(data_dir.clone()), Some(socket_path.clone())).unwrap();
    let client = IpcClient::new(&paths);
    let mut runtime = start_runtime(&data_dir, &socket_path);
    wait_for_runtime(&client).await;

    let Response::Teammate { teammate } = client
        .request(Request::SaveTeammate {
            teammate_id: None,
            profile: TeammateProfile {
                name: "Snapshot fixture".into(),
                description: String::new(),
                avatar: "leaf".into(),
                role: "Reviewer".into(),
                instructions: String::new(),
                marker_enabled: false,
            },
        })
        .await
        .unwrap()
    else {
        panic!("expected fixture teammate")
    };
    let mut ids = Vec::new();
    for title in ["Paged", "Other"] {
        let Response::Conversation { conversation } = client
            .request(Request::CreateConversation {
                teammate_id: teammate.id.clone(),
                title: title.into(),
            })
            .await
            .unwrap()
        else {
            panic!("expected fixture conversation")
        };
        ids.push(conversation.id);
    }

    // Seed a durable transcript fixture with interleaved positions across two
    // conversations. All reads and archival below use the authenticated socket.
    {
        let mut db = rusqlite::Connection::open(&paths.database_path).unwrap();
        let transaction = db.transaction().unwrap();
        for i in 0..40 {
            for conversation in &ids {
                let parts = serde_json::json!([{ "type": "text", "text": format!("Fixture {i}") }]);
                transaction
                    .execute(
                        "INSERT INTO conversation_messages
                    (id, conversation_id, role, parts_json, status, created_at)
                    VALUES (?1, ?2, 'user', ?3, 'completed', '2026-12-22')",
                        rusqlite::params![
                            Uuid::new_v4().to_string(),
                            conversation,
                            parts.to_string()
                        ],
                    )
                    .unwrap();
            }
        }
        transaction.commit().unwrap();
    }
    let (paged, latest, has_older) = snapshot(&client, &ids[0], None).await;
    assert!(!paged.archived && has_older);
    assert_eq!(latest.len(), 32);
    let (_, other, _) = snapshot(&client, &ids[1], None).await;
    assert!(
        other
            .iter()
            .all(|message| message.conversation_id == ids[1])
    );

    client
        .request(Request::ArchiveConversation {
            conversation_id: ids[0].clone(),
        })
        .await
        .unwrap();
    let (archived, earlier, has_older) =
        snapshot(&client, &ids[0], Some(latest.first().unwrap().position)).await;
    assert!(archived.archived && !has_older);
    let (reloaded, authoritative, _) = snapshot(&client, &ids[0], None).await;
    assert_eq!(reloaded, archived);
    assert_eq!(authoritative, latest);
    assert_eq!(earlier.len(), 8);
    assert!(
        earlier
            .iter()
            .chain(&authoritative)
            .all(|message| message.conversation_id == ids[0])
    );
    assert!(earlier.last().unwrap().position < latest.first().unwrap().position);
    assert!(matches!(
        client.request(Request::ListConversations { teammate_id: teammate.id, before: None }).await.unwrap(),
        Response::Conversations { conversations } if conversations.iter().any(|record| record.id == ids[0] && record.archived)
    ));
    client.request(Request::Shutdown).await.unwrap();
    assert!(runtime.wait().unwrap().success());
}

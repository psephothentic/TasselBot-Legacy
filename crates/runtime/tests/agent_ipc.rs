use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tasselbot_protocol::{Request, Response, RunStatus};
use tasselbot_runtime::{RuntimePaths, client::IpcClient};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn launch(paths: &RuntimePaths, client: &IpcClient) -> Server {
    let server = Server(
        Command::new(env!("CARGO_BIN_EXE_tasselbot-runtime"))
            .arg("--data-dir")
            .arg(&paths.data_dir)
            .arg("--socket-path")
            .arg(&paths.socket_path)
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    tokio::time::timeout(Duration::from_secs(5), async {
        while client.request(Request::Health).await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    server
}

async fn wait_for(client: &IpcClient, id: &str, status: RunStatus) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let Response::Run { run: Some(run) } = client
                .request(Request::GetRun { run_id: id.into() })
                .await
                .unwrap()
            else {
                panic!("run missing")
            };
            if run.status == status {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
}

async fn prompts(client: &IpcClient, id: &str) -> Vec<String> {
    let Response::Events { events, .. } = client
        .request(Request::ListEvents {
            run_id: id.into(),
            after_sequence: 0,
            limit: 100,
        })
        .await
        .unwrap()
    else {
        panic!("missing events")
    };
    events
        .iter()
        .filter(|e| e.event_type == "approval.requested")
        .map(|e| e.payload["approval_id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn crash_during_second_approval_restores_exact_pending_action() {
    let dir = tempfile::tempdir().unwrap();
    let paths = RuntimePaths::resolve(
        Some(dir.path().join("data")),
        Some(dir.path().join("run/s")),
    )
    .unwrap();
    let client = IpcClient::new(&paths);
    let first = launch(&paths, &client).await;
    let Response::ObjectiveCreated { run, .. } = client
        .request(Request::CreateObjective {
            agent_id: "fixture".into(),
            request: "Write two controlled markers".into(),
            success_conditions: vec!["marker:first".into(), "marker:second".into()],
            background_authorized: false,
        })
        .await
        .unwrap()
    else {
        panic!("objective missing")
    };
    let id = run.id;
    client
        .request(Request::StartRun { run_id: id.clone() })
        .await
        .unwrap();
    client
        .request(Request::EnableAgent {
            run_id: id.clone(),
            limits: Default::default(),
        })
        .await
        .unwrap();
    wait_for(&client, &id, RunStatus::WaitingForApproval).await;
    let approval_id = prompts(&client, &id).await.remove(0);
    client
        .request(Request::Approve {
            approval_id,
            allow: true,
        })
        .await
        .unwrap();
    let second = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let ids = prompts(&client, &id).await;
            if ids.len() == 2 {
                break ids[1].clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let artifacts = paths.artifacts_dir.join(&id);
    assert_eq!(std::fs::read_dir(&artifacts).unwrap().count(), 1);
    drop(first);
    let _restarted = launch(&paths, &client).await;
    assert_eq!(prompts(&client, &id).await[1], second);
    client
        .request(Request::Approve {
            approval_id: second,
            allow: true,
        })
        .await
        .unwrap();
    wait_for(&client, &id, RunStatus::Completed).await;
    assert_eq!(prompts(&client, &id).await.len(), 2);
    assert_eq!(std::fs::read_dir(artifacts).unwrap().count(), 2);
    client.request(Request::Shutdown).await.unwrap();
}

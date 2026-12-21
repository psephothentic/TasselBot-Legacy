use crate::error::{Result, RuntimeError};
use crate::paths::ensure_private_dir;
use crate::policy::{PermitSigner, SignedPermit, canonical_demo_args};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use tasselbot_protocol::{DispatchIntentRecord, DispatchStatus};
use uuid::Uuid;

pub const EXECUTION_PROVIDER_PROTOCOL_VERSION: u16 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub protocol_version: u16,
    pub provider_id: String,
    pub persistent: bool,
    pub host_mount_access: bool,
    pub network_access: bool,
    pub user_visible: bool,
    pub isolation_facts: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct AuthorizedExecution {
    pub intent: DispatchIntentRecord,
    pub permit: SignedPermit,
    pub message: String,
    pub args_json: String,
}

#[derive(Clone, Debug)]
pub struct ProviderResult {
    pub outcome: DispatchStatus,
    pub effect_state: String,
    pub output: Value,
}

#[derive(Clone, Debug)]
pub enum Reconciliation {
    Confirmed(Value),
    NotStarted(Value),
    Unknown(Value),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InterruptResult {
    Quiescent,
    StillRunning,
    Unknown,
}

pub trait ExecutionProvider: Send + Sync {
    fn capabilities(&self) -> ProviderCapabilities;
    fn execute(&self, request: AuthorizedExecution) -> Result<ProviderResult>;
    fn interrupt(&self, dispatch_id: &str) -> InterruptResult;
    fn reconcile(&self, intent: &DispatchIntentRecord) -> Reconciliation;
}

#[derive(Clone)]
pub struct DemoArtifactProvider {
    artifacts_root: PathBuf,
    signer: PermitSigner,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MarkerArtifact {
    format_version: u16,
    run_id: String,
    dispatch_id: String,
    args_digest: String,
    message: String,
    created_at: String,
}

impl DemoArtifactProvider {
    pub fn new(artifacts_root: impl Into<PathBuf>, signer: PermitSigner) -> Self {
        Self {
            artifacts_root: artifacts_root.into(),
            signer,
        }
    }

    fn artifact_path(&self, run_id: &str, dispatch_id: &str) -> Result<PathBuf> {
        Uuid::parse_str(run_id)
            .map_err(|_| RuntimeError::InvalidRequest("run ID is malformed".into()))?;
        Uuid::parse_str(dispatch_id)
            .map_err(|_| RuntimeError::InvalidRequest("dispatch ID is malformed".into()))?;
        Ok(self
            .artifacts_root
            .join(run_id)
            .join(format!("{dispatch_id}.json")))
    }

    fn inspect_artifact(&self, intent: &DispatchIntentRecord) -> Reconciliation {
        let path = match self.artifact_path(&intent.run_id, &intent.dispatch_id) {
            Ok(path) => path,
            Err(error) => return Reconciliation::Unknown(json!({"reason": error.to_string()})),
        };
        match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<MarkerArtifact>(&bytes) {
                Ok(artifact)
                    if artifact.dispatch_id == intent.dispatch_id
                        && artifact.run_id == intent.run_id
                        && artifact.args_digest == intent.args_digest =>
                {
                    Reconciliation::Confirmed(json!({
                        "artifact_path": path,
                        "content_sha256": hex::encode(sha2::Sha256::digest(artifact.message.as_bytes())),
                        "reconciled": true
                    }))
                }
                _ => Reconciliation::Unknown(
                    json!({"reason": "artifact does not match committed intent"}),
                ),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Reconciliation::NotStarted(json!({"reason": "atomic marker artifact is absent"}))
            }
            Err(error) => Reconciliation::Unknown(
                json!({"reason": format!("artifact inspection failed: {error}")}),
            ),
        }
    }

    fn write_artifact(&self, intent: &DispatchIntentRecord, message: &str) -> Result<Value> {
        let path = self.artifact_path(&intent.run_id, &intent.dispatch_id)?;
        let parent = path
            .parent()
            .ok_or_else(|| RuntimeError::Internal("artifact path has no parent".into()))?;
        ensure_private_dir(parent)?;
        if path.exists() {
            return match self.inspect_artifact(intent) {
                Reconciliation::Confirmed(output) => Ok(output),
                _ => Err(RuntimeError::Conflict(
                    "artifact path already contains different content".into(),
                )),
            };
        }
        let artifact = MarkerArtifact {
            format_version: 1,
            run_id: intent.run_id.clone(),
            dispatch_id: intent.dispatch_id.clone(),
            args_digest: intent.args_digest.clone(),
            message: message.to_string(),
            created_at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        let bytes = serde_json::to_vec_pretty(&artifact)?;
        let temporary = parent.join(format!(".{}.{}.tmp", intent.dispatch_id, Uuid::new_v4()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &path)?;
        if let Ok(directory) = fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(json!({
            "artifact_path": path,
            "content_sha256": hex::encode(sha2::Sha256::digest(message.as_bytes())),
            "reconciled": false
        }))
    }
}

impl ExecutionProvider for DemoArtifactProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            protocol_version: EXECUTION_PROVIDER_PROTOCOL_VERSION,
            provider_id: "local.demo-artifact.v1".into(),
            persistent: true,
            host_mount_access: false,
            network_access: false,
            user_visible: true,
            isolation_facts: vec![
                "writes only below the application-managed artifacts directory".into(),
                "does not execute shell commands or access arbitrary paths".into(),
                "artifact contents are local task data".into(),
            ],
        }
    }

    fn execute(&self, request: AuthorizedExecution) -> Result<ProviderResult> {
        if request.intent.status != DispatchStatus::Dispatching {
            return Err(RuntimeError::PermitInvalid);
        }
        self.signer
            .verify_intent(&request.permit, &request.intent)?;
        let target = format!("artifact:{}", request.intent.run_id);
        let (args_json, digest) = canonical_demo_args(&request.message, &target)?;
        if request.intent.target_resource != target
            || request.intent.tool_id != "demo.write_marker"
            || request.intent.capability != "demo.artifact.write"
            || request.intent.args_digest != digest
            || request.intent.grant_id != request.permit.claims.authorization_id
        {
            return Err(RuntimeError::PermitInvalid);
        }
        let stored_args: Value = serde_json::from_str(&args_json)?;
        let intent_args: Value = serde_json::from_str(&request.args_json)?;
        if stored_args != intent_args {
            return Err(RuntimeError::PermitInvalid);
        }
        let output = self.write_artifact(&request.intent, &request.message)?;
        Ok(ProviderResult {
            outcome: DispatchStatus::Completed,
            effect_state: "confirmed".into(),
            output,
        })
    }

    fn interrupt(&self, _dispatch_id: &str) -> InterruptResult {
        // The only initial action is a bounded atomic artifact write; there is no process to terminate.
        InterruptResult::Quiescent
    }

    fn reconcile(&self, intent: &DispatchIntentRecord) -> Reconciliation {
        self.inspect_artifact(intent)
    }
}

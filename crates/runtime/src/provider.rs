use crate::error::{Result, RuntimeError};
use crate::paths::{ensure_private_dir, verify_private_dir};
use crate::policy::{PermitSigner, SignedPermit, canonical_demo_args};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
#[cfg(not(unix))]
use std::fs::File;
use std::fs::{self, OpenOptions};
use std::future::Future;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::pin::Pin;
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

pub type ProviderFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Provider adapters receive one runtime-authorized dispatch plus its scoped
/// signed permit. They never receive the IPC authentication token, policy
/// broker, or Store handle, so they cannot grant capabilities or approve work.
pub trait ExecutionProvider: Send + Sync {
    fn capabilities(&self) -> ProviderCapabilities;
    fn execute<'a>(
        &'a self,
        request: AuthorizedExecution,
    ) -> ProviderFuture<'a, Result<ProviderResult>>;
    fn interrupt<'a>(&'a self, dispatch_id: &'a str) -> ProviderFuture<'a, InterruptResult>;
    fn reconcile<'a>(
        &'a self,
        intent: &'a DispatchIntentRecord,
    ) -> ProviderFuture<'a, Reconciliation>;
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
        let parent = path.parent().expect("artifact path has a parent");
        if let Err(error) = verify_private_dir(parent) {
            if matches!(&error, RuntimeError::Io(io) if io.kind() == std::io::ErrorKind::NotFound) {
                return Reconciliation::NotStarted(
                    json!({"reason": "artifact directory or marker is absent"}),
                );
            }
            return Reconciliation::Unknown(json!({"reason": error.to_string()}));
        }
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Reconciliation::NotStarted(
                    json!({"reason": "atomic marker artifact is absent"}),
                );
            }
            Err(error) => {
                return Reconciliation::Unknown(
                    json!({"reason": format!("artifact inspection failed: {error}")}),
                );
            }
        };
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Reconciliation::Unknown(json!({"reason": "artifact is not a regular file"}));
        }
        #[cfg(unix)]
        let mut file = {
            use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
            // SAFETY: geteuid has no preconditions and returns the current process UID.
            let current_uid = unsafe { libc::geteuid() };
            if metadata.uid() != current_uid || metadata.permissions().mode() & 0o077 != 0 {
                return Reconciliation::Unknown(
                    json!({"reason": "artifact owner or permissions are unsafe"}),
                );
            }
            let mut options = OpenOptions::new();
            options
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
            match options.open(&path) {
                Ok(file) => file,
                Err(error) => {
                    return Reconciliation::Unknown(
                        json!({"reason": format!("artifact open failed: {error}")}),
                    );
                }
            }
        };
        #[cfg(not(unix))]
        let mut file = match File::open(&path) {
            Ok(file) => file,
            Err(error) => {
                return Reconciliation::Unknown(
                    json!({"reason": format!("artifact open failed: {error}")}),
                );
            }
        };
        if metadata.len() > 64 * 1024 {
            return Reconciliation::Unknown(json!({"reason": "artifact exceeds size limit"}));
        }
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        if let Err(error) = file.read_to_end(&mut bytes) {
            return Reconciliation::Unknown(
                json!({"reason": format!("artifact read failed: {error}")}),
            );
        }
        match serde_json::from_slice::<MarkerArtifact>(&bytes) {
            Ok(artifact) => {
                let computed_digest =
                    canonical_demo_args(&artifact.message, &intent.target_resource)
                        .map(|(_, digest)| digest);
                match computed_digest {
                    Ok(digest)
                        if artifact.format_version == 1
                            && artifact.dispatch_id == intent.dispatch_id
                            && artifact.run_id == intent.run_id
                            && artifact.args_digest == digest
                            && intent.args_digest == digest
                            && intent.target_resource == format!("artifact:{}", intent.run_id)
                            && intent.tool_id == "demo.write_marker"
                            && intent.capability == "demo.artifact.write" =>
                    {
                        Reconciliation::Confirmed(json!({
                            "artifact_path": path,
                            "content_sha256": hex::encode(sha2::Sha256::digest(artifact.message.as_bytes())),
                            "reconciled": true
                        }))
                    }
                    _ => Reconciliation::Unknown(
                        json!({"reason": "artifact contents or canonical arguments do not match committed intent"}),
                    ),
                }
            }
            Err(error) => Reconciliation::Unknown(
                json!({"reason": format!("artifact is malformed: {error}")}),
            ),
        }
    }

    fn write_artifact(&self, intent: &DispatchIntentRecord, message: &str) -> Result<Value> {
        let (_, requested_digest) = canonical_demo_args(message, &intent.target_resource)?;
        if requested_digest != intent.args_digest {
            return Err(RuntimeError::PermitInvalid);
        }
        ensure_private_dir(&self.artifacts_root)?;
        let path = self.artifact_path(&intent.run_id, &intent.dispatch_id)?;
        let parent = path
            .parent()
            .ok_or_else(|| RuntimeError::Internal("artifact path has no parent".into()))?;
        ensure_private_dir(parent)?;
        if fs::symlink_metadata(&path).is_ok() {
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
        let publish = fs::hard_link(&temporary, &path);
        let _ = fs::remove_file(&temporary);
        if let Err(error) = publish {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                return match self.inspect_artifact(intent) {
                    Reconciliation::Confirmed(output) => Ok(output),
                    _ => Err(RuntimeError::Conflict(
                        "artifact path already contains different content".into(),
                    )),
                };
            }
            return Err(error.into());
        }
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

    fn execute<'a>(
        &'a self,
        request: AuthorizedExecution,
    ) -> ProviderFuture<'a, Result<ProviderResult>> {
        let provider = self.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || provider.execute_sync(request))
                .await
                .map_err(|error| {
                    RuntimeError::Internal(format!("artifact worker failed: {error}"))
                })?
        })
    }

    fn interrupt<'a>(&'a self, _dispatch_id: &'a str) -> ProviderFuture<'a, InterruptResult> {
        Box::pin(async { InterruptResult::Quiescent })
    }

    fn reconcile<'a>(
        &'a self,
        intent: &'a DispatchIntentRecord,
    ) -> ProviderFuture<'a, Reconciliation> {
        let provider = self.clone();
        let intent = intent.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || provider.inspect_artifact(&intent))
                .await
                .unwrap_or_else(|error| {
                    Reconciliation::Unknown(
                        json!({"reason": format!("artifact inspection worker failed: {error}")}),
                    )
                })
        })
    }
}

impl DemoArtifactProvider {
    fn execute_sync(&self, request: AuthorizedExecution) -> Result<ProviderResult> {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_intent(message: &str) -> DispatchIntentRecord {
        let run_id = Uuid::new_v4().to_string();
        let dispatch_id = Uuid::new_v4().to_string();
        let target_resource = format!("artifact:{run_id}");
        let (_, args_digest) = canonical_demo_args(message, &target_resource).unwrap();
        DispatchIntentRecord {
            dispatch_id: dispatch_id.clone(),
            run_id,
            step_id: "step-test".into(),
            call_id: "call-test".into(),
            tool_id: "demo.write_marker".into(),
            capability: "demo.artifact.write".into(),
            args_digest,
            target_resource,
            grant_id: Uuid::new_v4().to_string(),
            status: DispatchStatus::Dispatching,
            fencing_token: 7,
            idempotency_key: dispatch_id,
            created_at: "now".into(),
            updated_at: "now".into(),
        }
    }

    fn provider(directory: &tempfile::TempDir) -> DemoArtifactProvider {
        DemoArtifactProvider::new(
            directory.path().join("artifacts"),
            PermitSigner::new(vec![17; 32]).unwrap(),
        )
    }

    #[test]
    fn artifact_contents_are_rehashed_against_committed_intent() {
        let directory = tempfile::tempdir().unwrap();
        let provider = provider(&directory);
        let intent = test_intent("original marker");
        provider.write_artifact(&intent, "original marker").unwrap();
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Confirmed(_)
        ));

        let path = provider
            .artifact_path(&intent.run_id, &intent.dispatch_id)
            .unwrap();
        let mut artifact: MarkerArtifact =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        artifact.message = "tampered marker".into();
        fs::write(&path, serde_json::to_vec(&artifact).unwrap()).unwrap();
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Unknown(_)
        ));

        fs::write(&path, b"{broken").unwrap();
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Unknown(_)
        ));
    }

    #[test]
    fn artifact_creation_is_atomic_idempotent_and_rejects_mismatched_content() {
        let directory = tempfile::tempdir().unwrap();
        let provider = provider(&directory);
        let intent = test_intent("atomic marker");
        provider.write_artifact(&intent, "atomic marker").unwrap();
        assert!(provider.write_artifact(&intent, "atomic marker").is_ok());
        assert!(
            provider
                .write_artifact(&intent, "different marker")
                .is_err()
        );
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Confirmed(_)
        ));
    }

    #[test]
    fn missing_artifact_reconciliation_does_not_create_directories() {
        let directory = tempfile::tempdir().unwrap();
        let provider = provider(&directory);
        let intent = test_intent("not started");
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::NotStarted(_)
        ));
        assert!(!provider.artifacts_root.exists());
    }

    #[cfg(unix)]
    #[test]
    fn artifact_reconciliation_rejects_symlink_files_and_directories() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        let provider = provider(&directory);
        let intent = test_intent("safe marker");
        provider.write_artifact(&intent, "safe marker").unwrap();
        let path = provider
            .artifact_path(&intent.run_id, &intent.dispatch_id)
            .unwrap();
        let outside = directory.path().join("outside.json");
        fs::write(&outside, fs::read(&path).unwrap()).unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&outside, &path).unwrap();
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Unknown(_)
        ));
        assert!(serde_json::from_slice::<MarkerArtifact>(&fs::read(&outside).unwrap()).is_ok());

        fs::remove_file(&path).unwrap();
        let run_dir = path.parent().unwrap();
        fs::remove_dir(run_dir).unwrap();
        let external_dir = directory.path().join("external-run");
        fs::create_dir(&external_dir).unwrap();
        symlink(&external_dir, run_dir).unwrap();
        assert!(matches!(
            provider.inspect_artifact(&intent),
            Reconciliation::Unknown(_)
        ));
        assert!(provider.write_artifact(&intent, "safe marker").is_err());
    }
}

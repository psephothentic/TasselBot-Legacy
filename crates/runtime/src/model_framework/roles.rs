//! Model role routing, advisory-only approval assessment, and backend configuration CRUD.

use super::{
    Config, ConnectionConfig, Effort, Error, MAX_CONFIG, ModelFramework, Target,
    auth::CredentialStore,
    catalog::{ProviderDescriptor, SupportStatus, capability_matrix, lookup_provider},
    default_credential_store, invalid,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::OpenOptions,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ModelRoleKind {
    Main,
    Approval,
    Image,
    Video,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RoleTarget {
    pub connection: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<Effort>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct RoleRoutingConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<RoleTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_fallbacks: Vec<RoleTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<RoleTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approval_fallbacks: Vec<RoleTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<RoleTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<RoleTarget>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub agent_overrides: HashMap<String, RoleTarget>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRecommendation {
    LowRisk,
    NeedsReview,
    HighRisk,
}

/// Advisory-only assessment from an approval-assistance model.
/// Cannot independently grant permissions or bypass the deterministic authorization broker.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ApprovalAssessment {
    pub recommendation: ApprovalRecommendation,
    pub summary: String,
    pub advisory_only: bool,
}

impl ApprovalAssessment {
    pub fn advisory(recommendation: ApprovalRecommendation, summary: impl Into<String>) -> Self {
        Self {
            recommendation,
            summary: summary.into(),
            advisory_only: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Connected,
    CredentialsMissing,
    Blocked,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConnectionSummary {
    pub id: String,
    pub provider: Option<String>,
    pub display_name: String,
    pub protocol: super::Protocol,
    pub free_only: bool,
    pub status: ConnectionStatus,
    pub model_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PersistedModelSettings {
    config: Config,
    roles: RoleRoutingConfig,
}

/// Backend registry manager for adding, validating, listing, updating, and disconnecting
/// provider connections and managing role routes without storing raw secrets in config.
pub struct ModelRegistryManager {
    config: Config,
    roles: RoleRoutingConfig,
    credentials: Arc<dyn CredentialStore>,
    backing_path: Option<PathBuf>,
}

impl ModelRegistryManager {
    pub fn new(credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            config: Config {
                connections: Vec::new(),
                route: Vec::new(),
                retries_per_target: 0,
            },
            roles: RoleRoutingConfig::default(),
            credentials,
            backing_path: None,
        }
    }

    pub fn open(path: &Path, credentials: Arc<dyn CredentialStore>) -> Result<Self, Error> {
        if let Ok(meta) = std::fs::symlink_metadata(path)
            && meta.file_type().is_symlink()
        {
            return Err(invalid("refusing symlink model settings file"));
        }
        if !path.exists() {
            return Ok(Self {
                config: Config {
                    connections: Vec::new(),
                    route: Vec::new(),
                    retries_per_target: 0,
                },
                roles: RoleRoutingConfig::default(),
                credentials,
                backing_path: Some(path.to_path_buf()),
            });
        }
        let file =
            std::fs::File::open(path).map_err(|_| invalid("could not open model settings"))?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid("could not read model settings"))?;
        if bytes.len() as u64 > MAX_CONFIG {
            return Err(invalid("model settings exceed size limit"));
        }
        let persisted: PersistedModelSettings =
            serde_json::from_slice(&bytes).map_err(|_| invalid("invalid model settings"))?;
        let mut mgr = Self {
            config: persisted.config,
            roles: persisted.roles,
            credentials,
            backing_path: Some(path.to_path_buf()),
        };
        for conn in &mgr.config.connections {
            mgr.validate_connection_entry(conn)?;
        }
        mgr.sync_default_route();
        Ok(mgr)
    }

    pub fn with_default_store(path: &Path) -> Result<Self, Error> {
        Self::open(path, default_credential_store())
    }

    pub fn save(&self) -> Result<(), Error> {
        let Some(path) = &self.backing_path else {
            return Ok(());
        };
        let parent = path
            .parent()
            .ok_or_else(|| invalid("model settings path has no parent"))?;
        let temp = parent.join(format!(".models-{}.tmp", uuid::Uuid::new_v4()));
        let payload = serde_json::to_vec_pretty(&PersistedModelSettings {
            config: self.config.clone(),
            roles: self.roles.clone(),
        })
        .map_err(|_| invalid("failed to serialize model settings"))?;
        #[cfg(unix)]
        let mut file = {
            use std::os::unix::fs::OpenOptionsExt;
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temp)
                .map_err(|_| {
                    Error::Unavailable("failed to create model settings temp file".into())
                })?
        };
        #[cfg(not(unix))]
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|_| Error::Unavailable("failed to create model settings temp file".into()))?;
        file.write_all(&payload)
            .and_then(|_| file.sync_all())
            .map_err(|_| Error::Unavailable("failed to write model settings".into()))?;
        std::fs::rename(&temp, path)
            .map_err(|_| Error::Unavailable("failed to commit model settings".into()))?;
        Ok(())
    }

    pub fn has_active_route(&self) -> bool {
        self.roles.main.is_some() && !self.config.route.is_empty()
    }

    pub fn snapshot(&self) -> (Config, RoleRoutingConfig) {
        (self.config.clone(), self.roles.clone())
    }

    pub fn restore(&mut self, snapshot: (Config, RoleRoutingConfig)) {
        self.config = snapshot.0;
        self.roles = snapshot.1;
    }

    pub fn apply_upsert_in_memory(&mut self, conn: ConnectionConfig) -> Result<(), Error> {
        self.validate_connection_entry(&conn)?;
        if let Some(slot) = self.config.connections.iter_mut().find(|c| c.id == conn.id) {
            *slot = conn;
        } else {
            self.config.connections.push(conn);
        }
        self.sync_default_route();
        Ok(())
    }

    pub fn apply_disconnect_in_memory(&mut self, connection_id: &str) -> Result<(), Error> {
        let before = self.config.connections.len();
        self.config.connections.retain(|c| c.id != connection_id);
        if self.config.connections.len() == before {
            return Err(invalid("unknown model connection"));
        }
        if self
            .roles
            .main
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.main = None;
        }
        self.roles
            .main_fallbacks
            .retain(|t| t.connection != connection_id);
        if self
            .roles
            .approval
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.approval = None;
        }
        self.roles
            .approval_fallbacks
            .retain(|t| t.connection != connection_id);
        if self
            .roles
            .image
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.image = None;
        }
        if self
            .roles
            .video
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.video = None;
        }
        self.roles
            .agent_overrides
            .retain(|_, t| t.connection != connection_id);
        self.sync_default_route();
        Ok(())
    }

    pub fn apply_roles_in_memory(&mut self, roles: RoleRoutingConfig) -> Result<(), Error> {
        for target in roles
            .main
            .iter()
            .chain(roles.main_fallbacks.iter())
            .chain(roles.approval.iter())
            .chain(roles.approval_fallbacks.iter())
            .chain(roles.image.iter())
            .chain(roles.video.iter())
            .chain(roles.agent_overrides.values())
        {
            self.validate_role_target(target)?;
        }
        self.roles = roles;
        self.sync_default_route();
        Ok(())
    }

    pub fn credential_store(&self) -> Arc<dyn CredentialStore> {
        Arc::clone(&self.credentials)
    }

    pub fn capability_matrix(&self) -> &'static [ProviderDescriptor] {
        capability_matrix()
    }

    pub fn add_connection(&mut self, conn: ConnectionConfig) -> Result<(), Error> {
        if self.config.connections.iter().any(|c| c.id == conn.id) {
            return Err(invalid("duplicate model connection"));
        }
        self.validate_connection_entry(&conn)?;
        self.config.connections.push(conn);
        self.sync_default_route();
        self.save()?;
        Ok(())
    }

    pub fn update_connection(&mut self, conn: ConnectionConfig) -> Result<(), Error> {
        self.validate_connection_entry(&conn)?;
        let slot = self
            .config
            .connections
            .iter_mut()
            .find(|c| c.id == conn.id)
            .ok_or_else(|| invalid("unknown model connection"))?;
        *slot = conn;
        self.sync_default_route();
        self.save()?;
        Ok(())
    }

    pub fn disconnect_connection(&mut self, connection_id: &str) -> Result<(), Error> {
        let before = self.config.connections.len();
        self.config.connections.retain(|c| c.id != connection_id);
        if self.config.connections.len() == before {
            return Err(invalid("unknown model connection"));
        }
        self.credentials.delete(connection_id)?;
        if self
            .roles
            .main
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.main = None;
        }
        self.roles
            .main_fallbacks
            .retain(|t| t.connection != connection_id);
        if self
            .roles
            .approval
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.approval = None;
        }
        self.roles
            .approval_fallbacks
            .retain(|t| t.connection != connection_id);
        if self
            .roles
            .image
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.image = None;
        }
        if self
            .roles
            .video
            .as_ref()
            .is_some_and(|t| t.connection == connection_id)
        {
            self.roles.video = None;
        }
        self.roles
            .agent_overrides
            .retain(|_, t| t.connection != connection_id);
        self.sync_default_route();
        self.save()?;
        Ok(())
    }

    pub fn list_connections(&self) -> Result<Vec<ConnectionSummary>, Error> {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let mut out = Vec::with_capacity(self.config.connections.len());
        for conn in &self.config.connections {
            let descriptor = conn.provider.as_deref().and_then(lookup_provider);
            let blocked =
                descriptor.is_some_and(|d| d.status == SupportStatus::UnsupportedOrBlocked);
            let stored = self.credentials.load(&conn.id)?;
            let has_stored = stored.as_ref().is_some_and(|cred| !cred.is_expired(now_ms));
            let has_cred = conn.loopback
                || conn
                    .credential_env
                    .as_deref()
                    .is_some_and(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()))
                || has_stored;
            let status = if blocked {
                ConnectionStatus::Blocked
            } else if has_cred {
                ConnectionStatus::Connected
            } else {
                ConnectionStatus::CredentialsMissing
            };
            out.push(ConnectionSummary {
                id: conn.id.clone(),
                provider: conn.provider.clone(),
                display_name: descriptor
                    .map(|d| d.display_name.to_owned())
                    .unwrap_or_else(|| conn.id.clone()),
                protocol: conn.protocol,
                free_only: conn.free_only,
                status,
                model_ids: conn.models.iter().map(|m| m.id.clone()).collect(),
            });
        }
        Ok(out)
    }

    pub fn set_role_routing(&mut self, roles: RoleRoutingConfig) -> Result<(), Error> {
        for target in roles
            .main
            .iter()
            .chain(roles.main_fallbacks.iter())
            .chain(roles.approval.iter())
            .chain(roles.approval_fallbacks.iter())
            .chain(roles.image.iter())
            .chain(roles.video.iter())
            .chain(roles.agent_overrides.values())
        {
            self.validate_role_target(target)?;
        }
        self.roles = roles;
        self.sync_default_route();
        self.save()?;
        Ok(())
    }

    pub fn role_routing(&self) -> &RoleRoutingConfig {
        &self.roles
    }

    pub fn resolve_role_route(
        &self,
        role: ModelRoleKind,
        agent_id: Option<&str>,
    ) -> Result<Vec<RoleTarget>, Error> {
        let mut route = Vec::new();
        match role {
            ModelRoleKind::Main => {
                if let Some(id) = agent_id
                    && let Some(override_target) = self.roles.agent_overrides.get(id)
                {
                    route.push(override_target.clone());
                }
                if let Some(primary) = &self.roles.main
                    && !route.contains(primary)
                {
                    route.push(primary.clone());
                }
                for fb in &self.roles.main_fallbacks {
                    if !route.contains(fb) {
                        route.push(fb.clone());
                    }
                }
            }
            ModelRoleKind::Approval => {
                if let Some(primary) = &self.roles.approval {
                    route.push(primary.clone());
                }
                for fb in &self.roles.approval_fallbacks {
                    if !route.contains(fb) {
                        route.push(fb.clone());
                    }
                }
            }
            ModelRoleKind::Image => {
                if let Some(primary) = &self.roles.image {
                    route.push(primary.clone());
                }
            }
            ModelRoleKind::Video => {
                if let Some(primary) = &self.roles.video {
                    route.push(primary.clone());
                }
            }
        }
        // Enforce free_only isolation: if the primary target is on a free_only connection,
        // strip any fallback target that is NOT on a free_only connection.
        if let Some(first) = route.first()
            && self.is_free_only_connection(&first.connection)
        {
            route.retain(|target| self.is_free_only_connection(&target.connection));
        }
        Ok(route)
    }

    pub fn build_framework(&self) -> Result<ModelFramework, Error> {
        if self.roles.main.is_none() || self.config.route.is_empty() {
            return Err(invalid(
                "main model selection is required before activating inference",
            ));
        }
        let bytes = serde_json::to_vec(&self.config)
            .map_err(|_| invalid("failed to serialize model framework config"))?;
        ModelFramework::from_json_with_store(&bytes, Arc::clone(&self.credentials))
    }

    fn is_free_only_connection(&self, connection_id: &str) -> bool {
        self.config
            .connections
            .iter()
            .find(|c| c.id == connection_id)
            .is_some_and(|c| c.free_only)
    }

    fn validate_role_target(&self, target: &RoleTarget) -> Result<(), Error> {
        let conn = self
            .config
            .connections
            .iter()
            .find(|c| c.id == target.connection)
            .ok_or_else(|| invalid("role target references unknown connection"))?;
        if !conn.models.iter().any(|m| m.id == target.model) {
            return Err(invalid("role target references unknown model card"));
        }
        Ok(())
    }

    fn validate_connection_entry(&self, conn: &ConnectionConfig) -> Result<(), Error> {
        if let Some(provider_id) = &conn.provider {
            let desc = lookup_provider(provider_id)
                .ok_or_else(|| invalid("unknown provider in inventory"))?;
            if desc.status == SupportStatus::UnsupportedOrBlocked {
                return Err(invalid(desc.status_note));
            }
            if !desc.supported_protocols.contains(&conn.protocol) {
                return Err(invalid("protocol is not supported by selected provider"));
            }
        }
        let test_cfg = Config {
            connections: vec![conn.clone()],
            route: conn
                .models
                .first()
                .map(|m| {
                    vec![Target {
                        connection: conn.id.clone(),
                        model: m.id.clone(),
                    }]
                })
                .unwrap_or_default(),
            retries_per_target: 0,
        };
        if !test_cfg.route.is_empty() {
            let bytes =
                serde_json::to_vec(&test_cfg).map_err(|_| invalid("invalid connection config"))?;
            ModelFramework::from_json(&bytes)?;
        }
        Ok(())
    }

    fn sync_default_route(&mut self) {
        let Some(primary) = &self.roles.main else {
            self.config.route.clear();
            return;
        };
        let mut route = vec![Target {
            connection: primary.connection.clone(),
            model: primary.model.clone(),
        }];
        for fb in &self.roles.main_fallbacks {
            if route.len() >= 4 {
                break;
            }
            if fb.connection == primary.connection && fb.model == primary.model {
                continue;
            }
            route.push(Target {
                connection: fb.connection.clone(),
                model: fb.model.clone(),
            });
        }
        if self.is_free_only_connection(&primary.connection) {
            route.retain(|t| self.is_free_only_connection(&t.connection));
        }
        self.config.route = route;
    }
}

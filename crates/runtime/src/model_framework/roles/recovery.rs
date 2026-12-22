use super::{Error, ModelRegistryManager, PersistedModelSettings, invalid};
use crate::model_framework::auth::{CredentialStore, StoredCredential};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use uuid::Uuid;

const MAX_JOURNAL: u64 = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Preparing,
    Armed,
    Committed,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    transaction: Uuid,
    phase: Phase,
    previous: PersistedModelSettings,
    connection: Option<String>,
    had_credential: bool,
}

pub(crate) enum CredentialChange<'a> {
    Keep,
    Replace(&'a str, &'a StoredCredential),
    Delete(&'a str),
}

impl CredentialChange<'_> {
    fn connection(&self) -> Option<&str> {
        match self {
            Self::Keep => None,
            Self::Replace(id, _) | Self::Delete(id) => Some(id),
        }
    }

    fn apply(self, credentials: &dyn CredentialStore) -> Result<(), Error> {
        match self {
            Self::Keep => Ok(()),
            Self::Replace(id, secret) => credentials.save(id, secret),
            Self::Delete(id) => credentials.delete(id),
        }
    }
}

pub(super) fn atomic_settings(path: &Path, payload: &[u8]) -> Result<(), Error> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("settings path has no parent"))?;
    let temp = parent.join(format!(".settings-{}.tmp", Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let work = (|| -> std::io::Result<()> {
        let mut file = options.open(&temp)?;
        file.write_all(payload)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        fs::File::open(parent)?.sync_all()
    })();
    if let Err(error) = work {
        match fs::remove_file(&temp) {
            Ok(()) => {}
            Err(cleanup) if cleanup.kind() == std::io::ErrorKind::NotFound => {}
            Err(cleanup) => tracing::warn!(%cleanup, "model settings temp cleanup failed"),
        }
        return Err(Error::Unavailable(format!(
            "model settings write failed: {}",
            error.kind()
        )));
    }
    Ok(())
}

fn persist(path: &Path, journal: &Journal) -> Result<(), Error> {
    let bytes =
        serde_json::to_vec(&journal).map_err(|_| invalid("invalid model transaction record"))?;
    if bytes.len() as u64 > MAX_JOURNAL {
        return Err(invalid("model transaction record exceeds size limit"));
    }
    atomic_settings(path, &bytes)
}

fn backup_id(transaction: Uuid) -> String {
    // Exclamation marks are not legal in provider connection IDs.
    format!("!tasselbot-model-rollback-{transaction}")
}

pub(super) fn recover(path: &Path, credentials: &dyn CredentialStore) -> Result<(), Error> {
    let journal_path = path.with_file_name("models.pending.json");
    let metadata = match fs::symlink_metadata(&journal_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(invalid("could not inspect pending model transaction")),
    };
    if !metadata.is_file() || metadata.len() > MAX_JOURNAL {
        return Err(invalid("invalid pending model transaction file"));
    }
    let bytes =
        fs::read(&journal_path).map_err(|_| invalid("could not read pending model transaction"))?;
    let mut journal: Journal =
        serde_json::from_slice(&bytes).map_err(|_| invalid("invalid pending model transaction"))?;
    if journal.version != 1
        || journal
            .connection
            .as_deref()
            .is_some_and(|id| !super::super::valid_id(id))
    {
        return Err(invalid("unsupported pending model transaction"));
    }
    let backup = backup_id(journal.transaction);
    if journal.phase == Phase::Armed {
        if let Some(connection) = &journal.connection {
            let previous = credentials.load(&backup)?;
            if journal.had_credential != previous.is_some() {
                return Err(invalid(
                    "the Keychain backup for model recovery is missing or inconsistent",
                ));
            }
            if credentials.load(connection)? != previous {
                match previous {
                    Some(ref credential) => credentials.save(connection, credential)?,
                    None => credentials.delete(connection)?,
                }
            }
        }
        let settings = serde_json::to_vec_pretty(&journal.previous)
            .map_err(|_| invalid("could not serialize recovered settings"))?;
        atomic_settings(path, &settings)?;
        // Both stores are consistent before releasing the backup.
        journal.phase = Phase::Committed;
        persist(&journal_path, &journal)?;
    }
    if credentials.load(&backup)?.is_some() {
        credentials.delete(&backup)?;
    }
    fs::remove_file(&journal_path)
        .map_err(|_| invalid("could not remove completed model transaction"))?;
    fs::File::open(journal_path.parent().expect("journal has a parent"))
        .and_then(|parent| parent.sync_all())
        .map_err(|_| invalid("could not synchronize completed model transaction"))?;
    Ok(())
}

impl ModelRegistryManager {
    pub(crate) fn ready(&self) -> Result<(), Error> {
        if self.recovery_required {
            return Err(Error::Unavailable("provider recovery is pending; restart the runtime after restoring storage or Keychain access".into()));
        }
        Ok(())
    }

    pub(crate) fn commit(
        &mut self,
        previous: (super::Config, super::RoleRoutingConfig),
        change: CredentialChange<'_>,
    ) -> Result<(), Error> {
        let result = self.commit_change(&previous, change);
        if let Err(error) = result {
            if let Some(path) = &self.backing_path
                && let Err(recovery) = recover(path, self.credentials.as_ref())
            {
                self.recovery_required = true;
                tracing::error!(%recovery, "provider transaction recovery is pending");
                return Err(Error::Unavailable(format!(
                    "provider update failed and recovery is pending: {recovery}"
                )));
            }
            // A commit-marker write or post-commit cleanup may have failed after
            // durable commit. Stop activation until the on-disk state is reloaded.
            if self.recovery_required {
                return Err(error);
            }
            self.restore(previous);
            return Err(error);
        }
        Ok(())
    }

    fn commit_change(
        &mut self,
        previous: &(super::Config, super::RoleRoutingConfig),
        change: CredentialChange<'_>,
    ) -> Result<(), Error> {
        self.ready()?;
        let Some(path) = &self.backing_path else {
            return change.apply(self.credentials.as_ref());
        };
        let journal_path = path.with_file_name("models.pending.json");
        let connection = change.connection().map(str::to_owned);
        let credential = connection
            .as_deref()
            .map(|id| self.credentials.load(id))
            .transpose()?
            .flatten();
        let mut journal = Journal {
            version: 1,
            transaction: Uuid::new_v4(),
            phase: Phase::Preparing,
            previous: PersistedModelSettings {
                config: previous.0.clone(),
                roles: previous.1.clone(),
            },
            connection,
            had_credential: credential.is_some(),
        };
        persist(&journal_path, &journal)?;
        if let Some(credential) = credential {
            self.credentials
                .save(&backup_id(journal.transaction), &credential)?;
        }
        journal.phase = Phase::Armed;
        persist(&journal_path, &journal)?;
        change.apply(self.credentials.as_ref())?;
        self.save()?;
        journal.phase = Phase::Committed;
        // After this transition begins, a reported filesystem error may be
        // ambiguous. Keep the existing runtime fail-closed until restart.
        if let Err(error) =
            persist(&journal_path, &journal).and_then(|()| recover(path, self.credentials.as_ref()))
        {
            self.recovery_required = true;
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_framework::{ConnectionConfig, auth::InMemoryCredentialStore};
    use std::{
        os::unix::fs::PermissionsExt,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[derive(Default)]
    struct Faults {
        store: InMemoryCredentialStore,
        step: AtomicUsize,
    }

    impl CredentialStore for Faults {
        fn load(&self, id: &str) -> Result<Option<StoredCredential>, Error> {
            self.store.load(id)
        }

        fn save(&self, id: &str, value: &StoredCredential) -> Result<(), Error> {
            if id == "fixture" {
                match self.step.load(Ordering::SeqCst) {
                    1 => {
                        self.store.save(id, value)?;
                        self.step.store(2, Ordering::SeqCst);
                        return Err(invalid("injected write with ambiguous result"));
                    }
                    2 => return Err(invalid("injected rollback failure")),
                    _ => {}
                }
            }
            self.store.save(id, value)
        }

        fn delete(&self, id: &str) -> Result<(), Error> {
            self.store.delete(id)
        }
    }

    #[test]
    fn ambiguous_secret_write_blocks_routes_until_restart_repairs_both_stores() {
        let directory = tempfile::tempdir().unwrap();
        let settings = directory.path().join("models.json");
        let pending = settings.with_file_name("models.pending.json");
        let credentials = Arc::new(Faults::default());
        let mut manager = ModelRegistryManager::open(&settings, credentials.clone()).unwrap();
        let old = StoredCredential::ApiKey {
            key: "fixture-previous-sensitive".into(),
        };
        let new = StoredCredential::ApiKey {
            key: "fixture-replacement-sensitive".into(),
        };
        let config: ConnectionConfig = serde_json::from_value(serde_json::json!({
            "id":"fixture", "protocol":"compatible", "loopback":true,
            "base_url":"http://127.0.0.1:11434/v1", "models": []
        }))
        .unwrap();
        let previous = manager.snapshot();
        manager.apply_upsert_in_memory(config).unwrap();
        manager
            .commit(previous, CredentialChange::Replace("fixture", &old))
            .unwrap();

        let previous = manager.snapshot();
        manager.apply_disconnect_in_memory("fixture").unwrap();
        credentials.step.store(1, Ordering::SeqCst);
        let error = manager
            .commit(previous, CredentialChange::Replace("fixture", &new))
            .unwrap_err();
        assert!(error.to_string().contains("recovery is pending"));
        assert!(manager.list_connections().is_err());
        assert_eq!(credentials.load("fixture").unwrap(), Some(new));
        assert_eq!(
            fs::metadata(&pending).unwrap().permissions().mode() & 0o777,
            0o600
        );
        for path in [&pending, &settings] {
            assert!(!fs::read_to_string(path).unwrap().contains("-sensitive"));
        }
        assert!(ModelRegistryManager::open(&settings, credentials.clone()).is_err());
        credentials.step.store(0, Ordering::SeqCst);
        let recovered = ModelRegistryManager::open(&settings, credentials.clone()).unwrap();
        assert_eq!(credentials.load("fixture").unwrap(), Some(old));
        assert_eq!(recovered.list_connections().unwrap()[0].id, "fixture");
        assert!(!pending.exists());
    }
}

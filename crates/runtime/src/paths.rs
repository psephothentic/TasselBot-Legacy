use crate::error::{Result, RuntimeError};
use std::env;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct RuntimePaths {
    pub data_dir: PathBuf,
    pub ipc_dir: PathBuf,
    pub database_path: PathBuf,
    pub socket_path: PathBuf,
    pub auth_token_path: PathBuf,
    pub permit_key_path: PathBuf,
    pub artifacts_dir: PathBuf,
}

impl RuntimePaths {
    pub fn resolve(data_dir: Option<PathBuf>, socket_path: Option<PathBuf>) -> Result<Self> {
        let data_dir = match data_dir {
            Some(path) => path,
            None => default_data_dir()?,
        };
        let data_dir = absolute_path(data_dir)?;
        let ipc_dir = socket_path
            .as_ref()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| data_dir.join("run"));
        let ipc_dir = absolute_path(ipc_dir)?;
        let socket_path = socket_path
            .map(absolute_path)
            .transpose()?
            .unwrap_or_else(|| ipc_dir.join("runtime.sock"));
        if socket_path.as_os_str().as_encoded_bytes().len() > 100 {
            return Err(RuntimeError::InvalidRequest(
                "Unix socket path is too long; set TASSELBOT_RUNTIME_DIR to a shorter path".into(),
            ));
        }
        Ok(Self {
            database_path: data_dir.join("state.sqlite3"),
            artifacts_dir: data_dir.join("artifacts"),
            auth_token_path: ipc_dir.join("auth.token"),
            permit_key_path: ipc_dir.join("permit.key"),
            data_dir,
            ipc_dir,
            socket_path,
        })
    }

    pub fn prepare(&self) -> Result<()> {
        ensure_private_dir(&self.data_dir)?;
        ensure_private_dir(&self.ipc_dir)?;
        ensure_private_dir(&self.artifacts_dir)?;
        Ok(())
    }
}

pub fn default_data_dir() -> Result<PathBuf> {
    if let Some(path) = env::var_os("TASSELBOT_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| RuntimeError::InvalidRequest("HOME is not set".into()))?;
    #[cfg(target_os = "macos")]
    {
        return Ok(home.join("Library/Application Support/TasselBot"));
    }
    #[cfg(target_os = "linux")]
    {
        let data_home = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        return Ok(data_home.join("TasselBot"));
    }
    #[allow(unreachable_code)]
    Ok(home.join(".tasselbot"))
}

pub fn default_socket_path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("TASSELBOT_SOCKET_PATH") {
        return absolute_path(PathBuf::from(path));
    }
    let paths = RuntimePaths::resolve(None, None)?;
    Ok(paths.socket_path)
}

pub fn absolute_path(path: PathBuf) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(env::current_dir()?.join(path))
    }
}

#[cfg(unix)]
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    fs::create_dir_all(path)?;
    let metadata = fs::metadata(path)?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if metadata.uid() != current_uid {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime directory {} is owned by a different user",
            path.display()
        )));
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

#[cfg(unix)]
pub fn load_or_create_secret(path: &Path, bytes: usize) -> Result<Vec<u8>> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    let parent = path
        .parent()
        .ok_or_else(|| RuntimeError::InvalidRequest("secret path has no parent".into()))?;
    ensure_private_dir(parent)?;
    if path.exists() {
        let metadata = fs::metadata(path)?;
        // SAFETY: geteuid has no preconditions and returns the current process UID.
        let current_uid = unsafe { libc::geteuid() };
        if !metadata.is_file() || metadata.uid() != current_uid {
            return Err(RuntimeError::PermissionRequired(format!(
                "secret file {} has an unsafe owner or type",
                path.display()
            )));
        }
        if metadata.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        let encoded = fs::read_to_string(path)?;
        let decoded = hex::decode(encoded.trim()).map_err(|_| {
            RuntimeError::InvalidRequest(format!("secret file {} is malformed", path.display()))
        })?;
        if decoded.len() != bytes {
            return Err(RuntimeError::InvalidRequest(format!(
                "secret file {} has an unexpected length",
                path.display()
            )));
        }
        return Ok(decoded);
    }

    let mut secret = Vec::with_capacity(bytes);
    while secret.len() < bytes {
        let id = uuid::Uuid::new_v4();
        secret.extend_from_slice(id.as_bytes());
    }
    secret.truncate(bytes);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    use std::io::Write;
    file.write_all(hex::encode(&secret).as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(secret)
}

#[cfg(not(unix))]
pub fn load_or_create_secret(path: &Path, bytes: usize) -> Result<Vec<u8>> {
    if path.exists() {
        let value = hex::decode(fs::read_to_string(path)?.trim())
            .map_err(|_| RuntimeError::InvalidRequest("secret file is malformed".into()))?;
        if value.len() != bytes {
            return Err(RuntimeError::InvalidRequest(
                "secret has wrong length".into(),
            ));
        }
        return Ok(value);
    }
    let mut secret = Vec::new();
    while secret.len() < bytes {
        secret.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    secret.truncate(bytes);
    fs::write(path, hex::encode(&secret))?;
    Ok(secret)
}

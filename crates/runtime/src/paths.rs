use crate::error::{Result, RuntimeError};
use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const RUNTIME_LOCK_NAME: &str = ".tasselbot.runtime.lock";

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

/// Kernel-released exclusive ownership of the durable data and IPC directories.
/// Keeping the file descriptors open keeps both advisory locks held for the
/// lifetime of the runtime. A process crash releases these locks automatically.
pub struct RuntimeOwnership {
    _locks: Vec<File>,
}

impl RuntimePaths {
    /// Resolve the path contract, honoring explicit arguments before environment
    /// variables. `TASSELBOT_RUNTIME_SOCKET` is retained as a compatibility alias.
    pub fn resolve(data_dir: Option<PathBuf>, socket_path: Option<PathBuf>) -> Result<Self> {
        Self::resolve_with_runtime_dir(data_dir, None, socket_path)
    }

    pub fn resolve_with_runtime_dir(
        data_dir: Option<PathBuf>,
        runtime_dir: Option<PathBuf>,
        socket_path: Option<PathBuf>,
    ) -> Result<Self> {
        Self::resolve_using(data_dir, runtime_dir, socket_path, |key| env::var_os(key))
    }

    fn resolve_using<F>(
        data_dir: Option<PathBuf>,
        runtime_dir: Option<PathBuf>,
        socket_path: Option<PathBuf>,
        mut environment: F,
    ) -> Result<Self>
    where
        F: FnMut(&str) -> Option<OsString>,
    {
        let data_dir =
            match data_dir.or_else(|| environment("TASSELBOT_DATA_DIR").map(PathBuf::from)) {
                Some(path) => path,
                None => default_data_dir_without_override()?,
            };
        let data_dir = absolute_path(data_dir)?;

        let configured_socket = socket_path
            .or_else(|| environment("TASSELBOT_SOCKET_PATH").map(PathBuf::from))
            .or_else(|| environment("TASSELBOT_RUNTIME_SOCKET").map(PathBuf::from));
        let runtime_dir =
            runtime_dir.or_else(|| environment("TASSELBOT_RUNTIME_DIR").map(PathBuf::from));

        // An explicit socket path owns token discovery: auth.token and permit.key
        // always live next to the socket the clients actually connect to.
        let ipc_dir = configured_socket
            .as_ref()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .or(runtime_dir)
            .unwrap_or_else(|| data_dir.join("run"));
        let ipc_dir = absolute_path(ipc_dir)?;
        let socket_path = configured_socket
            .map(absolute_path)
            .transpose()?
            .unwrap_or_else(|| ipc_dir.join("runtime.sock"));

        let capacity = socket_path_capacity();
        if socket_path.as_os_str().as_encoded_bytes().len() + 1 > capacity {
            return Err(RuntimeError::InvalidRequest(format!(
                "Unix socket path exceeds this platform's {capacity}-byte limit; set --runtime-dir or TASSELBOT_RUNTIME_DIR to a shorter path"
            )));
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

    /// Prepare application-managed directories without changing permissions on
    /// an existing directory. Runtime startup uses `acquire_ownership` before
    /// creating artifacts, secrets, or opening the database.
    pub fn prepare(&self) -> Result<()> {
        ensure_private_dir(&self.data_dir)?;
        ensure_private_dir(&self.ipc_dir)?;
        ensure_private_dir(&self.artifacts_dir)?;
        Ok(())
    }

    pub fn acquire_ownership(&self) -> Result<RuntimeOwnership> {
        ensure_private_dir(&self.data_dir)?;
        ensure_private_dir(&self.ipc_dir)?;

        let mut directories = vec![
            fs::canonicalize(&self.data_dir)?,
            fs::canonicalize(&self.ipc_dir)?,
        ];
        directories.sort();
        directories.dedup();

        let mut locks = Vec::with_capacity(directories.len());
        for directory in directories {
            locks.push(acquire_directory_lock(&directory)?);
        }
        Ok(RuntimeOwnership { _locks: locks })
    }
}

pub fn default_data_dir() -> Result<PathBuf> {
    if let Some(path) = env::var_os("TASSELBOT_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    default_data_dir_without_override()
}

fn default_data_dir_without_override() -> Result<PathBuf> {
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
    if let Some(path) =
        env::var_os("TASSELBOT_SOCKET_PATH").or_else(|| env::var_os("TASSELBOT_RUNTIME_SOCKET"))
    {
        return absolute_path(PathBuf::from(path));
    }
    Ok(RuntimePaths::resolve(None, None)?.socket_path)
}

pub fn absolute_path(path: PathBuf) -> Result<PathBuf> {
    let path = if path.is_absolute() {
        path
    } else {
        env::current_dir()?.join(path)
    };
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::Normal(value) => normalized.push(value),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(_) => normalized.push(component.as_os_str()),
        }
    }
    Ok(normalized)
}

#[cfg(unix)]
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

    let path = absolute_path(path.to_path_buf())?;
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => current.push(component.as_os_str()),
            Component::Normal(value) => {
                current.push(value);
                match fs::symlink_metadata(&current) {
                    Ok(metadata) => {
                        if metadata.file_type().is_symlink() || !metadata.is_dir() {
                            return Err(RuntimeError::PermissionRequired(format!(
                                "refusing unsafe runtime directory component {}",
                                current.display()
                            )));
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        let mut builder = fs::DirBuilder::new();
                        builder.mode(0o700);
                        match builder.create(&current) {
                            Ok(()) => {}
                            Err(create_error)
                                if create_error.kind() == std::io::ErrorKind::AlreadyExists => {}
                            Err(create_error) => return Err(create_error.into()),
                        }
                        let created = fs::symlink_metadata(&current)?;
                        if created.file_type().is_symlink() || !created.is_dir() {
                            return Err(RuntimeError::PermissionRequired(format!(
                                "refusing unsafe runtime directory component {}",
                                current.display()
                            )));
                        }
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => {
                return Err(RuntimeError::InvalidRequest(
                    "runtime directory path is not normalized".into(),
                ));
            }
        }
    }

    let metadata = fs::symlink_metadata(&path)?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_dir() || metadata.file_type().is_symlink() || metadata.uid() != current_uid {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime directory {} has an unsafe owner or type",
            path.display()
        )));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime directory {} must already be private (mode 0700)",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(unix)]
pub fn verify_private_dir(path: &Path) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let path = absolute_path(path.to_path_buf())?;
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::RootDir => current.push(component.as_os_str()),
            Component::Normal(value) => {
                current.push(value);
                let metadata = fs::symlink_metadata(&current)?;
                if metadata.file_type().is_symlink() || !metadata.is_dir() {
                    return Err(RuntimeError::PermissionRequired(format!(
                        "refusing unsafe runtime directory component {}",
                        current.display()
                    )));
                }
            }
            Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => {
                return Err(RuntimeError::InvalidRequest(
                    "runtime directory path is not normalized".into(),
                ));
            }
        }
    }
    let metadata = fs::symlink_metadata(&path)?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_dir() || metadata.file_type().is_symlink() || metadata.uid() != current_uid {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime directory {} has an unsafe owner or type",
            path.display()
        )));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime directory {} must already be private (mode 0700)",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

#[cfg(not(unix))]
pub fn verify_private_dir(path: &Path) -> Result<()> {
    if !fs::metadata(path)?.is_dir() {
        return Err(RuntimeError::PermissionRequired(
            "runtime path is not a directory".into(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn acquire_directory_lock(directory: &Path) -> Result<File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

    let path = directory.join(RUNTIME_LOCK_NAME);
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    let file = options.open(&path).map_err(|error| {
        RuntimeError::PermissionRequired(format!(
            "could not securely open runtime ownership file {}: {error}",
            path.display()
        ))
    })?;
    let metadata = file.metadata()?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_file()
        || metadata.uid() != current_uid
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(RuntimeError::PermissionRequired(format!(
            "runtime ownership file {} has an unsafe owner, type, or mode",
            path.display()
        )));
    }
    // SAFETY: `file` is a live descriptor and flock accepts the exclusive,
    // nonblocking flags on Unix. The descriptor remains owned by Runtime.
    let locked = unsafe {
        libc::flock(
            std::os::fd::AsRawFd::as_raw_fd(&file),
            libc::LOCK_EX | libc::LOCK_NB,
        )
    };
    if locked != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::EWOULDBLOCK) {
            return Err(RuntimeError::Conflict(format!(
                "another TasselBot runtime owns {}",
                directory.display()
            )));
        }
        return Err(error.into());
    }
    Ok(file)
}

#[cfg(unix)]
pub fn load_or_create_secret(path: &Path, bytes: usize) -> Result<Vec<u8>> {
    use std::io::Write;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    let parent = path
        .parent()
        .ok_or_else(|| RuntimeError::InvalidRequest("secret path has no parent".into()))?;
    ensure_private_dir(parent)?;

    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let mut existing_options = OpenOptions::new();
            existing_options
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
            let mut existing = existing_options.open(path)?;
            validate_secret_file(&existing, path, bytes)?;
            let mut encoded = String::new();
            existing.read_to_string(&mut encoded)?;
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
        Err(error) => return Err(error.into()),
    };
    let metadata = file.metadata()?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_file() || metadata.uid() != current_uid {
        return Err(RuntimeError::PermissionRequired(format!(
            "secret file {} has an unsafe owner or type",
            path.display()
        )));
    }

    let mut secret = vec![0; bytes];
    File::open("/dev/urandom")?.read_exact(&mut secret)?;
    file.write_all(hex::encode(&secret).as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(secret)
}

#[cfg(unix)]
fn validate_secret_file(file: &File, path: &Path, bytes: usize) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let metadata = file.metadata()?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_file()
        || metadata.uid() != current_uid
        || metadata.permissions().mode() & 0o077 != 0
        || metadata.len() > (bytes * 2 + 1) as u64
    {
        return Err(RuntimeError::PermissionRequired(format!(
            "secret file {} has an unsafe owner, type, mode, or size",
            path.display()
        )));
    }
    Ok(())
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
    let mut secret = vec![0; bytes];
    File::open("/dev/urandom")?.read_exact(&mut secret)?;
    fs::write(path, hex::encode(&secret))?;
    Ok(secret)
}

#[cfg(unix)]
fn socket_path_capacity() -> usize {
    std::mem::size_of::<libc::sockaddr_un>() - std::mem::offset_of!(libc::sockaddr_un, sun_path)
}

#[cfg(not(unix))]
fn socket_path_capacity() -> usize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_directory_permissions_are_not_changed() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let app_dir = directory.path().join("app");
        fs::create_dir(&app_dir).unwrap();
        fs::set_permissions(&app_dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(ensure_private_dir(&app_dir).is_err());
        assert_eq!(
            fs::metadata(app_dir).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlink_directories_and_secret_files() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("target");
        ensure_private_dir(&target).unwrap();
        let link = directory.path().join("link");
        symlink(&target, &link).unwrap();
        assert!(ensure_private_dir(&link).is_err());
        assert!(load_or_create_secret(&link.join("secret"), 32).is_err());

        let outside = directory.path().join("outside");
        fs::write(&outside, "external").unwrap();
        let secret_link = target.join("secret-link");
        symlink(&outside, &secret_link).unwrap();
        assert!(load_or_create_secret(&secret_link, 32).is_err());
        assert_eq!(fs::read_to_string(outside).unwrap(), "external");
    }

    #[cfg(unix)]
    #[test]
    fn exclusive_directory_locks_are_released_after_owner_drop() {
        let directory = tempfile::tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("runtime/runtime.sock")),
        )
        .unwrap();
        let owner = paths.acquire_ownership().unwrap();
        assert!(matches!(
            paths.acquire_ownership(),
            Err(RuntimeError::Conflict(_))
        ));
        drop(owner);
        assert!(paths.acquire_ownership().is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn runtime_directory_lock_is_independent_from_data_directory_lock() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("shared-runtime/runtime.sock");
        let first = RuntimePaths::resolve(
            Some(directory.path().join("data-one")),
            Some(socket.clone()),
        )
        .unwrap();
        let second =
            RuntimePaths::resolve(Some(directory.path().join("data-two")), Some(socket)).unwrap();
        let owner = first.acquire_ownership().unwrap();
        assert!(matches!(
            second.acquire_ownership(),
            Err(RuntimeError::Conflict(_))
        ));
        drop(owner);
        assert!(second.acquire_ownership().is_ok());
    }

    #[test]
    fn path_precedence_and_legacy_socket_alias_are_deterministic() {
        let directory = tempfile::tempdir().unwrap();
        let data = directory.path().join("explicit-data");
        let runtime = directory.path().join("explicit-runtime");
        let socket = directory.path().join("explicit-socket/custom.sock");
        let explicit = RuntimePaths::resolve_using(
            Some(data.clone()),
            Some(runtime),
            Some(socket.clone()),
            |_| Some(OsString::from("ignored")),
        )
        .unwrap();
        assert_eq!(explicit.data_dir, absolute_path(data).unwrap());
        assert_eq!(explicit.socket_path, absolute_path(socket.clone()).unwrap());
        assert_eq!(
            explicit.ipc_dir,
            absolute_path(socket.parent().unwrap().to_path_buf()).unwrap()
        );
        assert_eq!(
            explicit.auth_token_path,
            explicit.ipc_dir.join("auth.token")
        );

        let mut values = std::collections::HashMap::new();
        values.insert(
            "TASSELBOT_DATA_DIR",
            OsString::from(directory.path().join("env-data")),
        );
        values.insert(
            "TASSELBOT_RUNTIME_DIR",
            OsString::from(directory.path().join("env-runtime")),
        );
        values.insert(
            "TASSELBOT_RUNTIME_SOCKET",
            OsString::from(directory.path().join("legacy/old.sock")),
        );
        let legacy =
            RuntimePaths::resolve_using(None, None, None, |key| values.get(key).cloned()).unwrap();
        assert_eq!(legacy.data_dir, directory.path().join("env-data"));
        assert_eq!(legacy.socket_path, directory.path().join("legacy/old.sock"));
        assert_eq!(
            legacy.auth_token_path,
            directory.path().join("legacy/auth.token")
        );

        values.insert(
            "TASSELBOT_SOCKET_PATH",
            OsString::from(directory.path().join("canonical/new.sock")),
        );
        let canonical =
            RuntimePaths::resolve_using(None, None, None, |key| values.get(key).cloned()).unwrap();
        assert_eq!(
            canonical.socket_path,
            directory.path().join("canonical/new.sock")
        );
        assert_eq!(
            canonical.auth_token_path,
            directory.path().join("canonical/auth.token")
        );
    }

    #[cfg(unix)]
    #[test]
    fn socket_path_uses_platform_sockaddr_capacity() {
        let directory = tempfile::tempdir().unwrap();
        let capacity = socket_path_capacity();
        let within = PathBuf::from(format!("/{}", "s".repeat(capacity - 2)));
        assert_eq!(within.as_os_str().as_encoded_bytes().len() + 1, capacity);
        assert!(RuntimePaths::resolve(Some(directory.path().join("data")), Some(within)).is_ok());
        let too_long = PathBuf::from(format!("/{}", "s".repeat(capacity - 1)));
        assert!(
            RuntimePaths::resolve(Some(directory.path().join("data")), Some(too_long)).is_err()
        );
    }
}

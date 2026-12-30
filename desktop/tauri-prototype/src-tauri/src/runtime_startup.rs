use std::path::{Path, PathBuf};

pub(crate) fn resolve_runtime_executable(
    resource_dir: Option<&Path>,
    target_dir: Option<&Path>,
    profile: &str,
) -> Result<PathBuf, String> {
    if let Some(path) = resource_dir.map(|directory| directory.join("tasselbot-runtime")) {
        if path.is_file() {
            return Ok(path);
        }
    }

    if !matches!(profile, "debug" | "release") {
        return Err("The TasselBot runtime build profile is invalid.".into());
    }

    if let Some(path) =
        target_dir.map(|directory| directory.join(profile).join("tasselbot-runtime"))
    {
        if path.is_file() {
            return Ok(path);
        }
    }

    Err("The TasselBot runtime executable is missing from this application.".into())
}

#[cfg(test)]
mod tests {
    use super::resolve_runtime_executable;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_root() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is valid")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "tasselbot-runtime-path-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn packaged_runtime_resource_wins_over_build_tree_fallback() {
        let root = test_root();
        let resources = root.join("Resources");
        let target = root.join("target");
        fs::create_dir_all(&resources).expect("create resource directory");
        fs::create_dir_all(target.join("debug")).expect("create target directory");
        fs::write(resources.join("tasselbot-runtime"), b"packaged").expect("write resource");
        fs::write(target.join("debug/tasselbot-runtime"), b"development").expect("write fallback");

        let resolved = resolve_runtime_executable(Some(&resources), Some(&target), "debug")
            .expect("packaged executable resolves");

        assert_eq!(resolved, resources.join("tasselbot-runtime"));
        fs::remove_dir_all(root).expect("remove test tree");
    }

    #[test]
    fn development_runtime_uses_only_the_selected_build_profile() {
        let root = test_root();
        let target = root.join("target");
        fs::create_dir_all(target.join("debug")).expect("create target directory");
        fs::write(target.join("debug/tasselbot-runtime"), b"development").expect("write fallback");

        let resolved = resolve_runtime_executable(None, Some(&target), "debug")
            .expect("development executable resolves");

        assert_eq!(resolved, target.join("debug/tasselbot-runtime"));
        fs::remove_dir_all(root).expect("remove test tree");
    }

    #[test]
    fn missing_runtime_fails_with_an_actionable_error() {
        let root = test_root();

        let error = resolve_runtime_executable(None, Some(&root), "release")
            .expect_err("missing runtime must not silently pick another executable");

        assert!(error.contains("runtime"));
    }
}

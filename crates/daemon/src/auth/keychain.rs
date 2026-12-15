use anyhow::Result;
use std::path::PathBuf;

/// Returns the path to the auth token file: `~/.homerun/auth.json`
fn auth_file_path() -> PathBuf {
    dirs::home_dir()
        .expect("no home directory")
        .join(".homerun")
        .join("auth.json")
}

// Self-build tests run under the same Windows account as the live daemon.
fn isolated_test_auth() -> bool {
    cfg!(test) || std::env::var_os("HOMERUN_SKIP_KEYCHAIN").is_some()
}
pub fn store_token(_service: &str, _account: &str, token: &str) -> Result<()> {
    if isolated_test_auth() { return Ok(()); }
    store_token_at(&auth_file_path(), token)
}

pub fn get_token(_service: &str, _account: &str) -> Result<Option<String>> {
    if isolated_test_auth() { return Ok(None); }
    get_token_at(&auth_file_path())
}

pub fn delete_token(_service: &str, _account: &str) -> Result<()> {
    if isolated_test_auth() { return Ok(()); }
    delete_token_at(&auth_file_path())
}

fn store_token_at(path: &std::path::Path, token: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, token)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }

    Ok(())
}

fn get_token_at(path: &std::path::Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(token) if !token.is_empty() => Ok(Some(token)),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn delete_token_at(path: &std::path::Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_public_auth_wrappers_never_touch_live_credentials() {
        assert!(isolated_test_auth());
        store_token("test", "test", "test-token").unwrap();
        assert_eq!(get_token("test", "test").unwrap(), None);
        delete_token("test", "test").unwrap();
    }
    #[test]
    fn test_store_and_retrieve_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auth.json");
        let token = "ghp_test_token_12345";

        store_token_at(&path, token).unwrap();
        let retrieved = get_token_at(&path).unwrap();
        assert_eq!(retrieved, Some(token.to_string()));

        delete_token_at(&path).unwrap();
        let deleted = get_token_at(&path).unwrap();
        assert_eq!(deleted, None);
    }
}

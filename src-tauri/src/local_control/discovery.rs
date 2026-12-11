use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DISCOVERY_VERSION: u32 = 1;
const SERVICE_NAME: &str = "freecontrol-fuyu";
const DISCOVERY_FILE: &str = "fuyu-local.json";

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiscoveryRecord {
    pub version: u32,
    pub service: String,
    pub base_url: String,
    pub token: String,
    pub issued_at: u64,
}

pub fn path_in(root: &Path) -> PathBuf {
    root.join(DISCOVERY_FILE)
}

pub fn write(path: &Path, base_url: &str, token: &str) -> Result<(), String> {
    let record = DiscoveryRecord {
        version: DISCOVERY_VERSION,
        service: SERVICE_NAME.to_string(),
        base_url: base_url.to_string(),
        token: token.to_string(),
        issued_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_millis() as u64)
            .unwrap_or(0),
    };
    let bytes = serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?;
    crate::fs_atomic::write_atomic(path, &bytes, Some(0o600))
}

#[cfg(test)]
pub fn read(path: &Path) -> Result<Option<DiscoveryRecord>, String> {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let record = serde_json::from_str::<DiscoveryRecord>(&raw).map_err(|e| e.to_string())?;
    if record.version != DISCOVERY_VERSION
        || record.service != SERVICE_NAME
        || record.token.is_empty()
        || record.token.len() > 512
    {
        return Err("invalid discovery record".to_string());
    }
    Ok(Some(record))
}

pub fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn cleanup_stale(root: &Path) {
    crate::fs_atomic::cleanup_stale(root, DISCOVERY_FILE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fcn-discovery-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovery_round_trips_and_removes() {
        let dir = temp_dir("roundtrip");
        let path = path_in(&dir);
        write(&path, "http://127.0.0.1:1234", "secret-token").unwrap();
        let record = read(&path).unwrap().unwrap();
        assert_eq!(record.version, 1);
        assert_eq!(record.service, "freecontrol-fuyu");
        assert_eq!(record.base_url, "http://127.0.0.1:1234");
        assert_eq!(record.token, "secret-token");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        remove(&path).unwrap();
        remove(&path).unwrap();
        assert!(read(&path).unwrap().is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_discovery_is_rejected() {
        let dir = temp_dir("corrupt");
        let path = path_in(&dir);
        fs::write(&path, b"not json").unwrap();
        assert!(read(&path).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_write_cleans_temporary_file() {
        let dir = temp_dir("failed");
        let blocker = dir.join("blocker");
        fs::write(&blocker, b"x").unwrap();
        let path = blocker.join(DISCOVERY_FILE);
        assert!(write(&path, "http://127.0.0.1:1234", "token").is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}

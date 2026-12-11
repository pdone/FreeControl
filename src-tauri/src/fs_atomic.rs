//! 同目录原子写：唯一临时文件 → `sync_all` → rename 覆盖目标。
//!
//! Windows 上目标可能被短暂打开（杀软 / 索引服务 / 并发读取），rename 会瞬时失败，
//! 故重试几次而不是把一次保存直接判失败。临时文件与目标同目录，保证 rename 不跨卷。
//! 只服务小 JSON 文件（配置 / 外部控制凭据 / 发现记录）。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// rename 重试次数与间隔。
const RENAME_RETRIES: u32 = 3;
const RENAME_RETRY_DELAY: Duration = Duration::from_millis(20);

/// 原子写入：临时名唯一、写后 `sync_all`、rename 覆盖目标；失败路径删掉临时文件。
///
/// `unix_mode` 只在 unix 上生效（凭据 / 发现记录要求 `0o600`）；Windows 上忽略。
pub fn write_atomic(path: &Path, bytes: &[u8], unix_mode: Option<u32>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = temp_path(path);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(mode) = unix_mode {
            options.mode(mode);
        }
    }
    #[cfg(not(unix))]
    let _ = unix_mode;
    let mut file = options.open(&tmp).map_err(|e| e.to_string())?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    drop(file);
    if let Err(e) = replace_file(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    #[cfg(unix)]
    if let Some(mode) = unix_mode {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 启动时清理上次运行残留的临时文件：只删 `<file_name>.*.tmp`，目标文件与其它文件不受影响。
pub fn cleanup_stale(dir: &Path, file_name: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let prefix = format!("{file_name}.");
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&prefix) && name.ends_with(".tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// 与目标同目录的唯一临时路径：`<file>.<pid>-<nanos>-<seq>.tmp`。
fn temp_path(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    path.with_file_name(format!(
        "{}.{}-{}-{}.tmp",
        name,
        std::process::id(),
        nanos,
        seq
    ))
}

fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    replace_with_retry(
        || fs::rename(from, to),
        RENAME_RETRIES,
        RENAME_RETRY_DELAY,
    )
}

/// 可测试的重试内核：失败按 `delay` 重试，耗尽后返回最后一次错误。
fn replace_with_retry<F>(
    mut rename: F,
    retries: u32,
    delay: Duration,
) -> Result<(), String>
where
    F: FnMut() -> std::io::Result<()>,
{
    let attempts = retries.max(1);
    let mut last = String::new();
    for attempt in 0..attempts {
        match rename() {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = e.to_string();
                if attempt + 1 < attempts {
                    std::thread::sleep(delay);
                }
            }
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "fc-fs-atomic-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn write_atomic_replaces_target_and_leaves_no_tmp() {
        let dir = unique_temp_dir("write");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        write_atomic(&path, b"{\"v\":1}", None).unwrap();
        write_atomic(&path, b"{\"v\":2}", None).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"v\":2}");
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "不应残留临时文件：{leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_stale_only_removes_matching_tmp_files() {
        let dir = unique_temp_dir("cleanup");
        fs::create_dir_all(&dir).unwrap();
        let stale = dir.join("config.json.1-2-3.tmp");
        let other = dir.join("other.json.1-2-3.tmp");
        let target = dir.join("config.json");
        fs::write(&stale, b"half").unwrap();
        fs::write(&other, b"keep").unwrap();
        fs::write(&target, b"keep").unwrap();
        cleanup_stale(&dir, "config.json");
        assert!(!stale.exists());
        assert!(other.exists());
        assert!(target.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_retries_until_success() {
        let calls = AtomicUsize::new(0);
        let result = replace_with_retry(
            || {
                let n = calls.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    Err(std::io::Error::new(std::io::ErrorKind::Other, "busy"))
                } else {
                    Ok(())
                }
            },
            3,
            Duration::ZERO,
        );
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn replace_reports_last_error_after_retries() {
        let calls = AtomicUsize::new(0);
        let result = replace_with_retry(
            || {
                calls.fetch_add(1, Ordering::SeqCst);
                Err(std::io::Error::new(std::io::ErrorKind::Other, "busy"))
            },
            3,
            Duration::ZERO,
        );
        assert!(result.unwrap_err().contains("busy"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }
}

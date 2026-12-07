use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::time::{timeout, Instant};

const LOG_LIMIT: usize = 32 * 1024;

async fn drain(mut pipe: impl AsyncRead + Unpin) -> io::Result<String> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    loop {
        let n = pipe.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let take = n.min(LOG_LIMIT - kept.len());
        kept.extend_from_slice(&buf[..take]);
        truncated |= take < n;
    }
    let mut log = String::from_utf8_lossy(&kept).into_owned();
    if truncated {
        log.push_str("\n[日志已截断]");
    }
    Ok(log)
}

pub(crate) async fn capture(
    binary: &Path,
    args: &[String],
    limit: Duration,
    cancelled: &AtomicBool,
) -> io::Result<(ExitStatus, String, String)> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "任务已取消"));
    }
    let mut cmd = Command::new(binary);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let deadline = Instant::now() + limit;
    let result = {
        let mut wait = Box::pin(futures_util::future::try_join3(
            child.wait(),
            drain(stdout),
            drain(stderr),
        ));
        loop {
            if cancelled.load(Ordering::Relaxed) {
                break Err(io::Error::new(io::ErrorKind::Interrupted, "任务已取消"));
            }
            let now = Instant::now();
            if now >= deadline {
                break Err(io::Error::new(io::ErrorKind::TimedOut, "外部引擎执行超时"));
            }
            if let Ok(done) =
                timeout((deadline - now).min(Duration::from_millis(50)), &mut wait).await
            {
                break done;
            }
        }
    };
    if result.is_err() {
        // The wait future and pipes are dropped first, even if a descendant inherited a pipe.
        let _ = child.start_kill();
        child.wait().await?;
    }
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn captures_bounded_log_and_continues_draining_until_exit() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("log.txt");
        std::fs::write(&file, vec![b'x'; 1024 * 1024]).unwrap();
        let (status, stdout, stderr) = runtime
            .block_on(capture(
                Path::new("/bin/cat"),
                &[file.display().to_string()],
                Duration::from_secs(5),
                &AtomicBool::new(false),
            ))
            .unwrap();
        assert!(status.success());
        assert_eq!(stdout.len(), LOG_LIMIT + "\n[日志已截断]".len());
        assert!(stderr.is_empty());
    }

    #[test]
    fn cancels_child_before_its_deadline() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let cancelled = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                cancelled.store(true, Ordering::Relaxed);
            });
            let err = runtime
                .block_on(capture(
                    Path::new("/bin/sleep"),
                    &["10".into()],
                    Duration::from_secs(5),
                    &cancelled,
                ))
                .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        });
    }
}

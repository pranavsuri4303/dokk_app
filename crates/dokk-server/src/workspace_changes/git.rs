//! Read-only git subprocess runner for the workspace-changes surface.
//!
//! Runs `git -C <root> <args...>` with explicit arguments (never a shell), a
//! bounded stdout/stderr read, and a wall-clock timeout. Stdout is drained
//! past the cap (discarded) so a large diff cannot block the child on a full
//! pipe; `truncated` marks that the returned bytes were cut.
#![allow(missing_docs)]

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Wall-clock budget for one git invocation.
pub(crate) const GIT_TIMEOUT: Duration = Duration::from_secs(10);
/// Maximum stdout bytes retained for one command (2 MiB).
pub(crate) const STDOUT_CAP: usize = 2 * 1024 * 1024;
const STDERR_CAP: usize = 8 * 1024;

/// A completed git invocation.
#[derive(Debug)]
pub(crate) struct RunResult {
    pub stdout: Vec<u8>,
    pub truncated: bool,
    pub code: Option<i32>,
}

/// Why a git invocation could not run to completion.
#[derive(Debug)]
pub(crate) enum GitError {
    /// The root is not inside a git repository (exit 128 + stderr marker).
    NotARepo,
    /// The git binary could not be spawned or a pipe failed.
    Spawn,
    /// The command exceeded [`GIT_TIMEOUT`].
    Timeout,
}

/// Run `git -C <root> <args...>`; stdout is retained up to [`STDOUT_CAP`].
pub(crate) async fn run(root: &Path, args: &[&str]) -> Result<RunResult, GitError> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| GitError::Spawn)?;

    let stdout = child.stdout.take().ok_or(GitError::Spawn)?;
    let stderr = child.stderr.take().ok_or(GitError::Spawn)?;

    let work = async {
        let (out, out_trunc) = read_capped(stdout, STDOUT_CAP).await?;
        let (err, _) = read_capped(stderr, STDERR_CAP).await?;
        let status = child.wait().await?;
        Ok::<_, std::io::Error>((out, out_trunc, err, status.code()))
    };

    match tokio::time::timeout(GIT_TIMEOUT, work).await {
        Ok(Ok((stdout, truncated, stderr, code))) => {
            if code != Some(0) && is_not_a_repo(&stderr) {
                return Err(GitError::NotARepo);
            }
            Ok(RunResult {
                stdout,
                truncated,
                code,
            })
        }
        Ok(Err(_)) => Err(GitError::Spawn),
        Err(_) => Err(GitError::Timeout),
    }
}

fn is_not_a_repo(stderr: &[u8]) -> bool {
    String::from_utf8_lossy(stderr).contains("not a git repository")
}

/// Drain `reader` to EOF, retaining at most `cap` bytes; report truncation.
async fn read_capped<R: AsyncRead + Unpin>(
    mut reader: R,
    cap: usize,
) -> std::io::Result<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut truncated = false;
    let mut buf = [0_u8; 8192];
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        if !truncated {
            let remaining = cap.saturating_sub(out.len());
            let take = n.min(remaining);
            out.extend_from_slice(&buf[..take]);
            if n > remaining {
                truncated = true;
            }
        }
    }
    Ok((out, truncated))
}

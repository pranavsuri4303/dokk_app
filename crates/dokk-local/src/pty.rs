//! Native sandboxed PTY terminal via `portable-pty` 0.9.
//!
//! Sandboxing intent: every child process starts from an *explicit env
//! allowlist* (see [`sanitized_env`]) — the parent's environment is cleared
//! first (`env_clear`), so shell state, API tokens, proxy settings, and
//! `DYLD_*`/`LD_*` injection vectors never reach the child. This is a
//! best-effort user-space sandbox for Dokk's in-app terminal, not a security
//! boundary against a malicious child (no `chroot`/seatbelt is applied here).
//!
//! API notes for `portable-pty` 0.9: spawning lives on the *slave*
//! (`SlavePty::spawn_command(CommandBuilder)` by value); the master offers
//! `try_clone_reader` (cloneable, so readers are handed out on demand) and
//! `take_writer` (one-shot, hence the internal `Mutex`-guarded writer);
//! `Child::try_wait`/`kill` need `&mut self`, guarded by another `Mutex`; and
//! [`portable_pty::ExitStatus`] is the crate's own type (not
//! `std::process::ExitStatus`).

use std::io::Read;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use portable_pty::{CommandBuilder, ExitStatus, MasterPty, PtySize};

use crate::error::LocalError;

/// Fixed `PATH` for sandboxed children: system binaries only, no user paths.
pub const SANDBOX_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// `TERM` advertised to sandboxed children (256-color, no truecolor claims).
pub const SANDBOX_TERM: &str = "xterm-256color";

/// Fallback locale when the parent has no usable `LANG`.
pub const SANDBOX_LANG_FALLBACK: &str = "en_US.UTF-8";

/// Build the *complete* environment for a sandboxed child: an explicit
/// allowlist of `PATH`, `HOME`, `TERM`, `LANG` only.
///
/// Pure and deterministic (except `LANG`, copied from the parent when it is
/// valid UTF-8) so it is directly unit-testable.
#[must_use]
pub fn sanitized_env(home: &Path) -> Vec<(String, String)> {
    let lang = std::env::var("LANG")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| SANDBOX_LANG_FALLBACK.to_owned());
    vec![
        ("PATH".to_owned(), SANDBOX_PATH.to_owned()),
        ("HOME".to_owned(), home.to_string_lossy().into_owned()),
        ("TERM".to_owned(), SANDBOX_TERM.to_owned()),
        ("LANG".to_owned(), lang),
    ]
}

/// A running (or exited) child process attached to a pseudo-terminal.
///
/// `PtySession` owns the PTY master, one inherited writer, a cloned reader,
/// and the child handle. Dropping the session closes the master; the child is
/// *not* killed automatically — call [`PtySession::kill`] first if you want
/// deterministic teardown.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    /// Cloned at spawn time so `read` is cheap; `reader()` hands out further
    /// independent readers via `try_clone_reader`.
    reader: Box<dyn Read + Send>,
    /// `take_writer` is one-shot in portable-pty, so it is taken once here and
    /// shared behind a mutex (`write` takes `&self`).
    writer: Mutex<Box<dyn std::io::Write + Send>>,
    child: Mutex<Box<dyn portable_pty::Child + Send + Sync>>,
}

impl PtySession {
    /// Spawn `cmd args…` in a fresh PTY with the sandboxed environment.
    ///
    /// * `cwd` becomes the child's working directory (and `HOME` for the
    ///   allowlisted env, keeping tools that read `~` scoped to the project).
    /// * `cols`/`rows` set the initial PTY window size.
    ///
    /// # Errors
    ///
    /// [`LocalError::Pty`] when the PTY cannot be allocated or the child
    /// cannot be spawned (missing binary, fork failure).
    pub fn spawn(
        cmd: &str,
        args: &[&str],
        cwd: &Path,
        cols: u16,
        rows: u16,
    ) -> Result<Self, LocalError> {
        let system = portable_pty::native_pty_system();
        let pair = system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(LocalError::pty)?;

        let mut builder = CommandBuilder::new(cmd);
        builder.args(args);
        builder.cwd(cwd);
        // Hard sandbox of the environment: drop everything inherited from the
        // app process, then install only the allowlist.
        builder.env_clear();
        for (key, value) in sanitized_env(cwd) {
            builder.env(key, value);
        }

        let child = pair.slave.spawn_command(builder).map_err(LocalError::pty)?;
        // Drop the slave so master reads hit EOF once the child exits.
        drop(pair.slave);

        let reader = pair.master.try_clone_reader().map_err(LocalError::pty)?;
        // The writer must be taken even if callers never type; portable-pty
        // relies on this to signal EOF/teardown.
        let writer = pair.master.take_writer().map_err(LocalError::pty)?;

        Ok(Self {
            master: pair.master,
            reader,
            writer: Mutex::new(writer),
            child: Mutex::new(child),
        })
    }

    /// Read up to `buf.len()` bytes of PTY output. `Ok(0)` means EOF (the
    /// child exited and the session drained).
    ///
    /// # Errors
    ///
    /// [`LocalError::Io`] on read failure (e.g. the master fd went away).
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, LocalError> {
        self.reader.read(buf).map_err(LocalError::Io)
    }

    /// A fresh, independent reader of the PTY output stream. Output is shared
    /// process-wide: bytes consumed by one reader are not seen by other
    /// readers, so use either `read` or a `reader()` clone — not both on the
    /// same stream concurrently.
    ///
    /// # Errors
    ///
    /// [`LocalError::Pty`] when the reader fd cannot be cloned.
    pub fn reader(&self) -> Result<Box<dyn Read + Send>, LocalError> {
        self.master.try_clone_reader().map_err(LocalError::pty)
    }

    /// Feed keystrokes/input bytes to the child.
    ///
    /// # Errors
    ///
    /// [`LocalError::Io`] when the write/flush to the PTY master fails (child
    /// already gone).
    pub fn write(&self, bytes: &[u8]) -> Result<(), LocalError> {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer.write_all(bytes).map_err(LocalError::Io)?;
        writer.flush().map_err(LocalError::Io)
    }

    /// Resize the PTY window (e.g. when the app's terminal view changes size).
    ///
    /// # Errors
    ///
    /// [`LocalError::Pty`] when the `TIOCSWINSZ` ioctl fails.
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), LocalError> {
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(LocalError::pty)
    }

    /// Non-blocking exit check: `Some(status)` once the child has exited.
    ///
    /// # Errors
    ///
    /// [`LocalError::Io`] when the non-blocking `waitpid` fails.
    pub fn try_wait(&self) -> Result<Option<ExitStatus>, LocalError> {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        child.try_wait().map_err(LocalError::Io)
    }

    /// Forcefully terminate the child (portable-pty sends SIGHUP with a grace
    /// period, then `SIGKILL`).
    ///
    /// # Errors
    ///
    /// [`LocalError::Io`] when signalling the child fails (already reaped).
    pub fn kill(&self) -> Result<(), LocalError> {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        child.kill().map_err(LocalError::Io)
    }

    /// The child's process id, while it is running.
    #[must_use]
    pub fn process_id(&self) -> Option<u32> {
        self.child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .process_id()
    }
}

impl std::fmt::Debug for PtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtySession")
            .field("pid", &self.process_id())
            .finish_non_exhaustive()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn sanitized_env_is_exact_allowlist() {
        let env = sanitized_env(Path::new("/tmp/dokk-sandbox-home"));
        let keys: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["PATH", "HOME", "TERM", "LANG"]);
        assert_eq!(env[0].1, SANDBOX_PATH);
        assert_eq!(env[1].1, "/tmp/dokk-sandbox-home");
        assert_eq!(env[2].1, SANDBOX_TERM);
        assert!(!env[3].1.is_empty(), "LANG must never be empty");
        // The allowlist must not smuggle in common inheritance vectors.
        for (k, _) in &env {
            assert!(
                !k.starts_with("DYLD_") && !k.starts_with("LD_") && k != "SSH_AUTH_SOCK",
                "unexpected env key leaked: {k}"
            );
        }
    }
}

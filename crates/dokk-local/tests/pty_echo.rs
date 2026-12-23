#![cfg(target_os = "macos")]
//! Integration smoke test for the sandboxed PTY: spawns `/bin/echo` and reads
//! its output back through the master. `#[ignore]`d by default because CI
//! runners may lack a TTY; run with `cargo test -p dokk-local -- --ignored`.

use std::path::Path;
use std::time::{Duration, Instant};

use dokk_local::pty::PtySession;

#[test]
#[ignore = "spawns a real PTY child; run explicitly with --ignored"]
fn pty_echo_roundtrip() {
    let mut session = PtySession::spawn("/bin/echo", &["hello dokk"], Path::new("/tmp"), 80, 24)
        .expect("spawn /bin/echo in sandboxed PTY");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut acc = String::new();
    let mut buf = [0u8; 1024];
    while Instant::now() < deadline {
        match session.read(&mut buf) {
            Ok(0) => break, // EOF after child exit
            Ok(n) => acc.push_str(&String::from_utf8_lossy(&buf[..n])),
            Err(e) => panic!("PTY read failed: {e}"),
        }
    }
    assert!(acc.contains("hello dokk"), "PTY output was {acc:?}");

    // `try_wait` is a non-blocking `waitpid(WNOHANG)`; the child may have
    // closed the slave (EOF above) a hair before it is reapable, so poll.
    let mut status = None;
    let reap_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < reap_deadline {
        if let Some(s) = session.try_wait().expect("try_wait") {
            status = Some(s);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let status = status.expect("echo must have exited");
    assert!(status.success(), "echo exit status: {status:?}");
}

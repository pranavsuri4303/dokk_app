use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::error::DokkClientError;
use crate::transport::Transport;

use super::endpoints::{create_session_request, exchange_session_code};
use super::pkce::{
    generate_code_verifier, parse_query_pairs, random_state, s256_challenge, session_approve_url,
};
use super::types::SessionTokens;
use super::types::SESSION_REQUEST_NAME;

/// Outcome of a completed [`PkceFlow::start`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub struct PendingLogin {
    /// URL the user must open and approve in their browser.
    pub authorize_url: String,
    /// Issued session tokens.
    pub tokens: SessionTokens,
}

/// Manual redacted `Debug`: `authorize_url` embeds the session id.
#[cfg(not(target_arch = "wasm32"))]
impl std::fmt::Debug for PendingLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingLogin")
            .field("authorize_url", &"<redacted>")
            .field("tokens", &self.tokens)
            .finish()
    }
}

/// End-to-end native-client PKCE login against an `Open WebUI` server.
#[cfg(not(target_arch = "wasm32"))]
pub struct PkceFlow {
    server_base: String,
    transport: Arc<dyn Transport>,
    callback_timeout: Duration,
}

#[cfg(not(target_arch = "wasm32"))]
impl PkceFlow {
    /// New flow targeting `server_base`, using `transport` for REST calls.
    #[must_use]
    pub fn new(
        server_base: impl Into<String>,
        transport: Arc<dyn Transport>,
        callback_timeout: Duration,
    ) -> Self {
        Self {
            server_base: server_base.into(),
            transport,
            callback_timeout,
        }
    }

    /// Run the full flow with no URL notification.
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError`] on auth failure, callback timeout, or transport error.
    pub async fn start(&self) -> Result<PendingLogin, DokkClientError> {
        self.start_with(|_| {}).await
    }

    /// Run the full flow: verifier → session request → loopback listener →
    /// user approval → code exchange. `show_url` fires before the blocking wait.
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError`] on auth failure, callback timeout, or transport error.
    pub async fn start_with(
        &self,
        show_url: impl FnOnce(&str),
    ) -> Result<PendingLogin, DokkClientError> {
        use tokio::net::TcpListener;

        let verifier = generate_code_verifier();
        let challenge = s256_challenge(&verifier);
        let state = random_state(32);

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| DokkClientError::Network(format!("loopback bind failed: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| DokkClientError::Network(format!("loopback addr failed: {e}")))?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let session = create_session_request(
            self.transport.as_ref(),
            SESSION_REQUEST_NAME,
            &redirect_uri,
            &state,
            &challenge,
        )
        .await?;
        let authorize_url = session_approve_url(&self.server_base, &session.session_id);
        show_url(&authorize_url);

        let code = tokio::time::timeout(self.callback_timeout, await_callback(&listener, &state))
            .await
            .map_err(|_| {
                DokkClientError::Auth("timed out waiting for browser callback".into())
            })??;

        let tokens = exchange_session_code(
            self.transport.as_ref(),
            &session.session_id,
            &code,
            &verifier,
            &redirect_uri,
        )
        .await?;
        Ok(PendingLogin {
            authorize_url,
            tokens,
        })
    }
}

const MAX_CALLBACK_HEAD_BYTES: usize = 16 * 1024;

#[cfg(not(target_arch = "wasm32"))]
fn find_head_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .or_else(|| buf.windows(2).position(|w| w == b"\n\n").map(|i| i + 2))
}

#[cfg(not(target_arch = "wasm32"))]
async fn read_http_head(socket: &mut tokio::net::TcpStream) -> Result<String, DokkClientError> {
    let mut buf = Vec::new();
    loop {
        if let Some(end) = find_head_end(&buf) {
            if end > MAX_CALLBACK_HEAD_BYTES {
                return Err(DokkClientError::Auth(
                    "callback request headers too large".into(),
                ));
            }
            return Ok(String::from_utf8_lossy(&buf[..end]).into_owned());
        }
        if buf.len() >= MAX_CALLBACK_HEAD_BYTES {
            return Err(DokkClientError::Auth(
                "callback request headers too large".into(),
            ));
        }
        let mut chunk = [0_u8; 1024];
        let n = socket
            .read(&mut chunk)
            .await
            .map_err(|e| DokkClientError::Network(format!("callback read failed: {e}")))?;
        if n == 0 {
            return Err(DokkClientError::Auth(
                "callback request ended before headers completed".into(),
            ));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn write_http_response(socket: &mut tokio::net::TcpStream, status_line: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.shutdown().await;
}

const CALLBACK_CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg(not(target_arch = "wasm32"))]
async fn await_callback(
    listener: &tokio::net::TcpListener,
    expected_state: &str,
) -> Result<String, DokkClientError> {
    loop {
        let (mut socket, _) = listener
            .accept()
            .await
            .map_err(|e| DokkClientError::Network(format!("callback accept failed: {e}")))?;
        let Ok(Ok(head)) =
            tokio::time::timeout(CALLBACK_CONNECTION_TIMEOUT, read_http_head(&mut socket)).await
        else {
            write_http_response(&mut socket, "400 Bad Request", "Bad request.").await;
            continue;
        };
        let request_line = head.lines().next().unwrap_or("");
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        let path = target.split_once('?').map_or(target, |(path, _)| path);
        if method != "GET" || path != "/callback" {
            write_http_response(&mut socket, "404 Not Found", "Not found.").await;
            continue;
        }
        let pairs = parse_query_pairs(target);
        let state = pairs
            .iter()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.as_str());
        if state != Some(expected_state) {
            write_http_response(&mut socket, "400 Bad Request", "Invalid state.").await;
            return Err(DokkClientError::Auth(
                "callback state mismatch or missing (possible CSRF)".into(),
            ));
        }
        if let Some((_, err)) = pairs.iter().find(|(k, _)| k == "error") {
            write_http_response(&mut socket, "400 Bad Request", "Login denied.").await;
            return Err(DokkClientError::Auth(format!(
                "server denied session: {err}"
            )));
        }
        let Some(code) = pairs
            .iter()
            .find(|(k, _)| k == "code")
            .map(|(_, v)| v.clone())
        else {
            write_http_response(&mut socket, "400 Bad Request", "Missing code.").await;
            return Err(DokkClientError::Auth("callback carried no `code`".into()));
        };
        write_http_response(
            &mut socket,
            "200 OK",
            "<html><body>You may close this tab and return to dokk.</body></html>",
        )
        .await;
        return Ok(code);
    }
}

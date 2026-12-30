use super::*;
use crate::error::DokkClientError;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

fn flow_mock() -> Arc<MockTransport> {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        SESSION_REQUESTS_PATH,
        200,
        json!({ "session_id": SESSION_UUID }),
    );
    mock.canned(
        HttpMethod::Post,
        SESSION_EXCHANGE_PATH,
        200,
        json!({
            "session_id": SESSION_UUID,
            "token": "access-jwt",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "refresh_token": "refresh-jwt",
            "refresh_expires_at": 1_900_000_000_i64
        }),
    );
    mock
}

fn redirect_uri_from_mock(mock: &MockTransport) -> (String, String) {
    let (_, body) = mock.last_body().unwrap();
    let body = body.unwrap();
    (
        body["redirect_uri"].as_str().unwrap().to_string(),
        body["state"].as_str().unwrap().to_string(),
    )
}

async fn send_raw(addr: &str, request: &str) -> String {
    let mut socket = TcpStream::connect(addr).await.unwrap();
    socket.write_all(request.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).await.unwrap();
    String::from_utf8_lossy(&response).into_owned()
}

fn addr_from_redirect(uri: &str) -> String {
    uri.trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn pkce_flow_loops_past_non_callback_and_exchanges() {
    let mock = flow_mock();
    let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = tokio::spawn(async move {
        flow.start_with(|url| {
            let _ = tx.send(url.to_string());
        })
        .await
    });
    let authorize_url = rx.await.unwrap();
    assert_eq!(
        authorize_url,
        format!("https://srv.example/auth/sessions/{SESSION_UUID}")
    );
    let (redirect_uri, state) = redirect_uri_from_mock(&mock);
    let addr = addr_from_redirect(&redirect_uri);

    // Noise request must not end the flow.
    let noise = send_raw(
        &addr,
        "GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    )
    .await;
    assert!(noise.starts_with("HTTP/1.1 404"), "{noise}");

    // Split the valid callback headers across two writes.
    let mut socket = TcpStream::connect(&addr).await.unwrap();
    socket
        .write_all(b"GET /callback?code=abc&state=")
        .await
        .unwrap();
    socket.write_all(state.as_bytes()).await.unwrap();
    socket
        .write_all(b" HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
        .await
        .unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).await.unwrap();
    let response = String::from_utf8_lossy(&response);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");

    let pending = handle.await.unwrap().unwrap();
    assert_eq!(pending.tokens.session_id, SESSION_UUID);
    assert_eq!(pending.tokens.access_token, "access-jwt");
    assert_eq!(pending.tokens.refresh_token.as_deref(), Some("refresh-jwt"));
}

#[tokio::test]
async fn pkce_flow_rejects_state_mismatch_before_success() {
    let mock = flow_mock();
    let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = tokio::spawn(async move {
        flow.start_with(|url| {
            let _ = tx.send(url.to_string());
        })
        .await
    });
    let _ = rx.await.unwrap();
    let (redirect_uri, _state) = redirect_uri_from_mock(&mock);
    let addr = addr_from_redirect(&redirect_uri);
    let response = send_raw(
        &addr,
        "GET /callback?code=abc&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    assert!(!response.starts_with("HTTP/1.1 200"));
    let err = handle.await.unwrap().unwrap_err();
    assert!(matches!(err, DokkClientError::Auth(_)), "{err:?}");
    // Exchange was never called.
    assert_eq!(mock.call_count(), 1);
}

#[tokio::test]
async fn pkce_flow_rejects_missing_state() {
    let mock = flow_mock();
    let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = tokio::spawn(async move {
        flow.start_with(|url| {
            let _ = tx.send(url.to_string());
        })
        .await
    });
    let _ = rx.await.unwrap();
    let (redirect_uri, _state) = redirect_uri_from_mock(&mock);
    let addr = addr_from_redirect(&redirect_uri);
    let response = send_raw(
        &addr,
        "GET /callback?code=abc HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    )
    .await;
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    let err = handle.await.unwrap().unwrap_err();
    assert!(matches!(err, DokkClientError::Auth(_)), "{err:?}");
}

#[tokio::test]
async fn native_session_endpoints_send_no_browser_markers() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let recorded = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorded_server = Arc::clone(&recorded);
    let server = tokio::spawn(async move {
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let n = socket.read(&mut chunk).await.unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4) {
                    let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                    let lower = head.to_ascii_lowercase();
                    let content_length = lower
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    let mut have_body = buf.len().saturating_sub(pos);
                    while have_body < content_length {
                        let n = socket.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        have_body = buf.len().saturating_sub(pos);
                    }
                    recorded_server.lock().unwrap().push(lower);
                    break;
                }
            }
            let body = json!({
                "session_id": SESSION_UUID,
                "token": "access-jwt",
                "token_type": "Bearer",
                "expires_at": 1_800_000_000_i64,
                "refresh_token": "refresh-jwt",
                "refresh_expires_at": 1_900_000_000_i64
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });

    let transport =
        crate::transport::HttpTransport::new(&format!("http://127.0.0.1:{port}")).unwrap();
    let state = valid_state();
    let challenge = s256_challenge(KAT_VERIFIER);
    create_session_request(
        &transport,
        SESSION_REQUEST_NAME,
        "http://127.0.0.1:9/callback",
        &state,
        &challenge,
    )
    .await
    .unwrap();
    exchange_session_code(
        &transport,
        SESSION_UUID,
        "code",
        &generate_code_verifier(),
        "http://127.0.0.1:9/callback",
    )
    .await
    .unwrap();
    refresh_session(&transport, "refresh-jwt").await.unwrap();
    server.await.unwrap();

    let heads = recorded.lock().unwrap();
    assert_eq!(heads.len(), 3);
    for head in heads.iter() {
        for banned in [
            "\r\norigin:",
            "\r\nreferer:",
            "\r\nsec-fetch-",
            "\r\nx-webui-client:",
            "\r\ncookie:",
        ] {
            assert!(!head.contains(banned), "browser marker {banned} in {head}");
        }
        assert!(!head.starts_with("origin:"));
    }
}

//! Tests for the transport layer — types, encoding, path utilities, and
//! (on native) the reqwest-backed HTTP transport.
//!
//! Every test name and assertion is preserved from the original single-file
//! transport module; this file only reorganises them.

use std::time::Duration;

use super::*;
use crate::auth::{AuthSource, SessionTokens};
use crate::error::DokkClientError;

#[test]
fn http_method_display() {
    assert_eq!(HttpMethod::Get.to_string(), "GET");
    assert_eq!(HttpMethod::Delete.to_string(), "DELETE");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn base_url_normalization_strips_trailing_slash() {
    let t = HttpTransport::new("https://example.test:8443/").unwrap();
    assert_eq!(t.base_url(), "https://example.test:8443");
    let t = HttpTransport::new("https://example.test/api/").unwrap();
    assert_eq!(t.base_url(), "https://example.test/api");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn full_url_concatenation_preserves_base_path_prefix() {
    let t = HttpTransport::new("https://example.test/owui/").unwrap();
    let u = t.full_url("/api/v1/models").unwrap();
    assert_eq!(u.as_str(), "https://example.test/owui/api/v1/models");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rejects_bad_schemes() {
    assert!(HttpTransport::new("ftp://example.test").is_err());
    assert!(HttpTransport::new("not a url").is_err());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn default_timeouts_match_contract() {
    let t = HttpTimeouts::default();
    assert_eq!(t.connect, Duration::from_secs(10));
    assert_eq!(t.request, Duration::from_secs(30));
    assert_eq!(t.stream_idle, Duration::from_secs(120));
    let transport = HttpTransport::new("https://example.test").unwrap();
    assert_eq!(transport.timeouts(), t);
}

#[test]
fn ensure_success_maps_http_error() {
    let resp = TransportResponse {
        status: 404,
        body: b"nope".to_vec(),
    };
    let err = ensure_success(resp).unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 404, .. }));
}

#[test]
fn auth_source_variants_cover_rule_2_split() {
    // Compile-time witness: an API key and a session are distinct types of
    // credential; the realtime layer only accepts `SessionTokens`.
    let api = AuthSource::ApiKey("sk-secret".into());
    let session = AuthSource::Session(SessionTokens {
        session_id: "sess-1".into(),
        access_token: "at".into(),
        refresh_token: Some("rt".into()),
        expires_at_unix_ms: 1,
        refresh_expires_at_unix_ms: 2,
    });
    assert_ne!(api, session);
}

#[test]
fn path_segment_encoding_uses_percent_20_not_plus() {
    assert_eq!(encode_path_segment("a b"), "a%20b");
    assert_eq!(encode_path_segment("a/b"), "a%2Fb");
    assert_eq!(encode_path_segment("a+b"), "a%2Bb");
    assert_eq!(encode_path_segment("abc-._~"), "abc-._~");
    assert_eq!(encode_path_segment("ü"), "%C3%BC");
}

#[test]
fn uuid_validation_accepts_canonical_and_rejects_others() {
    assert!(validate_uuid("11111111-2222-4333-8444-555555555555").is_ok());
    assert!(validate_uuid("AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE").is_ok());
    for bad in [
        "",
        "c1",
        "11111111-2222-4333-8444-55555555555",
        "11111111-2222-4333-8444-5555555555555",
        "11111111x2222-4333-8444-555555555555",
        "zzzzzzzz-2222-4333-8444-555555555555",
    ] {
        assert!(
            matches!(validate_uuid(bad), Err(DokkClientError::InvalidInput(_))),
            "expected rejection for {bad:?}"
        );
    }
}

#[test]
fn body_empty_encodes_to_none_and_json_sets_content_type() {
    assert!(TransportBody::Empty.is_empty());
    assert_eq!(TransportBody::Empty.encode().unwrap(), None);
    let body = TransportBody::json(serde_json::json!({ "a": 1 }));
    assert!(!body.is_empty());
    assert_eq!(body.json_value().unwrap()["a"], 1);
    let encoded = body.encode().unwrap().unwrap();
    assert_eq!(encoded.content_type, "application/json");
    assert_eq!(encoded.bytes, br#"{"a":1}"#);
    assert!(TransportBody::Empty.json_value().is_none());
}

#[test]
fn body_bytes_passes_through_and_rejects_crlf_content_type() {
    let body = TransportBody::Bytes {
        content_type: "application/octet-stream".into(),
        bytes: vec![0, 1, 2, 255],
    };
    let encoded = body.encode().unwrap().unwrap();
    assert_eq!(encoded.content_type, "application/octet-stream");
    assert_eq!(encoded.bytes, vec![0, 1, 2, 255]);
    let bad = TransportBody::Bytes {
        content_type: "text/plain\r\nX-Evil: 1".into(),
        bytes: vec![],
    };
    assert!(matches!(
        bad.encode(),
        Err(DokkClientError::InvalidInput(_))
    ));
}

#[test]
fn multipart_encoding_is_deterministic_and_rfc7578_shaped() {
    let parts = vec![
        MultipartPart {
            name: "file".into(),
            filename: Some("doc \"v1\".txt".into()),
            content_type: Some("text/plain".into()),
            bytes: b"hello".to_vec(),
        },
        MultipartPart {
            name: "metadata".into(),
            filename: None,
            content_type: None,
            bytes: br#"{"k":1}"#.to_vec(),
        },
    ];
    let body = TransportBody::Multipart { parts };
    let encoded = body.encode().unwrap().unwrap();
    assert_eq!(encoded, body.encode().unwrap().unwrap(), "deterministic");
    assert!(encoded
        .content_type
        .starts_with("multipart/form-data; boundary=dokk-"));
    let boundary = encoded
        .content_type
        .split("boundary=")
        .nth(1)
        .unwrap()
        .to_string();
    let text = String::from_utf8(encoded.bytes.clone()).unwrap();
    assert!(text.contains(&format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"doc \\\"v1\\\".txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n"
    )));
    assert!(text.contains(&format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{{\"k\":1}}\r\n"
    )));
    assert!(text.ends_with(&format!("--{boundary}--\r\n")));
    // The boundary never collides with part payloads (RFC 2046).
    if let TransportBody::Multipart { parts } = &body {
        for part in parts {
            assert!(!part
                .bytes
                .windows(boundary.len())
                .any(|w| w == boundary.as_bytes()));
        }
    }
}

#[test]
fn multipart_part_content_type_rejects_crlf_header_injection() {
    let body = TransportBody::Multipart {
        parts: vec![MultipartPart {
            name: "file".into(),
            filename: Some("a.txt".into()),
            // A crafted value could terminate the part headers and
            // forge an extra part; rejected like `Bytes` content types.
            content_type: Some("text/plain\r\nX-Forged: 1".into()),
            bytes: b"hi".to_vec(),
        }],
    };
    let err = body.encode().unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)), "{err:?}");
}

#[test]
fn multipart_boundary_depends_on_part_shape_not_payload_bytes() {
    let shape = |bytes: &[u8]| MultipartPart {
        name: "file".into(),
        filename: Some("a.bin".into()),
        content_type: Some("application/octet-stream".into()),
        bytes: bytes.to_vec(),
    };
    // Same shape, different content → same boundary (payload is not
    // hashed; the salt loop guarantees non-collision instead).
    assert_eq!(
        multipart_boundary(&[shape(b"aaaa")]),
        multipart_boundary(&[shape(b"zzzz")])
    );
    // A different payload length or name changes the boundary.
    assert_ne!(
        multipart_boundary(&[shape(b"aaaa")]),
        multipart_boundary(&[shape(b"aaa")])
    );
    let mut renamed = shape(b"aaaa");
    renamed.name = "other".into();
    assert_ne!(
        multipart_boundary(&[shape(b"aaaa")]),
        multipart_boundary(&[renamed])
    );
}

#[test]
fn query_builder_encodes_in_insertion_order() {
    let req = TransportRequest::get("/api/v1/chats/", AuthSource::Anonymous)
        .with_query("page", "2")
        .with_query("q", "a b&c");
    assert_eq!(req.full_path(), "/api/v1/chats/?page=2&q=a+b%26c");
    let plain = TransportRequest::get("/health", AuthSource::Anonymous);
    assert_eq!(plain.full_path(), "/health");
    // A query already embedded in the path is preserved, not doubled.
    let embedded = TransportRequest::get("/x?a=1", AuthSource::Anonymous).with_query("b", "2");
    assert_eq!(embedded.full_path(), "/x?a=1&b=2");
}

#[test]
fn request_builders_carry_headers_and_body() {
    let req = TransportRequest::post("/x", AuthSource::Anonymous, serde_json::json!({}))
        .with_header("X-Dokk", "1")
        .with_body(TransportBody::Empty);
    assert_eq!(req.headers, vec![("X-Dokk".to_string(), "1".to_string())]);
    assert!(req.body.is_empty());
    assert_eq!(req.method, HttpMethod::Post);
    let get = TransportRequest::get("/y", AuthSource::Anonymous);
    assert_eq!(get.method, HttpMethod::Get);
    assert!(get.query.is_empty() && get.headers.is_empty());
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test]
async fn browser_marker_and_crlf_headers_rejected_before_send() {
    let transport = HttpTransport::new("https://example.test").unwrap();
    for (name, value) in [
        ("Origin", "https://evil.test"),
        ("Referer", "https://evil.test"),
        ("Sec-Fetch-Mode", "cors"),
        ("X-WebUI-Client", "browser"),
        ("Cookie", "token=x"),
        ("X-Ok", "bad\r\nvalue"),
    ] {
        let err = transport
            .request(
                TransportRequest::get("/api/v1/models", AuthSource::Anonymous)
                    .with_header(name, value),
            )
            .await
            .unwrap_err();
        assert!(
            matches!(err, DokkClientError::InvalidInput(_)),
            "{name}: {err:?}"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod network_behavior {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn buffered_request_times_out_to_network_error() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        // Accept and never respond.
        let server = tokio::spawn(async move {
            let (_socket, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let timeouts = HttpTimeouts {
            connect: Duration::from_millis(500),
            request: Duration::from_millis(100),
            stream_idle: Duration::from_millis(100),
        };
        let transport =
            HttpTransport::with_timeouts(&format!("http://127.0.0.1:{port}"), timeouts).unwrap();
        let err = transport
            .request(TransportRequest::get(
                "/api/v1/models",
                AuthSource::Anonymous,
            ))
            .await
            .unwrap_err();
        assert!(matches!(err, DokkClientError::Network(_)), "{err:?}");
        server.abort();
    }

    #[tokio::test]
    async fn stream_idle_read_times_out_to_network_error() {
        use futures::StreamExt as _;
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                      Transfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
                )
                .await
                .unwrap();
            // Keep the connection open without completing the chunk.
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let timeouts = HttpTimeouts {
            connect: Duration::from_millis(500),
            request: Duration::from_millis(500),
            stream_idle: Duration::from_millis(100),
        };
        let transport =
            HttpTransport::with_timeouts(&format!("http://127.0.0.1:{port}"), timeouts).unwrap();
        let mut stream = transport
            .stream(TransportRequest::get("/stream", AuthSource::Anonymous))
            .await
            .unwrap();
        let mut saw_network = false;
        while let Some(item) = stream.next().await {
            if matches!(item, Err(DokkClientError::Network(_))) {
                saw_network = true;
                break;
            }
        }
        assert!(saw_network, "idle stream must yield a Network error");
        server.abort();
    }

    #[tokio::test]
    async fn request_sends_query_headers_and_encoded_body_on_the_wire() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let recorded = Arc::new(std::sync::Mutex::new(None::<(String, String)>));
        let recorded_server = Arc::clone(&recorded);
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0_u8; 1024];
            let head_end = loop {
                let n = socket.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4) {
                    break pos;
                }
            };
            let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
            let content_length = head
                .to_ascii_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            while buf.len() - head_end < content_length {
                let n = socket.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
            }
            let body = String::from_utf8_lossy(&buf[head_end..]).into_owned();
            *recorded_server.lock().unwrap() = Some((head, body));
            let response = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        });
        let transport = HttpTransport::new(&format!("http://127.0.0.1:{port}")).unwrap();
        let req = TransportRequest::new(HttpMethod::Post, "/api/v1/files/", AuthSource::Anonymous)
            .with_query("process", "true")
            .with_header("X-Dokk-Test", "1")
            .with_body(TransportBody::Bytes {
                content_type: "application/octet-stream".into(),
                bytes: b"payload".to_vec(),
            });
        transport.request(req).await.unwrap();
        server.await.unwrap();
        let (head, body) = recorded.lock().unwrap().clone().unwrap();
        let lower = head.to_ascii_lowercase();
        assert!(
            head.starts_with("POST /api/v1/files/?process=true HTTP/1.1"),
            "{head}"
        );
        assert!(lower.contains("\r\nx-dokk-test: 1\r\n"), "{head}");
        assert!(
            lower.contains("\r\ncontent-type: application/octet-stream\r\n"),
            "{head}"
        );
        assert_eq!(body, "payload");
    }
}

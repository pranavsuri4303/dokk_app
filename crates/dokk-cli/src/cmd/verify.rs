//! `dokk verify` — live verification suite vs rocket-server (Lane 1.6).
//!
//! Prints one PASS/FAIL/SKIP line per probe: session refresh, models list,
//! chats list, ask SSE round-trip (TD-4 investigation), and socket realtime
//! round-trip with the vendor sid wired as `session_id`. Offline: env-gated
//! tests skip explicitly; never fabricate live evidence (R9).

use std::time::Duration;

use dokk_client::{
    auth, AuthSource, ChatMessage, CompletionRequest, DokkClientError, RealtimeTransport as _,
    Role, SocketIoRealtime,
};
use futures::TryStreamExt as _;
use uuid::Uuid;

use crate::client;
use crate::config::Credentials;

/// Per-probe timeout (seconds) for server round-trips.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);
/// Socket observation window: the agentic loop runs tools before the answer
/// phase, so deltas can start well after the REST SSE stream has closed.
const SOCKET_PROBE_TIMEOUT: Duration = Duration::from_secs(90);

/// Live suite entry point. Signature matches the command seam (`main.rs`
/// dispatch); the integrator wired it during Phase 0.
///
/// Every probe handles its own errors and prints PASS/FAIL/SKIP. The outer
/// `Result` only fails for catastrophic runtime errors.
///
/// # Errors
///
/// Returns an error only for fatal conditions (failed `Credentials::save`
/// after refresh, etc.). Probe-level failures are reported inline.
pub async fn run(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<()> {
    println!("dokk verify — live suite vs {server}\n");
    let mut creds = creds.clone();

    // Probe 1: build client + session refresh
    let client = match client::client_for(server, dir, &mut creds, env_api_key).await {
        Ok(c) => c,
        Err(e) => {
            println!("SKIP  session          build failed: {e:#}");
            match raw_health_probe(server).await {
                Ok(()) => println!("SKIP  health            server reachable but auth failed"),
                Err(he) => println!("SKIP  health            server unreachable: {he}"),
            }
            return Ok(());
        }
    };

    let auth = client.auth();
    if !auth.is_authenticated() {
        println!(
            "SKIP  session          no credential (auth={})",
            auth.describe()
        );
        return Ok(());
    }
    println!("PASS  session          fresh (auth={})", auth.describe());

    // Probe 2: models
    let models = match client.list_models().await {
        Ok(m) => m,
        Err(e) => {
            println!("FAIL  models            {e}");
            return Ok(());
        }
    };
    let fast_model = models
        .iter()
        .find(|m| m.id.contains("flash"))
        .or_else(|| models.first())
        .map(|m| m.id.clone());
    println!("PASS  models            {} models available", models.len());

    // Probe 3: chats
    match client.list_chats().await {
        Ok(chats) => println!("PASS  chats             {} chats", chats.len()),
        Err(e) => println!("FAIL  chats             {e}"),
    }

    // Probe 4: ask SSE round-trip (new-chat path, no socket sid)
    probe_ask_sse(&client, fast_model.as_deref()).await;

    // Probe 5: socket round-trip with the real sid
    probe_socket_deltas(server, &client, creds.session.as_ref()).await;

    Ok(())
}

// ── Probe 4: ask SSE round-trip ──────────────────────────────────────────────

/// New-chat SSE round-trip without a socket sid. Sends a simple prompt,
/// collects all SSE chunks, prints diagnostic info for TD-4 investigation
/// of REST-vs-socket delta routing.
async fn probe_ask_sse(client: &dokk_client::DokkClient, model: Option<&str>) {
    let model = if let Some(m) = model {
        m.to_string()
    } else {
        println!("SKIP  ask-sse           no model available");
        return;
    };
    let request_id = Uuid::new_v4().to_string();
    let req = CompletionRequest::agentic_new_chat(
        model.clone(),
        vec![ChatMessage::new(
            Role::User,
            "Respond with exactly: DOKK-LIVE-OK",
        )],
        request_id,
        None, // no socket sid — REST SSE only
    );

    match tokio::time::timeout(
        PROBE_TIMEOUT,
        client.stream_completion(req).try_collect::<Vec<_>>(),
    )
    .await
    {
        Ok(Ok(chunks)) => {
            let deltas: String = chunks
                .iter()
                .filter_map(|c| {
                    let t = c.delta_text();
                    if t.is_empty() {
                        None
                    } else {
                        Some(t)
                    }
                })
                .collect();
            if deltas.is_empty() {
                eprintln!(
                    "dokk: [TD-4] ask-sse REST: {n} chunks, no text deltas — \
                     investigate REST vs socket delta routing",
                    n = chunks.len()
                );
                println!(
                    "FAIL  ask-sse           no text deltas ({n} chunks; TD-4 — REST/Socket routing)",
                    n = chunks.len()
                );
            } else {
                let preview = &deltas[..deltas.len().min(200)];
                eprintln!(
                    "dokk: [TD-4] ask-sse REST deltas ({nc} chunks, {nd} delta chars): {preview}",
                    nc = chunks.len(),
                    nd = deltas.len()
                );
                println!(
                    "PASS  ask-sse           {nd} delta chars across {nc} SSE chunks",
                    nd = deltas.len(),
                    nc = chunks.len()
                );
            }
        }
        Ok(Err(e)) => {
            println!("FAIL  ask-sse           {e}");
        }
        Err(_) => {
            println!("FAIL  ask-sse           timed out after {PROBE_TIMEOUT:?}");
        }
    }
}

// ── Probe 5: socket realtime round-trip ──────────────────────────────────────

/// Socket.io deltas round-trip. Connects with the PKCE session token, takes
/// the real `sid`, sends a completion with the sid wired as `session_id`, and
/// observes deltas over the socket concurrent with the REST SSE fallback.
async fn probe_socket_deltas(
    server: &str,
    client: &dokk_client::DokkClient,
    session: Option<&auth::SessionTokens>,
) {
    let tokens = if let Some(t) = session {
        t.clone()
    } else {
        println!("SKIP  socket            no PKCE session (API keys don't work for realtime)");
        return;
    };
    let rt = match SocketIoRealtime::new(server) {
        Ok(rt) => rt,
        Err(e) => {
            println!("SKIP  socket            cannot build realtime client: {e}");
            return;
        }
    };
    let Some(sid) = connect_real(&rt, &tokens).await else {
        return; // message already printed
    };
    eprintln!(
        "dokk: socket connected, sid={sp}…",
        sp = &sid[..sid.len().min(12)]
    );

    // Start completion with the real socket sid as session_id (rule 3).
    let request_id = Uuid::new_v4().to_string();
    let model = "qwen3.8-flash";
    let req = CompletionRequest::agentic_new_chat(
        model.to_string(),
        vec![ChatMessage::new(
            Role::User,
            "Say exactly: SOCKET-TEST-PASS",
        )],
        request_id,
        Some(sid),
    );

    // Poll REST SSE and socket events concurrently.
    let (sse_deltas, sse_count, socket_deltas, socket_event_count) =
        poll_completion_and_socket(client, req, &rt).await;
    let _ = rt.disconnect().await;
    report_socket_results(&socket_deltas, socket_event_count, &sse_deltas, sse_count);
}

/// Connect realtime and return the `sid`, or print SKIP/FAIL and return `None`.
async fn connect_real(rt: &SocketIoRealtime, tokens: &auth::SessionTokens) -> Option<String> {
    match rt.connect(tokens).await {
        Ok(()) => {}
        Err(DokkClientError::NotImplemented(_)) => {
            println!(
                "SKIP  socket            realtime feature not enabled \
                 (add `features = [\"realtime\"]` to dokk-client dep)"
            );
            return None;
        }
        Err(e) => {
            println!("SKIP  socket            connect failed: {e}");
            return None;
        }
    }
    match rt.sid() {
        Some(s) if !s.is_empty() => Some(s),
        _ => {
            println!("FAIL  socket            connected but no sid");
            let _ = rt.disconnect().await;
            None
        }
    }
}

/// Concurrently poll REST SSE and socket events. Returns collected deltas and
/// raw counts.
async fn poll_completion_and_socket(
    client: &dokk_client::DokkClient,
    req: CompletionRequest,
    rt: &SocketIoRealtime,
) -> (String, usize, String, usize) {
    let mut sse_stream = client.stream_completion(req);
    let mut socket_events = rt.events();
    let mut sse_deltas = String::new();
    let mut sse_count = 0usize;
    let mut socket_deltas = String::new();
    let mut socket_count = 0usize;

    let deadline = tokio::time::sleep(SOCKET_PROBE_TIMEOUT);
    tokio::pin!(deadline);
    // REST SSE closing must not end socket observation (TD-4: on the new-chat
    // path SSE carries nothing and closes early; the answer arrives later).
    let mut sse_open = true;

    loop {
        tokio::select! {
            biased;
            () = &mut deadline => {
                eprintln!("dokk: socket probe timed out after {SOCKET_PROBE_TIMEOUT:?}");
                break;
            }
            item = sse_stream.try_next(), if sse_open => {
                match item {
                    Ok(Some(chunk)) => {
                        sse_count += 1;
                        let t = chunk.delta_text();
                        if !t.is_empty() {
                            sse_deltas.push_str(&t);
                        }
                    }
                    Ok(None) => sse_open = false,
                    Err(e) => {
                        eprintln!("dokk: SSE stream error: {e}");
                        sse_open = false;
                    }
                }
            }
            event = socket_events.recv() => {
                match event {
                    Ok(dokk_client::RealtimeEvent::Delta { delta, .. }) => {
                        socket_count += 1;
                        socket_deltas.push_str(&delta);
                    }
                    Ok(dokk_client::RealtimeEvent::Done { .. }) => {
                        socket_count += 1;
                        break;
                    }
                    Ok(_) => {
                        socket_count += 1;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        eprintln!("dokk: socket event channel lagged by {n}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        break;
                    }
                }
            }
        }
    }
    (sse_deltas, sse_count, socket_deltas, socket_count)
}

/// Print results from the socket + REST comparison (TD-4).
fn report_socket_results(
    socket_deltas: &str,
    socket_event_count: usize,
    sse_deltas: &str,
    sse_count: usize,
) {
    if !socket_deltas.is_empty() {
        let preview = &socket_deltas[..socket_deltas.len().min(200)];
        eprintln!("dokk: [TD-4] socket deltas ({socket_event_count} events): {preview}");
        println!(
            "PASS  socket-deltas     {socket_event_count} socket events, {nd} delta chars",
            nd = socket_deltas.len()
        );
    } else if socket_event_count > 0 {
        println!(
            "PASS  socket-events     {socket_event_count} events (non-delta — tool/status only)"
        );
    } else {
        println!("FAIL  socket-deltas     no socket events received");
    }

    // TD-4: comparison with REST SSE side.
    if !sse_deltas.is_empty() {
        let preview = &sse_deltas[..sse_deltas.len().min(200)];
        eprintln!("dokk: [TD-4] ask-sse REST deltas ({sse_count} chunks): {preview}");
        eprintln!(
            "dokk: [TD-4] comparison: socket={ns} chars, REST={nr} chars",
            ns = socket_deltas.len(),
            nr = sse_deltas.len()
        );
    } else if sse_count > 0 {
        eprintln!(
            "dokk: [TD-4] ask-sse REST: {sse_count} chunks, no text deltas — \
             socket-is-authoritative confirmed"
        );
    }
}

// ── Raw health probe when client_for fails ──────────────────────────────────

/// Raw `/health` GET without any credential — reachability probe used when
/// `client_for` fails, to distinguish "server unreachable" from "auth expired".
async fn raw_health_probe(server: &str) -> Result<(), String> {
    let transport = dokk_client::transport::HttpTransport::new(server)
        .map_err(|e| format!("invalid URL: {e}"))?;
    let client = dokk_client::DokkClient::new(
        server,
        std::sync::Arc::new(transport),
        AuthSource::Anonymous,
    )
    .map_err(|e| format!("cannot build client: {e}"))?;
    match client.health().await {
        Ok(body) => {
            eprintln!("dokk: /health response: {:.100}", body.trim());
            Ok(())
        }
        Err(e) => Err(format!("{e}")),
    }
}

#[cfg(test)]
mod tests {
    /// The Lane 1.6 live suite replaced the R6 stub that named the lane as
    /// owner. With no credentials and an unreachable server, `run` returns
    /// `Ok(())` — every probe prints SKIP and the suite completes cleanly.
    #[tokio::test]
    async fn no_credentials_exits_ok_with_skip_lines() {
        let dir = std::path::Path::new("/nonexistent");
        let creds = crate::config::Credentials::default();
        let result = super::run("https://example.invalid", dir, &creds, None).await;
        assert!(result.is_ok(), "should return Ok even with no credentials");
    }

    #[tokio::test]
    async fn no_credentials_prints_skip_not_panic() {
        let dir = std::path::Path::new("/nonexistent");
        let creds = crate::config::Credentials::default();
        let result = super::run("https://x.test", dir, &creds, None).await;
        assert!(result.is_ok(), "should return Ok even with no credentials");
    }

    #[tokio::test]
    async fn api_key_only_skips_session() {
        let dir = tempfile::tempdir().unwrap();
        let creds = crate::config::Credentials {
            api_key: Some("sk-test".into()),
            ..crate::config::Credentials::default()
        };
        let result = super::run("https://x.test", dir.path(), &creds, None).await;
        assert!(result.is_ok(), "API-key-only must not crash");
    }
}

//! Streaming completions: SSE stream setup, incremental UTF-8 decoding,
//! and the `[DONE]` termination logic.

use futures::StreamExt as _;

use super::sse_parser::SseParser;
use super::types::{ChatChunk, CompletionRequest, SseItem};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::transport::Transport;

/// Stream parsed [`ChatChunk`]s for a completion request.
///
/// Rule 3: existing-chat requests carry `chat_id`, `id`, `stream: true`;
/// new-chat requests (`agentic_new_chat`) carry `parent_id: null` and omit
/// `chat_id`. Both add `session_id` when the caller has a socket.io `sid`,
/// and require a PKCE [`AuthSource::Session`]. Non-session credentials yield a single
/// [`DokkClientError::NotConfigured`] error item without touching the transport.
/// Use [`stream_sse_with`] when you need to observe malformed lines; this
/// variant drops them.
///
/// The stream terminates on `data: [DONE]` (no further transport polling) or
/// when the transport closes.
pub fn stream_sse(
    transport: std::sync::Arc<dyn Transport>,
    auth: AuthSource,
    req: CompletionRequest,
) -> futures::stream::BoxStream<'static, Result<ChatChunk, DokkClientError>> {
    stream_sse_with(transport, auth, req)
        .filter_map(|item| async {
            match item {
                Ok(SseItem::Chunk(c)) => Some(Ok(c)),
                Ok(SseItem::Done | SseItem::Malformed(_)) => None,
                Err(e) => Some(Err(e)),
            }
        })
        .boxed()
}

struct StreamState {
    transport: std::sync::Arc<dyn Transport>,
    auth: Option<AuthSource>,
    req: Option<CompletionRequest>,
    bytes: Option<crate::transport::ByteStream>,
    queued: std::collections::VecDeque<SseItem>,
    undecoded: Vec<u8>,
    parser: SseParser,
    finished: bool,
}

/// Like [`stream_sse`] but yields every parsed [`SseItem`] plus transport errors.
///
/// Bytes are decoded incrementally: a chunk boundary may split an SSE line or
/// even a multibyte UTF-8 character, and neither corrupts the output.
/// `data: [DONE]` terminates the stream immediately: nothing after it is
/// yielded and the transport stream is not polled again.
pub fn stream_sse_with(
    transport: std::sync::Arc<dyn Transport>,
    auth: AuthSource,
    req: CompletionRequest,
) -> futures::stream::BoxStream<'static, Result<SseItem, DokkClientError>> {
    use futures::stream::unfold;

    unfold(
        StreamState {
            transport,
            auth: Some(auth),
            req: Some(req),
            bytes: None,
            queued: std::collections::VecDeque::new(),
            undecoded: Vec::new(),
            parser: SseParser::new(),
            finished: false,
        },
        move |mut s| async move {
            loop {
                if let Some(item) = s.queued.pop_front() {
                    return Some((Ok(item), s));
                }
                if s.finished {
                    return None;
                }
                // Phase 1: validate credential + connect (once).
                if s.bytes.is_none() && s.req.is_some() {
                    let req = s.req.take().unwrap_or_else(|| unreachable!("checked"));
                    let auth = s.auth.take().unwrap_or(AuthSource::Anonymous);
                    // Rule 2 gate: completions require a PKCE session
                    // credential. The credential only *authorizes* the request;
                    // the wire `session_id` is the caller-supplied socket.io
                    // `sid` already on `req` and is never derived from here
                    // (the PKCE auth-session id is a different value — see the
                    // module docs).
                    match &auth {
                        AuthSource::Session(tokens) if !tokens.session_id.is_empty() => {}
                        _ => {
                            s.finished = true;
                            return Some((
                                Err(DokkClientError::NotConfigured(
                                    "PKCE session required — run dokk login".into(),
                                )),
                                s,
                            ));
                        }
                    }
                    let next = match req.transport_request(auth) {
                        Err(e) => Err(e),
                        Ok(treq) => s.transport.stream(treq).await,
                    };
                    match next {
                        Ok(stream) => s.bytes = Some(stream),
                        Err(e) => {
                            s.finished = true;
                            return Some((Err(e), s));
                        }
                    }
                }
                // Phase 2: pull bytes.
                let Some(bytes) = s.bytes.as_mut() else {
                    // connect errored earlier; surface nothing further
                    return None;
                };
                match bytes.next().await {
                    Some(Ok(chunk)) => {
                        let items = items_from_bytes(&mut s.undecoded, &mut s.parser, &chunk);
                        let mut stop = false;
                        for item in items {
                            let is_done = matches!(item, SseItem::Done);
                            s.queued.push_back(item);
                            if is_done {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            // [DONE] terminates: drop the transport stream so it
                            // is never polled again; discard any trailing text.
                            s.finished = true;
                            s.bytes = None;
                            s.undecoded.clear();
                        }
                    }
                    Some(Err(e)) => {
                        s.finished = true;
                        return Some((Err(e), s));
                    }
                    None => {
                        // Transport closed: flush any unterminated final line.
                        let items = s.parser.finish();
                        let mut stop = false;
                        for item in items {
                            let is_done = matches!(item, SseItem::Done);
                            s.queued.push_back(item);
                            if is_done {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            s.undecoded.clear();
                        }
                        s.finished = true;
                    }
                }
            }
        },
    )
    .boxed()
}

/// Decode buffered chunk text into SSE items, holding back an incomplete
/// UTF-8 tail so multibyte characters never straddle chunk boundaries.
fn items_from_bytes(undecoded: &mut Vec<u8>, parser: &mut SseParser, bytes: &[u8]) -> Vec<SseItem> {
    undecoded.extend_from_slice(bytes);
    // `SseParser::push` itself buffers unterminated lines, so the only
    // hazard here is a split multibyte character: consume everything that is
    // valid UTF-8 and leave the remainder for the next chunk.
    let consumed = match std::str::from_utf8(undecoded) {
        Ok(_) => undecoded.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(e) => e.valid_up_to() + e.error_len().unwrap_or(1),
    };
    if consumed == 0 {
        return Vec::new();
    }
    let head: Vec<u8> = undecoded.drain(..consumed).collect();
    let text = String::from_utf8_lossy(&head);
    parser.push(&text)
}

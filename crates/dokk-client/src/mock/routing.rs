//! Route-matching helpers for [`MockTransport`](super::transport::MockTransport).

use crate::transport::HttpMethod;

/// A single scripted interaction.
#[derive(Debug, Clone)]
pub struct CannedResponse {
    /// Matched HTTP method.
    pub method: HttpMethod,
    /// Matched path with optional query string; query pairs are matched as a
    /// multiset (order-insensitive).
    pub path: String,
    /// Status to return.
    pub status: u16,
    /// Body for buffered requests or non-scripted streams.
    pub body: Vec<u8>,
    /// Scripted stream chunks (`None` = single buffered chunk).
    pub chunks: Option<Vec<Vec<u8>>>,
}

/// Split a target into (path, query pairs), percent-decoding the query.
pub(crate) fn split_target(target: &str) -> (String, Vec<(String, String)>) {
    match target.split_once('?') {
        Some((path, query)) => (
            path.to_string(),
            url::form_urlencoded::parse(query.as_bytes())
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect(),
        ),
        None => (target.to_string(), Vec::new()),
    }
}

/// Query-aware route equality: same path, same query pair multiset.
pub(crate) fn route_matches(route: &CannedResponse, method: HttpMethod, target: &str) -> bool {
    if route.method != method {
        return false;
    }
    let (route_path, mut route_query) = split_target(&route.path);
    let (req_path, mut req_query) = split_target(target);
    if route_path != req_path {
        return false;
    }
    route_query.sort();
    req_query.sort();
    route_query == req_query
}

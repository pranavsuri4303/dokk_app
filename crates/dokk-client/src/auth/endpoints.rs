use crate::error::DokkClientError;
use crate::transport::{Transport, TransportRequest};

use super::pkce::{is_challenge_charset_valid, is_state_charset_valid, is_valid_code_verifier};
use super::types::{
    AuthResponse, AuthSource, RawCredentials, SessionRequestPayload, SessionRequestResponse,
    SessionTokens, SignInOutcome, CODE_CHALLENGE_LEN, STATE_MAX_LEN, STATE_MIN_LEN,
};

/// Path of the session-request creation endpoint.
pub const SESSION_REQUESTS_PATH: &str = "/api/v1/auths/sessions/requests";
/// Path of the code-for-credentials exchange endpoint.
pub const SESSION_EXCHANGE_PATH: &str = "/api/v1/auths/sessions/exchange";
/// Path of the access-token refresh endpoint.
pub const SESSION_REFRESH_PATH: &str = "/api/v1/auths/sessions/refresh";
/// Path of the owned-server email + password sign-in endpoint.
pub const SIGNIN_PATH: &str = "/api/v1/auths/signin";

fn validate_redirect_uri(redirect_uri: &str) -> Result<(), DokkClientError> {
    let parsed = url::Url::parse(redirect_uri).map_err(|_| {
        DokkClientError::InvalidInput(
            "redirect_uri must be a loopback http://127.0.0.1:<port> URI".into(),
        )
    })?;
    let valid = parsed.scheme() == "http"
        && parsed.host_str() == Some("127.0.0.1")
        && parsed.port().is_some_and(|port| port != 0)
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if valid {
        Ok(())
    } else {
        Err(DokkClientError::InvalidInput(
            "redirect_uri must be a loopback http://127.0.0.1:<port> URI with no userinfo, query, or fragment"
                .into(),
        ))
    }
}

/// `POST /api/v1/auths/sessions/requests` — register a PKCE challenge.
///
/// # Errors
///
/// Returns [`DokkClientError`] on invalid input, transport failure, or non-2xx response.
pub async fn create_session_request(
    transport: &dyn Transport,
    name: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<SessionRequestResponse, DokkClientError> {
    let name_len = name.chars().count();
    if !(1..=100).contains(&name_len) {
        return Err(DokkClientError::InvalidInput(
            "session request name must be 1-100 characters".into(),
        ));
    }
    if !is_state_charset_valid(state) {
        return Err(DokkClientError::InvalidInput(format!(
            "state must be {STATE_MIN_LEN}-{STATE_MAX_LEN} chars of [A-Za-z0-9_-]"
        )));
    }
    if !is_challenge_charset_valid(code_challenge) {
        return Err(DokkClientError::InvalidInput(format!(
            "code_challenge must be exactly {CODE_CHALLENGE_LEN} chars of [A-Za-z0-9_-]"
        )));
    }
    validate_redirect_uri(redirect_uri)?;
    let payload = SessionRequestPayload {
        name: name.to_string(),
        redirect_uri: redirect_uri.to_string(),
        state: state.to_string(),
        code_challenge: code_challenge.to_string(),
    };
    let body = serde_json::to_value(&payload)?;
    let req = TransportRequest::post(SESSION_REQUESTS_PATH, AuthSource::Anonymous, body);
    let resp = transport.request(req).await?;
    resp.json::<SessionRequestResponse>()
}

/// `POST /api/v1/auths/signin` — verify email + password, issue a bearer session.
///
/// # Errors
///
/// [`DokkClientError::Http`] (401/400), transport, or decode error.
pub async fn signin(
    transport: &dyn Transport,
    email: &str,
    password: &str,
) -> Result<SignInOutcome, DokkClientError> {
    let body = serde_json::json!({ "email": email, "password": password });
    let req = TransportRequest::post(SIGNIN_PATH, AuthSource::Anonymous, body);
    let resp = transport.request(req).await?;
    let raw: AuthResponse = resp.json()?;
    Ok(raw.into_outcome())
}

/// `POST /api/v1/auths/sessions/exchange` — callback code for session credentials.
///
/// # Errors
///
/// Returns [`DokkClientError`] on invalid input, transport failure, or non-2xx response.
pub async fn exchange_session_code(
    transport: &dyn Transport,
    session_id: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<SessionTokens, DokkClientError> {
    if !is_valid_code_verifier(code_verifier) {
        return Err(DokkClientError::InvalidInput(
            "code_verifier must be 43-128 chars of RFC 7636 unreserved characters".into(),
        ));
    }
    let body = serde_json::json!({
        "session_id": session_id,
        "code": code,
        "code_verifier": code_verifier,
        "redirect_uri": redirect_uri,
    });
    let req = TransportRequest::post(SESSION_EXCHANGE_PATH, AuthSource::Anonymous, body);
    let resp = transport.request(req).await?;
    let raw: RawCredentials = resp.json()?;
    Ok(raw.into_tokens(None, Some(session_id)))
}

#[cfg(not(target_arch = "wasm32"))]
async fn post_refresh(
    transport: &dyn Transport,
    refresh_token: &str,
    request_id: &str,
) -> Result<RawCredentials, DokkClientError> {
    let body = serde_json::json!({
        "refresh_token": refresh_token,
        "request_id": request_id,
    });
    let req = TransportRequest::post(SESSION_REFRESH_PATH, AuthSource::Anonymous, body);
    let resp = transport.request(req).await?;
    resp.json()
}

#[cfg(not(target_arch = "wasm32"))]
fn is_retryable_refresh_error(err: &DokkClientError) -> bool {
    matches!(
        err,
        DokkClientError::Network(_)
            | DokkClientError::Http {
                status: 500..=599,
                ..
            }
    )
}

/// `POST /api/v1/auths/sessions/refresh` — mint fresh credentials. Native-only.
///
/// # Errors
///
/// Returns [`DokkClientError`] on auth failure, transport failure, or non-2xx response.
#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_session_with(
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, DokkClientError> {
    let refresh_token = tokens
        .refresh_token
        .as_deref()
        .ok_or_else(|| DokkClientError::Auth("no refresh token stored".into()))?;
    let request_id = super::pkce::random_uuid_v4();
    let first = post_refresh(transport, refresh_token, &request_id).await;
    let raw = match first {
        Ok(raw) => raw,
        Err(err) if is_retryable_refresh_error(&err) => {
            post_refresh(transport, refresh_token, &request_id).await?
        }
        Err(err) => return Err(err),
    };
    Ok(raw.into_tokens(Some(tokens), None))
}

/// `POST /api/v1/auths/sessions/refresh` — compatibility wrapper. Native-only.
///
/// # Errors
///
/// Returns [`DokkClientError`] on auth failure, transport failure, or non-2xx response.
#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_session(
    transport: &dyn Transport,
    refresh_token: &str,
) -> Result<SessionTokens, DokkClientError> {
    let prior = SessionTokens {
        session_id: String::new(),
        access_token: String::new(),
        refresh_token: Some(refresh_token.to_string()),
        expires_at_unix_ms: 0,
        refresh_expires_at_unix_ms: 0,
    };
    refresh_session_with(transport, &prior).await
}

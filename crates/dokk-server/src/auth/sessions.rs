//! PKCE native-client session handlers.
//!
//! Vendor reference: `vendor/open-webui@dd63cdd5 backend/open_webui/routers/sessions.py`.
//! Contract slice: `docs/api/domains/auths.json`.
//!
//! Flow: POST /requests → browser opens /auth/sessions/{id} → user approves →
//! server mints a short-lived `session_code` JWT, redirects to the native
//! client's 127.0.0.1 loopback → client POSTs /exchange with code + verifier →
//! server returns `SessionCredentials` (access + refresh JWTs).
//!
//! The `session_id` returned by /requests is the PKCE auth-session id — NOT
//! the socket.io sid (rule 2). API keys (`sk-...`) are never accepted for
//! realtime; only session tokens work with `/ws/socket.io`.

use axum::extract::State;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Json;
use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::sessions_types::{
    base64url_nopad_sha256, sha256_hex, validate_code_challenge, validate_loopback_redirect,
    validate_state, AuthorizeForm, ExchangeForm, RefreshForm, SessionCredentialsResponse,
    SessionRequestForm, SessionRequestResponse,
};
use crate::auth::tokens;
use crate::error::ServerError;
use crate::store::SessionRecord;

// ── Route handlers ───────────────────────────────────────────────────────

/// `POST /api/v1/auths/sessions/requests` — open a PKCE session request.
///
/// No user authentication needed; creates a pending row with `expires_at`
/// = now + 600 s (vendor `sessions.py:131`). Rate limiting: 30 req / 60 s
/// (vendor `sessions.py:40,90-93`).
pub async fn create_session_request(
    State(state): State<AppState>,
    Json(form): Json<SessionRequestForm>,
) -> Result<Json<SessionRequestResponse>, ServerError> {
    // Validate loopback redirect_uri (vendor sessions.py:49-71).
    validate_loopback_redirect(&form.redirect_uri)?;
    // Validate code_challenge is exactly 43 chars of base64url.
    validate_code_challenge(&form.code_challenge)?;
    // Validate state length and charset.
    validate_state(&form.state)?;

    let session_id = Uuid::now_v7();
    let now = Utc::now();
    let expires_at = now + Duration::seconds(600); // 10 min (vendor :131)

    let record = SessionRecord {
        id: session_id,
        user_id: None,
        token_hash: None,
        refresh_token_hash: None,
        data: serde_json::json!({
            "name": form.name,
            "redirect_uri": form.redirect_uri,
            "state": form.state,
        }),
        expires_at,
        idle_timeout_sec: None,
        created_at: now,
    };

    state.stores.sessions.create_session(record).await?;

    // Store challenge + redirect (vendor :122-130). code_hash is NOT set
    // here — the authorize handler persists digest(code) (vendor :297).
    state
        .stores
        .sessions
        .set_pkce_challenge(session_id, &form.code_challenge, &form.redirect_uri)
        .await?;

    Ok(Json(SessionRequestResponse {
        session_id: session_id.to_string(),
    }))
}

/// `GET /auth/sessions/{session_id}` — HTML approval page.
///
/// Returns a styled, self-contained page. An unauthenticated browser gets a
/// same-origin sign-in form (fetch → `/api/v1/auths/signin`, then reload);
/// an authenticated browser gets the Approve/Deny forms; an unknown or
/// expired session gets a friendly error page. Never returns raw JSON.
#[allow(clippy::missing_errors_doc)]
pub async fn approval_page(
    State(state): State<AppState>,
    axum::extract::Path(session_id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
) -> Result<Html<String>, ServerError> {
    use crate::auth::approval_page;

    let Some(session) = state.stores.sessions.get_session(session_id).await? else {
        return Ok(Html(approval_page::error_page(
            "Request not found",
            "This sign-in request no longer exists or has already been completed.",
        )));
    };
    if session.expires_at <= Utc::now() {
        return Ok(Html(approval_page::error_page(
            "Request expired",
            "This sign-in request has expired. Try again from the app.",
        )));
    }

    let name = session
        .data
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown app");

    let Some(auth) = crate::auth::middleware::authenticate_cookie(&state, &headers)
        .await
        .ok()
    else {
        return Ok(Html(approval_page::signin_page(name)));
    };

    match state.stores.users.get_user(auth.user_id).await? {
        Some(user) => Ok(Html(approval_page::approve_page(name, session_id, &user))),
        None => Ok(Html(approval_page::signin_page(name))),
    }
}

/// `POST /api/v1/auths/sessions/{session_id}/authorize` — handle browser
/// approval/denial.
///
/// Vendor: `routers/sessions.py:261-305`. On "approve", mints a
/// `session_code` JWT (typ: `"session_code"`) with 60 s expiry and
/// redirects to the loopback URI with query `{code, state}`.
pub async fn authorize_session(
    State(state): State<AppState>,
    axum::extract::Path(session_id): axum::extract::Path<Uuid>,
    headers: axum::http::HeaderMap,
    axum::Form(form): axum::Form<AuthorizeForm>,
) -> Result<Response, ServerError> {
    // The approving user comes from the browser session cookie (vendor
    // sessions.py:261-305 uses get_human_user). No cookie -> 401.
    let auth = crate::auth::middleware::authenticate_cookie(&state, &headers).await?;

    let session = state
        .stores
        .sessions
        .get_session(session_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("session not found".into()))?;

    let redirect_uri = session
        .data
        .get("redirect_uri")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ServerError::Internal("session missing redirect_uri".into()))?;

    let stored_state = session
        .data
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if form.action == "deny" {
        let deny_url = format!("{redirect_uri}?error=access_denied&state={stored_state}");
        return Ok(Redirect::to(&deny_url).into_response());
    }

    // Bind the user to the session (vendor sessions.py:297 sets user_id
    // atomically with code_hash). This is what lets exchange succeed.
    let version = state.stores.credentials.get_version(auth.user_id).await?;
    state
        .stores
        .sessions
        .set_user_id(session_id, auth.user_id, version)
        .await?;

    // Mint a session_code JWT with 60 s expiry (vendor sessions.py:287).
    let code = tokens::create_session_code(session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("failed to create session code: {e}")))?;

    let code_hash = sha256_hex(&code);
    state
        .stores
        .sessions
        .set_code_hash(session_id, &code_hash)
        .await?;

    let callback_url = format!("{redirect_uri}?code={code}&state={stored_state}");

    Ok(Redirect::to(&callback_url).into_response())
}

/// `POST /api/v1/auths/sessions/exchange` — exchange the `session_code` for
/// session credentials.
///
/// Vendor: `routers/sessions.py:136-173`. Single-use code guard: the code
/// hash is atomically consumed (vendor `:162-172`).
pub async fn exchange_session(
    State(state): State<AppState>,
    Json(form): Json<ExchangeForm>,
) -> Result<Json<SessionCredentialsResponse>, ServerError> {
    // Decode the session_code JWT to get the sid.
    let code_claims = tokens::decode_session_code(&form.code, &state.jwt_secret)
        .map_err(|_| ServerError::Unauthorized("Invalid or expired login code.".into()))?;

    let code_session_id: Uuid = code_claims
        .sid
        .parse()
        .map_err(|_| ServerError::Unauthorized("Invalid or expired login code.".into()))?;

    if code_session_id != form.session_id {
        return Err(ServerError::Unauthorized(
            "Invalid or expired login code.".into(),
        ));
    }

    // Verify the code_verifier against the stored code_challenge (vendor :153).
    let challenge_recomputed = base64url_nopad_sha256(&form.code_verifier);

    let code_hash = sha256_hex(&form.code);

    // Atomically consume the code (single-use guard, vendor :162-172).
    let session = state
        .stores
        .sessions
        .consume_code(form.session_id, &code_hash)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Login code has already been consumed.".into()))?;

    // Verify redirect_uri matches (vendor :152).
    let stored_redirect = session
        .data
        .get("redirect_uri")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if stored_redirect != form.redirect_uri {
        return Err(ServerError::Unauthorized(
            "Invalid or expired login code.".into(),
        ));
    }

    // Verify code_challenge vs verifier (vendor :153, challenge() at :86-87).
    let stored_challenge = session
        .data
        .get("code_challenge")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if stored_challenge != challenge_recomputed {
        return Err(ServerError::Unauthorized(
            "Invalid or expired login code.".into(),
        ));
    }

    // authorize bound the approving user (vendor sessions.py:297); exchange
    // requires it.
    let user_id = session.user_id.ok_or_else(|| {
        ServerError::Unauthorized("Session not yet associated with a user.".into())
    })?;

    // Issue tokens.
    let access_token = tokens::create_access_token(form.session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;
    let refresh_token = tokens::create_refresh_token(form.session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;

    let token_hash = sha256_hex(&access_token);
    let refresh_hash = sha256_hex(&refresh_token);

    let now = Utc::now();
    let access_expires = (now + Duration::seconds(tokens::access_token_max_age())).timestamp();
    // Activated session lives session_max_age (90d), not the request's 600s
    // pending window — matches browser sessions + refresh (vendor start_session).
    let session_expires = now + Duration::seconds(tokens::SESSION_MAX_AGE_SECONDS);

    state
        .stores
        .sessions
        .activate_session(
            form.session_id,
            user_id,
            &token_hash,
            &refresh_hash,
            session_expires,
        )
        .await?;

    Ok(Json(SessionCredentialsResponse {
        session_id: form.session_id.to_string(),
        token: access_token,
        token_type: "Bearer".to_string(),
        expires_at: access_expires,
        refresh_token,
        refresh_expires_at: session_expires.timestamp(),
    }))
}

/// `POST /api/v1/auths/sessions/refresh` — rotate session tokens.
///
/// Vendor: `routers/sessions.py:176-179`; `utils/sessions.py:246-289`.
/// Every successful call rotates the refresh token. A replayed consumed
/// token fails the old-hash match and returns 401; the vendor's
/// `request_id` retry/replay-revocation path lands with S5 (the port
/// already carries `request_hash`).
pub async fn refresh_session(
    State(state): State<AppState>,
    Json(form): Json<RefreshForm>,
) -> Result<Json<SessionCredentialsResponse>, ServerError> {
    // Decode the refresh token (ignore expiry to check typ/sid).
    let claims = tokens::decode_token_ignore_expiry(&form.refresh_token, &state.jwt_secret)
        .map_err(|_| ServerError::Unauthorized("Invalid refresh token.".into()))?;

    if claims.token_type != "refresh" {
        return Err(ServerError::Unauthorized("Invalid refresh token.".into()));
    }

    let session_id: Uuid = claims
        .sid
        .parse()
        .map_err(|_| ServerError::Unauthorized("Invalid refresh token.".into()))?;

    let old_refresh_hash = sha256_hex(&form.refresh_token);

    // Issue new tokens.
    let new_access = tokens::create_access_token(session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;
    let new_refresh = tokens::create_refresh_token(session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;

    let new_token_hash = sha256_hex(&new_access);
    let new_refresh_hash = sha256_hex(&new_refresh);

    let request_hash = form.request_id.map(|rid| sha256_hex(&rid.to_string()));

    let updated = state
        .stores
        .sessions
        .rotate_tokens(
            session_id,
            &old_refresh_hash,
            &new_token_hash,
            &new_refresh_hash,
            Utc::now() + Duration::seconds(tokens::SESSION_MAX_AGE_SECONDS),
            request_hash.as_deref(),
        )
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Invalid refresh token. Sign in again.".into()))?;

    let access_expires =
        (Utc::now() + Duration::seconds(tokens::access_token_max_age())).timestamp();

    Ok(Json(SessionCredentialsResponse {
        session_id: session_id.to_string(),
        token: new_access,
        token_type: "Bearer".to_string(),
        expires_at: access_expires,
        refresh_token: new_refresh,
        refresh_expires_at: updated.expires_at.timestamp(),
    }))
}

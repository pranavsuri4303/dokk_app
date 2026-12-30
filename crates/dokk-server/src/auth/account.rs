//! Account endpoints: signup, signin, profile, password change.
//!
//! Vendor reference: `routers/auths.py` (`signup_handler` :927-982, signup
//! :986-1038, signin :781-921); response shape `models/auths.py:88-110`.
//! First user becomes admin and signup auto-disables (insert-then-count,
//! TOCTOU-safe per vendor :944-965).

use axum::extract::State;
use axum::http::header::SET_COOKIE;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::{AuthUser, SESSION_COOKIE};
use crate::auth::passwords;
use crate::auth::sessions_types::sha256_hex;
use crate::auth::tokens;
use crate::error::ServerError;
use crate::store::{SessionRecord, UserRecord};

/// `POST /api/v1/auths/signup` body. Vendor `SignupForm` (models/auths.py:205).
#[derive(Debug, Deserialize)]
pub struct SignupForm {
    /// Account email (lowercased server-side).
    pub email: String,
    /// Display name.
    pub name: String,
    /// Plaintext password (hashed with argon2id before storage).
    pub password: String,
}

/// `POST /api/v1/auths/signin` body. Vendor `SigninForm` (models/auths.py:181).
#[derive(Debug, Deserialize)]
pub struct SigninForm {
    /// Account email.
    pub email: String,
    /// Plaintext password.
    pub password: String,
}

/// `POST /api/v1/auths/password/change` body.
#[derive(Debug, Deserialize)]
pub struct PasswordChangeForm {
    /// Current password (verified before change).
    pub current: String,
    /// New password.
    pub new: String,
}

/// Signup/signin response: bearer token + profile.
/// Vendor `BearerSessionUserResponse` (models/auths.py:108) + Dokk `refresh_token`.
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    /// Bearer access JWT.
    pub token: String,
    /// Always `"Bearer"`.
    pub token_type: String,
    /// Refresh JWT (Dokk-native; vendor sets it as a cookie instead).
    pub refresh_token: String,
    /// Access-token expiry, absolute Unix seconds.
    pub expires_at: i64,
    /// User id.
    pub id: String,
    /// User email.
    pub email: String,
    /// Display name.
    pub name: String,
    /// Role: admin / user / pending.
    pub role: String,
    /// Profile image URL.
    pub profile_image_url: Option<String>,
}

/// `GET /api/v1/auths/me` response. Vendor `UserProfileImageResponse`.
#[derive(Debug, Serialize)]
pub struct ProfileResponse {
    /// User id.
    pub id: String,
    /// User email.
    pub email: String,
    /// Display name.
    pub name: String,
    /// Role.
    pub role: String,
    /// Profile image URL.
    pub profile_image_url: Option<String>,
}

impl From<UserRecord> for ProfileResponse {
    fn from(u: UserRecord) -> Self {
        Self {
            id: u.id.to_string(),
            email: u.email,
            name: u.name,
            role: u.role,
            profile_image_url: u.profile_image_url,
        }
    }
}

/// `POST /api/v1/auths/signup` — register a user; first user becomes admin.
pub async fn signup(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(form): Json<SignupForm>,
) -> Result<Response, ServerError> {
    let email = form.email.trim().to_lowercase();
    let has_users = state.stores.users.count_users().await? > 0;
    if has_users
        && !state
            .signup_enabled
            .load(std::sync::atomic::Ordering::SeqCst)
    {
        return Err(ServerError::Forbidden("Signup is disabled.".into()));
    }
    if !valid_email(&email) {
        return Err(ServerError::InvalidRequest("Invalid email format.".into()));
    }
    if form.name.trim().is_empty() {
        return Err(ServerError::InvalidRequest("Name is required.".into()));
    }
    if form.password.chars().count() < 8 {
        return Err(ServerError::InvalidRequest(
            "Password must be at least 8 characters.".into(),
        ));
    }
    if state
        .stores
        .users
        .get_user_by_email(&email)
        .await?
        .is_some()
    {
        return Err(ServerError::Conflict("Email already registered.".into()));
    }

    let hash = passwords::hash_password(&form.password)
        .map_err(|_| ServerError::Internal("password hashing failed".into()))?;

    let mut user = UserRecord {
        id: Uuid::now_v7(),
        email: email.clone(),
        name: form.name.trim().to_string(),
        role: state.default_user_role.clone(),
        profile_image_url: None,
    };
    user = state.stores.users.create_user(user).await?;
    let version = state
        .stores
        .credentials
        .upsert_credential(user.id, &hash)
        .await?;

    // Insert-then-count: only the single first user becomes admin (vendor :962).
    if state.stores.users.count_users().await? == 1 {
        state
            .stores
            .users
            .update_user_role(user.id, "admin")
            .await?;
        user.role = "admin".to_string();
        state
            .signup_enabled
            .store(false, std::sync::atomic::Ordering::SeqCst);
        // Persist the gate (configs lane) so restarts keep signup disabled.
        state.stores.configs.set_signup_enabled(false).await?;
    }

    let (access, refresh, _sid) = issue_browser_session(&state, &user, version).await?;
    Ok(auth_response(user, &access, refresh, is_https(&headers)))
}

/// `POST /api/v1/auths/signin` — verify password, issue tokens + cookie.
pub async fn signin(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(form): Json<SigninForm>,
) -> Result<Response, ServerError> {
    let email = form.email.trim().to_lowercase();
    let user = state.stores.users.get_user_by_email(&email).await?;
    let Some(user) = user else {
        // CWE-208: equalize timing for unknown emails (vendor models/auths.py:378).
        passwords::dummy_verify();
        return Err(ServerError::Unauthorized(
            "Invalid email or password.".into(),
        ));
    };
    let cred = state
        .stores
        .credentials
        .get_credential(user.id)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Invalid email or password.".into()))?;
    if !passwords::verify_password(&form.password, &cred.password_hash) {
        return Err(ServerError::Unauthorized(
            "Invalid email or password.".into(),
        ));
    }

    let (access, refresh, _sid) = issue_browser_session(&state, &user, cred.version).await?;
    Ok(auth_response(user, &access, refresh, is_https(&headers)))
}

/// `GET /api/v1/auths/me` — authenticated profile.
pub async fn me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<ProfileResponse>, ServerError> {
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;
    Ok(Json(user.into()))
}

/// `POST /api/v1/auths/password/change` — verify current, set new hash.
/// Upsert bumps `credential.version`, invalidating existing sessions.
pub async fn change_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<PasswordChangeForm>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let cred = state
        .stores
        .credentials
        .get_credential(auth.user_id)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Current password is incorrect.".into()))?;
    if !passwords::verify_password(&form.current, &cred.password_hash) {
        return Err(ServerError::Unauthorized(
            "Current password is incorrect.".into(),
        ));
    }
    if form.new.chars().count() < 8 {
        return Err(ServerError::InvalidRequest(
            "Password must be at least 8 characters.".into(),
        ));
    }
    let hash = passwords::hash_password(&form.new)
        .map_err(|_| ServerError::Internal("password hashing failed".into()))?;
    state
        .stores
        .credentials
        .upsert_credential(auth.user_id, &hash)
        .await?;
    Ok(Json(serde_json::json!({ "status": "ok" })))
}

/// Create a browser session row + access/refresh JWTs for a user.
async fn issue_browser_session(
    state: &AppState,
    user: &UserRecord,
    credential_version: i32,
) -> Result<(String, String, Uuid), ServerError> {
    let session_id = Uuid::now_v7();
    let access = tokens::create_access_token(session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;
    let refresh = tokens::create_refresh_token(session_id, &state.jwt_secret)
        .map_err(|e| ServerError::Internal(format!("token creation failed: {e}")))?;
    let now = Utc::now();
    let record = SessionRecord {
        id: session_id,
        user_id: Some(user.id),
        token_hash: Some(sha256_hex(&access)),
        refresh_token_hash: Some(sha256_hex(&refresh)),
        data: serde_json::json!({
            "credential_version": credential_version,
            "browser": true,
            "name": "Browser",
        }),
        expires_at: now + Duration::seconds(tokens::SESSION_MAX_AGE_SECONDS),
        idle_timeout_sec: None,
        created_at: now,
    };
    state.stores.sessions.create_session(record).await?;
    Ok((access, refresh, session_id))
}

/// Build the signup/signin HTTP response with the session cookie.
fn auth_response(user: UserRecord, access: &str, refresh: String, secure: bool) -> Response {
    let expires_at = (Utc::now() + Duration::seconds(tokens::access_token_max_age())).timestamp();
    let body = AuthResponse {
        token: access.to_string(),
        token_type: "Bearer".to_string(),
        refresh_token: refresh,
        expires_at,
        id: user.id.to_string(),
        email: user.email,
        name: user.name,
        role: user.role,
        profile_image_url: user.profile_image_url,
    };
    let secure_flag = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "{SESSION_COOKIE}={access}; HttpOnly; Path=/; SameSite=Lax; Max-Age={}{secure_flag}",
        tokens::access_token_max_age()
    );
    let mut resp = Json(body).into_response();
    if let Ok(val) = cookie.parse() {
        resp.headers_mut().insert(SET_COOKIE, val);
    }
    resp
}

/// A request is HTTPS when Caddy terminates TLS and sets `x-forwarded-proto`.
/// Plain-http local dev has no such header, so the cookie stays non-`Secure`.
fn is_https(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
        == Some("https")
}

/// Conservative email check mirroring vendor `validate_email_format`
/// (utils/misc.py:1028): one `@`, no whitespace, dotted domain or localhost.
fn valid_email(email: &str) -> bool {
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    domain == "localhost"
        || (domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains(".."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_validation() {
        assert!(valid_email("a@test.local"));
        assert!(valid_email("user@example.com"));
        assert!(valid_email("admin@localhost"));
        assert!(!valid_email("no-at-sign"));
        assert!(!valid_email("a@@b.com"));
        assert!(!valid_email("a@b"));
        assert!(!valid_email("a b@c.com"));
        assert!(!valid_email("@b.com"));
        assert!(!valid_email("a@.com"));
        assert!(!valid_email("a@b..com"));
    }
}

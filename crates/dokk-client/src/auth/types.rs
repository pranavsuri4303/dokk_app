use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::DokkClientError;

/// Default access-token lifetime (15 minutes; vendor `ACCESS_TOKEN_MAX_AGE`).
pub const DEFAULT_SESSION_LIFETIME_MS: i64 = 15 * 60 * 1000;
/// Access tokens are refreshed this far ahead of expiry.
pub const REFRESH_LEAD_MS: i64 = 60 * 1000;

/// Human-readable name sent in the session request (`name` is 1-100 chars).
pub const SESSION_REQUEST_NAME: &str = "Dokk";
/// Minimum length of the PKCE `state` parameter.
pub const STATE_MIN_LEN: usize = 32;
/// Maximum length of the PKCE `state` parameter.
pub const STATE_MAX_LEN: usize = 256;
/// Exact length of the S256 `code_challenge` (base64url, no padding).
pub const CODE_CHALLENGE_LEN: usize = 43;

/// Credential for the Dokk REST API. Only [`Session`](AuthSource::Session) works for socket.io.
#[derive(Clone, PartialEq, Eq)]
pub enum AuthSource {
    /// No credential sent (public probes such as `/health`).
    Anonymous,
    /// An `sk-...` API key: REST-only bearer credential.
    ApiKey(String),
    /// A native-client PKCE session: works on REST and socket.io.
    Session(SessionTokens),
}

/// Redacted `Debug` — secrets never echoed.
impl std::fmt::Debug for AuthSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Anonymous => f.write_str("AuthSource::Anonymous"),
            Self::ApiKey(_) => f.write_str("AuthSource::ApiKey(sk-***)"),
            Self::Session(_) => f.write_str("AuthSource::Session(<redacted>)"),
        }
    }
}

impl AuthSource {
    /// Secret-free description for `dokk status` / logs.
    #[must_use]
    pub fn describe(&self) -> &'static str {
        match self {
            Self::Anonymous => "none",
            Self::ApiKey(_) => "api-key",
            Self::Session(_) => "session",
        }
    }

    /// Whether this credential may be used for REST calls at all.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        !matches!(self, Self::Anonymous)
    }

    /// The native-client session, if this credential is one.
    #[must_use]
    pub fn session_tokens(&self) -> Option<&SessionTokens> {
        match self {
            Self::Session(tokens) => Some(tokens),
            Self::ApiKey(_) | Self::Anonymous => None,
        }
    }

    /// PKCE auth-session row id (not the socket.io `sid`).
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError::NotConfigured`] when no PKCE session is present.
    pub fn session_id(&self) -> Result<&str, DokkClientError> {
        match self {
            Self::Session(tokens) if !tokens.session_id.is_empty() => Ok(&tokens.session_id),
            _ => Err(DokkClientError::NotConfigured(
                "PKCE session required — run dokk login".into(),
            )),
        }
    }
}

/// PKCE session tokens from vendor `credentials()`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTokens {
    /// Auth-session row id (NOT the socket.io `sid`).
    #[serde(default)]
    pub session_id: String,
    /// Bearer access token (vendor `token`).
    pub access_token: String,
    /// Refresh token, when issued.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Access-token expiry in Unix **milliseconds**.
    pub expires_at_unix_ms: i64,
    /// Refresh-token expiry in Unix **milliseconds** (`0` = unknown).
    #[serde(default)]
    pub refresh_expires_at_unix_ms: i64,
}

/// Redacted `Debug` — token material never echoed.
impl std::fmt::Debug for SessionTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTokens")
            .field("session_id", &"<redacted>")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field(
                "refresh_expires_at_unix_ms",
                &self.refresh_expires_at_unix_ms,
            )
            .finish()
    }
}

impl SessionTokens {
    /// Whether the access token is missing, expiring within [`REFRESH_LEAD_MS`],
    /// or expired at `now_ms`.
    #[must_use]
    pub fn refresh_due(&self, now_ms: i64) -> bool {
        self.expires_at_unix_ms - now_ms <= REFRESH_LEAD_MS
    }
}

/// Convert vendor Unix **seconds** (`credentials().expires_at`) to Unix
/// milliseconds explicitly. No magnitude heuristic is applied.
#[must_use]
pub fn unix_seconds_to_ms(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

/// Wire shape accepted by `POST /api/v1/auths/sessions/requests` (`extra=forbid`).
#[derive(Debug, Clone, Serialize)]
pub struct SessionRequestPayload {
    /// Human-readable client/device name (1-100 characters).
    pub name: String,
    /// Loopback callback URL, `http://127.0.0.1:{port}/callback`.
    pub redirect_uri: String,
    /// CSRF state (32-256 chars `[A-Za-z0-9_-]`).
    pub state: String,
    /// Base64url (no padding) S256 hash of the code verifier (exactly 43).
    pub code_challenge: String,
}

/// Response of `POST /api/v1/auths/sessions/requests`.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequestResponse {
    /// Server-assigned id of the pending session request.
    pub session_id: String,
}

/// Wire credentials returned by exchange and refresh.
#[derive(Clone, Deserialize)]
pub(crate) struct RawCredentials {
    #[serde(default)]
    pub(crate) session_id: Option<String>,
    /// Vendor spells the access token `token`.
    #[serde(rename = "token")]
    pub(crate) access_token: String,
    #[serde(rename = "token_type", default)]
    _token_type: Option<String>,
    /// Unix **seconds** (vendor `int(time.time()) + ACCESS_TOKEN_MAX_AGE`).
    pub(crate) expires_at: i64,
    #[serde(default)]
    pub(crate) refresh_token: Option<String>,
    /// Unix **seconds**.
    #[serde(default)]
    pub(crate) refresh_expires_at: Option<i64>,
}

impl std::fmt::Debug for RawCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawCredentials")
            .field(
                "session_id",
                &self.session_id.as_ref().map(|_| "<redacted>"),
            )
            .field("access_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("refresh_expires_at", &self.refresh_expires_at)
            .finish_non_exhaustive()
    }
}

impl RawCredentials {
    pub(crate) fn into_tokens(
        self,
        prior: Option<&SessionTokens>,
        fallback_session_id: Option<&str>,
    ) -> SessionTokens {
        let session_id = self
            .session_id
            .or_else(|| prior.map(|p| p.session_id.clone()))
            .or_else(|| fallback_session_id.map(str::to_string))
            .unwrap_or_default();
        let refresh_token = self
            .refresh_token
            .or_else(|| prior.and_then(|p| p.refresh_token.clone()));
        let refresh_expires_at_unix_ms = self
            .refresh_expires_at
            .map(unix_seconds_to_ms)
            .or_else(|| prior.map(|p| p.refresh_expires_at_unix_ms))
            .unwrap_or(0);
        SessionTokens {
            session_id,
            access_token: self.access_token,
            refresh_token,
            expires_at_unix_ms: unix_seconds_to_ms(self.expires_at),
            refresh_expires_at_unix_ms,
        }
    }
}

/// Wire response of `POST /api/v1/auths/signin` (owned-server account sign-in).
///
/// Vendor `BearerSessionUserResponse` (`models/auths.py:108-109`) carries the
/// bearer token plus the `UserProfileImageResponse` subset; Dokk adds
/// `refresh_token` (and, on the live server, `refresh_expires_at`) to the body,
/// so both are optional on the wire.
#[derive(Deserialize)]
pub(crate) struct AuthResponse {
    /// Bearer access token (vendor `token`).
    #[serde(rename = "token")]
    pub(crate) access_token: String,
    /// Always `Bearer`; ignored beyond the wire shape.
    #[serde(rename = "token_type", default)]
    _token_type: Option<String>,
    #[serde(default)]
    pub(crate) refresh_token: Option<String>,
    /// Access-token expiry, Unix **seconds**.
    pub(crate) expires_at: i64,
    /// Refresh-token expiry, Unix **seconds** (`None` when the server omits it).
    #[serde(default)]
    pub(crate) refresh_expires_at: Option<i64>,
    #[serde(default)]
    pub(crate) id: Option<String>,
    #[serde(default)]
    pub(crate) email: Option<String>,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) role: Option<String>,
    #[serde(default)]
    pub(crate) profile_image_url: Option<String>,
}

// Redacted like RawCredentials: token material never echoes (R9).
impl std::fmt::Debug for AuthResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthResponse")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at", &self.expires_at)
            .field("refresh_expires_at", &self.refresh_expires_at)
            .field("id", &self.id)
            .field("email", &self.email)
            .field("name", &self.name)
            .field("role", &self.role)
            .field("profile_image_url", &self.profile_image_url)
            .finish_non_exhaustive()
    }
}

impl AuthResponse {
    /// Split the wire payload into session tokens + profile, converting the
    /// vendor Unix-seconds expiries to the client's Unix **milliseconds**.
    pub(crate) fn into_outcome(self) -> SignInOutcome {
        SignInOutcome {
            tokens: SessionTokens {
                // Account sign-in has no PKCE auth-session row id.
                session_id: String::new(),
                access_token: self.access_token,
                refresh_token: self.refresh_token,
                expires_at_unix_ms: unix_seconds_to_ms(self.expires_at),
                refresh_expires_at_unix_ms: self.refresh_expires_at.map_or(0, unix_seconds_to_ms),
            },
            profile: SignInProfile {
                id: self.id.unwrap_or_default(),
                email: self.email.unwrap_or_default(),
                name: self.name.unwrap_or_default(),
                role: self.role.unwrap_or_default(),
                profile_image_url: self.profile_image_url,
            },
        }
    }
}

/// Profile of the authenticated user (never tokens — R9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInProfile {
    /// User id.
    pub id: String,
    /// Email address.
    pub email: String,
    /// Display name.
    pub name: String,
    /// Role (`admin` | `user` | `pending`).
    pub role: String,
    /// Profile image URL, when set.
    pub profile_image_url: Option<String>,
}

/// Session + profile issued by `POST /api/v1/auths/signin`.
#[derive(Clone)]
pub struct SignInOutcome {
    /// Session tokens (access + refresh), ready to adopt.
    pub tokens: SessionTokens,
    /// The authenticated user's profile.
    pub profile: SignInProfile,
}

// Redacted: `SessionTokens` hides token material, the profile is secret-free.
impl std::fmt::Debug for SignInOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignInOutcome")
            .field("tokens", &self.tokens)
            .field("profile", &self.profile)
            .finish()
    }
}

/// Current wall clock in Unix milliseconds (0 before 1970, which cannot happen).
#[must_use]
pub fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis()
        .try_into()
        .unwrap_or(i64::MAX)
}

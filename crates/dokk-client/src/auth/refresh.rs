use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant};

use sha2::Digest as _;
use sha2::Sha256;

use crate::error::DokkClientError;
use crate::transport::Transport;

use super::endpoints::refresh_session_with;
use super::types::{now_unix_ms, SessionTokens};

#[derive(Debug, Clone)]
struct RefreshSlot {
    key: String,
    tokens: SessionTokens,
    cached_at: Instant,
}

async fn ensure_fresh_locked(
    slot: &mut Option<RefreshSlot>,
    key: &str,
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, DokkClientError> {
    let now = now_unix_ms();
    if !tokens.refresh_due(now) {
        return Ok(tokens.clone());
    }
    if let Some(last) = slot.as_ref() {
        if last.key == key && !last.tokens.refresh_due(now) {
            return Ok(last.tokens.clone());
        }
    }
    match &tokens.refresh_token {
        Some(_) => {
            let fresh = refresh_session_with(transport, tokens).await?;
            *slot = Some(RefreshSlot {
                key: key.to_string(),
                tokens: fresh.clone(),
                cached_at: Instant::now(),
            });
            Ok(fresh)
        }
        None if tokens.expires_at_unix_ms > now => Ok(tokens.clone()),
        None => Err(DokkClientError::Auth(
            "session expired and no refresh token was issued".into(),
        )),
    }
}

fn session_refresh_key(tokens: &SessionTokens) -> String {
    if !tokens.session_id.is_empty() {
        return tokens.session_id.clone();
    }
    let mut hasher = Sha256::new();
    hasher.update(
        tokens
            .refresh_token
            .as_deref()
            .unwrap_or_default()
            .as_bytes(),
    );
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

const REFRESH_GATE_TTL: Duration = Duration::from_secs(60 * 60);
const MAX_REFRESH_GATES: usize = 64;

struct RefreshGateState {
    cached: Option<RefreshSlot>,
    created_at: Instant,
}

impl RefreshGateState {
    fn new() -> Self {
        Self {
            cached: None,
            created_at: Instant::now(),
        }
    }
}

type RefreshGate = Arc<tokio::sync::Mutex<RefreshGateState>>;

static REFRESH_GATES: OnceLock<StdMutex<HashMap<String, RefreshGate>>> = OnceLock::new();

fn prune_refresh_gates(gates: &mut HashMap<String, RefreshGate>) {
    let now = Instant::now();
    let mut stale = Vec::new();
    for (key, gate) in gates.iter() {
        if let Ok(state) = gate.try_lock() {
            let expired = match &state.cached {
                Some(slot) => now.duration_since(slot.cached_at) >= REFRESH_GATE_TTL,
                None => now.duration_since(state.created_at) >= REFRESH_GATE_TTL,
            };
            if expired {
                stale.push(key.clone());
            }
        }
    }
    for key in stale {
        gates.remove(&key);
    }
    while gates.len() >= MAX_REFRESH_GATES {
        let victim = {
            let mut candidates: Vec<(String, Instant)> = Vec::new();
            for (key, gate) in gates.iter() {
                if let Ok(state) = gate.try_lock() {
                    let stamp = state
                        .cached
                        .as_ref()
                        .map_or(state.created_at, |slot| slot.cached_at);
                    candidates.push((key.clone(), stamp));
                }
            }
            candidates
                .into_iter()
                .min_by_key(|(_, stamp)| *stamp)
                .map(|(key, _)| key)
        };
        let Some(victim) = victim else {
            break;
        };
        gates.remove(&victim);
    }
}

fn refresh_gate_for(key: &str) -> RefreshGate {
    let gates = REFRESH_GATES.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut guard = gates.lock().expect("refresh gate map lock");
    prune_refresh_gates(&mut guard);
    if let Some(gate) = guard.get(key) {
        return Arc::clone(gate);
    }
    let gate = Arc::new(tokio::sync::Mutex::new(RefreshGateState::new()));
    guard.insert(key.to_string(), Arc::clone(&gate));
    gate
}

/// Return stored session tokens if still valid, otherwise refresh. Native-only.
///
/// # Errors
///
/// Returns [`DokkClientError::Auth`] when expired without refresh token.
#[cfg(not(target_arch = "wasm32"))]
pub async fn ensure_fresh_session(
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, DokkClientError> {
    if !tokens.refresh_due(now_unix_ms()) {
        return Ok(tokens.clone());
    }
    let key = session_refresh_key(tokens);
    let gate = refresh_gate_for(&key);
    let mut state = gate.lock().await;
    ensure_fresh_locked(&mut state.cached, &key, transport, tokens).await
}

/// Reusable single-flight refresh helper for long-lived sessions. Native-only.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct SessionRefresher {
    slot: tokio::sync::Mutex<Option<RefreshSlot>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SessionRefresher {
    /// New empty refresher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ensure `tokens` are fresh, refreshing at most once across concurrent callers.
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError::Auth`] when expired without refresh token.
    pub async fn ensure_fresh(
        &self,
        transport: &dyn Transport,
        tokens: &SessionTokens,
    ) -> Result<SessionTokens, DokkClientError> {
        let key = session_refresh_key(tokens);
        let mut slot = self.slot.lock().await;
        ensure_fresh_locked(&mut slot, &key, transport, tokens).await
    }
}

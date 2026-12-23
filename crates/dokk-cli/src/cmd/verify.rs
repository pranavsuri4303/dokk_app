//! `dokk verify` — R6 stub; Lane 1.6 owns the live suite
//! (pack: `docs/agents/live-verify.md`).

/// Placeholder for the Lane 1.6 live-verification surface.
///
/// # Errors
///
/// Always: not implemented yet; the error names the owner.
// Async signature is the command seam (main.rs awaits it); health.rs pattern.
#[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
pub async fn run(
    _server: &str,
    _dir: &std::path::Path,
    _creds: &crate::config::Credentials,
    _env_api_key: Option<&str>,
) -> anyhow::Result<()> {
    anyhow::bail!(
        "verify is not implemented yet — owned by Lane 1.6 (live verification): \
         PKCE refresh + models/chats/ask SSE + socket round-trip vs rocket-server"
    )
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn stub_names_lane_1_6_as_owner() {
        let dir = std::path::Path::new("/nonexistent");
        let creds = crate::config::Credentials::default();
        let err = super::run("https://example.invalid", dir, &creds, None)
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("verify"), "{msg}");
        assert!(msg.contains("1.6"), "{msg}");
    }
}

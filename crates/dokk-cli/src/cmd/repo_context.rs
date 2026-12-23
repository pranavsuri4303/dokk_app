//! `dokk repo-context` — R6 stub until Phase 3 (SPEC M4: CLI parity).
//!
//! The real command is a gix-backed compact repo summary for prompt
//! injection, owned by the Phase 3 `rust-core` lane via `dokk-local`
//! (plan §5.3). The stub is sync, reads no state, and issues no request;
//! the owning lane replaces it with the real surface.

/// Placeholder for the Phase 3 repo-context surface.
///
/// # Errors
///
/// Always: the command is not implemented yet; the error names the owner.
pub fn run() -> anyhow::Result<()> {
    anyhow::bail!(
        "repo-context is not implemented yet — owned by the Phase 3 rust-core lane (M4): \
         gix-backed compact repo summary via dokk-local"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn stub_names_phase_3_as_owner() {
        let err = super::run().unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("repo-context"), "{msg}");
        assert!(msg.contains("Phase 3"), "{msg}");
    }
}

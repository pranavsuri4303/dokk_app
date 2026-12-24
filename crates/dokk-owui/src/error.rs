//! Error taxonomy + body scrubbing — extracted to `dokk-domain` (S1); API unchanged.
pub use dokk_domain::error::{body_snippet, scrub_secrets, OwuiError, BODY_SNIPPET_BYTES};

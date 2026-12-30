//! Error taxonomy + body scrubbing — extracted to `dokk-domain` (S1); API unchanged.
pub use dokk_domain::error::{body_snippet, scrub_secrets, DokkClientError, BODY_SNIPPET_BYTES};

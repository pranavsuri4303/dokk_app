//! Mock transport — canned responses for offline testing (audit A20).

mod guard;
mod routing;
mod transport;

pub use guard::AuthKind;
pub use routing::CannedResponse;
pub use transport::{BodyKind, MockTransport, RecordedCall};

#[cfg(test)]
mod tests;

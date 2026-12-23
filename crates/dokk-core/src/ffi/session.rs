//! Session machinery: store seam, REST+socket refresh loop (rule 2).
//! State lives in a side table keyed by the controller's address (R2).

mod inner;
mod state;
mod store;

pub(crate) use state::{session_state, LoginSlot, SessionState, Subscription};
#[cfg(test)]
pub(crate) use store::{session_from_blob, session_to_blob};
pub(crate) use store::{
    LOGIN_APPROVED, LOGIN_FAILED, LOGIN_NOT_STARTED, LOGIN_PENDING, REFRESH_TICK,
};

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreatePinRequest {
    pub resource_type: String,
    pub resource_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct DeletePinPath {
    pub resource_type: String,
    pub resource_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct PinResponse {
    pub resource_type: String,
    pub resource_id: Uuid,
    pub pinned_at: String,
}

impl From<crate::store::PinRecord> for PinResponse {
    fn from(r: crate::store::PinRecord) -> Self {
        Self {
            resource_type: r.resource_type,
            resource_id: r.resource_id,
            pinned_at: r.pinned_at.to_rfc3339(),
        }
    }
}

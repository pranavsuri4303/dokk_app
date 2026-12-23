//! Models domain: `GET /api/v1/models` and `GET /api/v1/models/model?id=<id>`.

mod client;
mod types;

pub use client::ModelsResource;
#[allow(unused_imports)]
pub use types::{
    ModelInfo, OwuiAccessGrant, OwuiModel, OwuiModelDetail, OwuiModelUser, MODELS_PATH,
    MODEL_DETAIL_PATH,
};

#[cfg(test)]
mod tests;

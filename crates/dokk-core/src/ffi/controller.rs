//! The `DokkController` object and the shared runtime/dispatch machinery.
//!
//! Domain lanes add their exported methods in their own `ffi/<domain>.rs`
//! file (see the pattern in [`super`]); this file owns only the object, its
//! constructors, and the `dispatch` seam every async method routes through.

use std::future::Future;
use std::sync::Arc;

use dokk_client::{AuthSource, DokkClient, DokkClientError, Transport};

use super::DokkError;

/// The service object `SwiftUI` holds (exported to Swift as `DokkController`).
#[derive(uniffi::Object, Debug)]
pub struct DokkController {
    inner: Result<ClientState, DokkError>,
}

#[derive(Debug)]
struct ClientState {
    client: DokkClient,
    runtime: tokio::runtime::Handle,
}

/// One process-wide tokio runtime for all `UniFFI` traffic.
///
/// `UniFFI` async methods are polled from foreign (Swift) threads that have no
/// tokio context, so reqwest needs a reactor we own. A *shared, never-dropped*
/// runtime avoids the "cannot drop a runtime in a non-blocking context"
/// panic when Swift releases its `DokkController` from an async thread.
fn shared_runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("dokk-core-io")
            .enable_all()
            .build()
            .expect("dokk-core runtime init")
    })
}

#[uniffi::export]
impl DokkController {
    /// Build a controller for `server_url` with an `sk-...` API key.
    ///
    /// Configuration problems (bad URL, missing key) do not fail here; they
    /// surface as `DokkError::NotConfigured` on the first method call, which
    /// keeps the constructor infallible for Swift.
    #[uniffi::constructor]
    // UniFFI's Swift signature requires owned `String` parameters, so the
    // by-value argument is the contract, not an oversight.
    #[allow(clippy::needless_pass_by_value)]
    #[must_use]
    pub fn new(server_url: String, api_key: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            inner: build_state(&server_url, api_key),
        })
    }
}

impl DokkController {
    /// Test/embedding constructor: inject any [`Transport`] (e.g.
    /// [`dokk_client::MockTransport`]) without `UniFFI`-exporting it.
    ///
    /// # Panics
    ///
    /// If `server_url` cannot be parsed into an `DokkClient` — test callers
    /// must pass a valid URL.
    #[must_use]
    pub fn with_transport(
        server_url: &str,
        transport: Arc<dyn Transport>,
        auth: AuthSource,
    ) -> Self {
        let runtime = shared_runtime().handle().clone();
        let client =
            DokkClient::new(server_url, transport, auth).expect("test client config is valid");
        Self {
            inner: Ok(ClientState { client, runtime }),
        }
    }

    fn state(&self) -> Result<&ClientState, DokkError> {
        self.inner.as_ref().map_err(Clone::clone)
    }

    /// Run a client call on the controller-owned tokio runtime so reqwest
    /// always has a reactor, regardless of which (non-tokio) thread `UniFFI`
    /// polls the async bindings from.
    ///
    /// This is the seam every exported async method routes through (see the
    /// pattern in [`super`]). The closure receives a cloned [`DokkClient`]
    /// and returns a `dokk-client` future; `DokkClientError` is converted to
    /// [`DokkError`] on the way out. Never `block_on` inside this runtime.
    pub(crate) async fn dispatch<T, Fut>(
        &self,
        f: impl FnOnce(DokkClient) -> Fut + Send + 'static,
    ) -> Result<T, DokkError>
    where
        T: Send + 'static,
        Fut: Future<Output = Result<T, DokkClientError>> + Send + 'static,
    {
        let state = self.state()?;
        let client = state.client.clone();
        state
            .runtime
            .spawn(async move { f(client).await.map_err(DokkError::from) })
            .await
            .map_err(|e| {
                tracing::error!(%e, "dokk-core task panicked or was cancelled");
                DokkError::Network
            })?
    }
}

fn build_state(server_url: &str, api_key: Option<String>) -> Result<ClientState, DokkError> {
    let key = api_key
        .filter(|k| !k.is_empty())
        .ok_or(DokkError::NotConfigured)?;
    if server_url.is_empty() {
        return Err(DokkError::NotConfigured);
    }
    let runtime = shared_runtime().handle().clone();
    let transport = Arc::new(dokk_client::transport::HttpTransport::new(server_url)?);
    let client = DokkClient::new(server_url, transport, AuthSource::ApiKey(key))?;
    Ok(ClientState { client, runtime })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unconfigured_controller_errors_without_network() {
        let c = DokkController::new(String::new(), Some("sk-test".into()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt.block_on(c.list_models()).unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
        let err = rt
            .block_on(c.send_message("c".into(), "m".into(), "hi".into()))
            .unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
    }

    #[test]
    fn missing_api_key_is_not_configured() {
        let c = DokkController::new("https://rocket.test".into(), None);
        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(
            rt.block_on(c.list_chats()).unwrap_err(),
            DokkError::NotConfigured
        );
        // empty key counts as missing
        let c = DokkController::new("https://rocket.test".into(), Some(String::new()));
        assert_eq!(
            rt.block_on(c.chat_messages("x".into())).unwrap_err(),
            DokkError::NotConfigured
        );
    }

    #[test]
    fn bad_server_url_is_not_configured() {
        let c = DokkController::new("not a url".into(), Some("sk-x".into()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(
            rt.block_on(c.chat_messages("x".into())).unwrap_err(),
            DokkError::NotConfigured
        );
    }
}

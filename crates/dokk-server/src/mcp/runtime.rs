//! Live MCP fleet runtime: per-server connection tasks, status, reconnect.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::store::McpServerRecord;

use super::client::{
    DefaultTransportFactory, DiscoveredTool, McpError, McpSession, ToolCallOutcome,
    TransportFactory,
};
use super::types::{McpServerState, McpServerStatusView};

const CALL_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct ReconnectConfig {
    pub max_attempts: u32,
    pub base_delay: Duration,
}

impl Default for ReconnectConfig {
    fn default() -> Self {
        Self {
            max_attempts: 10,
            base_delay: Duration::from_millis(500),
        }
    }
}

enum Cmd {
    Call {
        name: String,
        args: Value,
        reply: oneshot::Sender<Result<ToolCallOutcome, McpError>>,
    },
    Shutdown,
}

struct LiveServer {
    name: String,
    fingerprint: String,
    status: RwLock<McpServerStatusView>,
    tools: RwLock<Vec<DiscoveredTool>>,
    cmd_tx: mpsc::UnboundedSender<Cmd>,
}

pub struct McpRuntime {
    clients: Mutex<HashMap<Uuid, Arc<LiveServer>>>,
    factory: Arc<dyn TransportFactory>,
    config: ReconnectConfig,
}

/// Process-global runtime used by the HTTP layer until the integrator moves it
/// into `AppState`.
#[must_use]
pub fn global() -> &'static Arc<McpRuntime> {
    static RUNTIME: OnceLock<Arc<McpRuntime>> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        McpRuntime::new(
            Arc::new(DefaultTransportFactory),
            ReconnectConfig::default(),
        )
    })
}

impl McpRuntime {
    #[must_use]
    pub fn new(factory: Arc<dyn TransportFactory>, config: ReconnectConfig) -> Arc<Self> {
        Arc::new(Self {
            clients: Mutex::new(HashMap::new()),
            factory,
            config,
        })
    }

    pub fn ensure_mounted(&self, record: &McpServerRecord, force: bool) {
        if !record.enabled {
            self.remove(record.id);
            return;
        }
        let fingerprint = fingerprint(record);
        let mut clients = self.clients.lock().unwrap();
        if let Some(live) = clients.get(&record.id) {
            if !force && live.fingerprint == fingerprint {
                return;
            }
            let _ = live.cmd_tx.send(Cmd::Shutdown);
            clients.remove(&record.id);
        }
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let live = Arc::new(LiveServer {
            name: record.name.clone(),
            fingerprint,
            status: RwLock::new(connecting_status(0)),
            tools: RwLock::new(Vec::new()),
            cmd_tx,
        });
        clients.insert(record.id, live.clone());
        drop(clients);
        tokio::spawn(connection_loop(
            record.clone(),
            live,
            Arc::clone(&self.factory),
            self.config.clone(),
            cmd_rx,
        ));
    }

    pub fn remove(&self, id: Uuid) {
        if let Some(live) = self.clients.lock().unwrap().remove(&id) {
            let _ = live.cmd_tx.send(Cmd::Shutdown);
        }
    }

    #[must_use]
    pub fn status(&self, id: Uuid, enabled: bool) -> McpServerStatusView {
        if !enabled {
            return McpServerStatusView::fallback(false);
        }
        self.snapshot_status(id)
            .unwrap_or_else(|| McpServerStatusView::fallback(true))
    }

    #[must_use]
    pub fn snapshot_status(&self, id: Uuid) -> Option<McpServerStatusView> {
        let live = self.clients.lock().unwrap().get(&id).cloned()?;
        let status = live.status.read().unwrap().clone();
        Some(status)
    }

    pub fn tools(&self, id: Uuid) -> Result<Vec<DiscoveredTool>, McpError> {
        let live = self
            .clients
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or(McpError::NotConnected)?;
        if live.status.read().unwrap().state != McpServerState::Connected {
            return Err(McpError::NotConnected);
        }
        let tools = live.tools.read().unwrap().clone();
        Ok(tools)
    }

    pub async fn call_tool(
        &self,
        id: Uuid,
        name: &str,
        args: Value,
    ) -> Result<ToolCallOutcome, McpError> {
        let live = self
            .clients
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or(McpError::NotConnected)?;
        let (tx, rx) = oneshot::channel();
        live.cmd_tx
            .send(Cmd::Call {
                name: name.to_string(),
                args,
                reply: tx,
            })
            .map_err(|_| McpError::NotConnected)?;
        match tokio::time::timeout(CALL_TIMEOUT, rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(McpError::NotConnected),
            Err(_) => Err(McpError::Transport("tool call timed out".into())),
        }
    }

    pub fn list_connected(&self) -> Vec<(Uuid, String, Vec<DiscoveredTool>)> {
        let clients = self.clients.lock().unwrap();
        clients
            .iter()
            .filter(|(_, live)| live.status.read().unwrap().state == McpServerState::Connected)
            .map(|(id, live)| (*id, live.name.clone(), live.tools.read().unwrap().clone()))
            .collect()
    }
}

async fn connection_loop(
    record: McpServerRecord,
    live: Arc<LiveServer>,
    factory: Arc<dyn TransportFactory>,
    config: ReconnectConfig,
    mut cmd_rx: mpsc::UnboundedReceiver<Cmd>,
) {
    let mut failures = 0_u32;
    'outer: loop {
        set_status(&live, connecting_status(failures));
        let transport = match factory.build(&record) {
            Ok(t) => t,
            Err(e) => {
                if !schedule_retry(&live, &config, &mut failures, Some(e.to_string())).await {
                    return;
                }
                continue;
            }
        };
        let mut session = McpSession::new(transport);
        let tools = match connect_and_sync(&mut session).await {
            Ok(tools) => tools,
            Err(e) => {
                let _ = session.close().await;
                if !schedule_retry(&live, &config, &mut failures, Some(e.to_string())).await {
                    return;
                }
                continue;
            }
        };
        failures = 0;
        let tool_count = tools.len();
        *live.tools.write().unwrap() = tools;
        set_status(&live, connected_status(tool_count));
        loop {
            let cmd = cmd_rx.recv().await;
            match cmd {
                None | Some(Cmd::Shutdown) => {
                    let _ = session.close().await;
                    return;
                }
                Some(Cmd::Call { name, args, reply }) => {
                    match session.call_tool(&name, args).await {
                        Ok(outcome) => {
                            let _ = reply.send(Ok(outcome));
                        }
                        Err(e) => {
                            let _ = reply.send(Err(e.clone()));
                            if matches!(e, McpError::Transport(_)) {
                                let _ = session.close().await;
                                if !schedule_retry(
                                    &live,
                                    &config,
                                    &mut failures,
                                    Some(e.to_string()),
                                )
                                .await
                                {
                                    return;
                                }
                                continue 'outer;
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn connect_and_sync(session: &mut McpSession) -> Result<Vec<DiscoveredTool>, McpError> {
    session.initialize().await?;
    session.list_tools().await
}

async fn schedule_retry(
    live: &LiveServer,
    config: &ReconnectConfig,
    failures: &mut u32,
    err: Option<String>,
) -> bool {
    *failures += 1;
    if *failures > config.max_attempts {
        let mut s = McpServerStatusView::state(McpServerState::Failed);
        s.reason = Some("gave-up".into());
        s.last_error = err;
        set_status(live, s);
        return false;
    }
    let delay = reconnect_delay(config, *failures);
    let mut s = McpServerStatusView::state(McpServerState::Reconnecting);
    s.attempt = Some(*failures);
    s.max_attempts = Some(config.max_attempts);
    s.next_retry_at_ms = Some(now_ms() + i64::try_from(delay.as_millis()).unwrap_or(i64::MAX));
    s.last_error = err;
    set_status(live, s);
    tokio::time::sleep(delay).await;
    true
}

fn reconnect_delay(config: &ReconnectConfig, failures: u32) -> Duration {
    let exponent = failures.saturating_sub(1).min(6);
    config
        .base_delay
        .saturating_mul(1_u32 << exponent)
        .min(MAX_RETRY_DELAY)
}

fn connecting_status(failures: u32) -> McpServerStatusView {
    let mut s = McpServerStatusView::state(McpServerState::Connecting);
    s.attempt = Some(failures);
    s
}

fn connected_status(tool_count: usize) -> McpServerStatusView {
    let mut s = McpServerStatusView::state(McpServerState::Connected);
    s.tool_count = Some(u32::try_from(tool_count).unwrap_or(u32::MAX));
    s.connected_at = Some(now_ms());
    s
}

fn set_status(live: &LiveServer, status: McpServerStatusView) {
    *live.status.write().unwrap() = status;
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn fingerprint(record: &McpServerRecord) -> String {
    format!(
        "{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        record.transport,
        record.command,
        record.args,
        record.env,
        record.cwd,
        record.url,
        record.config
    )
}

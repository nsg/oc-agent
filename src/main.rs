use std::{cell::RefCell, collections::HashMap, path::PathBuf};

use acp::Client as _;
use agent_client_protocol as acp;
use clap::Parser;
use serde::Deserialize;
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

#[derive(Deserialize)]
struct Config {
    default: DefaultConfig,
    agents: HashMap<String, AgentConfig>,
}

#[derive(Deserialize)]
struct DefaultConfig {
    agent: String,
}

#[derive(Deserialize)]
struct AgentConfig {
    url: String,
}

#[derive(Deserialize)]
struct BackendResponse {
    response: String,
}

#[derive(Parser)]
struct Args {
    /// Path to agents.toml config file
    #[arg(long, env = "AGENT_CONFIG")]
    config: PathBuf,
}

fn load_config(path: &PathBuf) -> Config {
    let content = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read config {}: {e}", path.display()));
    toml::from_str(&content)
        .unwrap_or_else(|e| panic!("failed to parse config {}: {e}", path.display()))
}

struct Gateway {
    config: Config,
    client: reqwest::Client,
    notify_tx: mpsc::UnboundedSender<(acp::SessionNotification, oneshot::Sender<()>)>,
    next_session_id: RefCell<u64>,
}

impl Gateway {
    fn new(
        config: Config,
        notify_tx: mpsc::UnboundedSender<(acp::SessionNotification, oneshot::Sender<()>)>,
    ) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
            notify_tx,
            next_session_id: RefCell::new(0),
        }
    }

    async fn send_text(&self, session_id: &acp::SessionId, text: &str) -> Result<(), acp::Error> {
        let content = acp::ContentBlock::Text(acp::TextContent::new(text));
        let notification = acp::SessionNotification::new(
            session_id.clone(),
            acp::SessionUpdate::AgentMessageChunk(acp::ContentChunk::new(content)),
        );
        let (tx, rx) = oneshot::channel();
        self.notify_tx
            .send((notification, tx))
            .map_err(|_| acp::Error::internal_error())?;
        rx.await.map_err(|_| acp::Error::internal_error())
    }
}

#[async_trait::async_trait(?Send)]
impl acp::Agent for Gateway {
    async fn initialize(
        &self,
        _args: acp::InitializeRequest,
    ) -> Result<acp::InitializeResponse, acp::Error> {
        Ok(
            acp::InitializeResponse::new(acp::ProtocolVersion::V1).agent_info(
                acp::Implementation::new("oc-agent", env!("CARGO_PKG_VERSION"))
                    .title("OC Agent Gateway"),
            ),
        )
    }

    async fn authenticate(
        &self,
        _args: acp::AuthenticateRequest,
    ) -> Result<acp::AuthenticateResponse, acp::Error> {
        Ok(acp::AuthenticateResponse::default())
    }

    async fn new_session(
        &self,
        _args: acp::NewSessionRequest,
    ) -> Result<acp::NewSessionResponse, acp::Error> {
        let mut id = self.next_session_id.borrow_mut();
        let session_id = id.to_string();
        *id += 1;
        Ok(acp::NewSessionResponse::new(session_id))
    }

    async fn prompt(&self, args: acp::PromptRequest) -> Result<acp::PromptResponse, acp::Error> {
        let message = args
            .prompt
            .iter()
            .filter_map(|block| match block {
                acp::ContentBlock::Text(t) => Some(t.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");

        let agent_name = self.config.default.agent.as_str();
        let agent = match self.config.agents.get(agent_name) {
            Some(a) => a,
            None => {
                let err = format!("default agent '{agent_name}' not found in config");
                eprintln!("{err}");
                self.send_text(&args.session_id, &err).await?;
                return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
            }
        };

        let resp = match self
            .client
            .post(&agent.url)
            .json(&serde_json::json!({ "message": message }))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let err = format!("failed to reach agent {agent_name}: {e}");
                eprintln!("{err}");
                self.send_text(&args.session_id, &err).await?;
                return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
            }
        };

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            let err = format!("agent {agent_name} returned {status}: {body}");
            eprintln!("{err}");
            self.send_text(&args.session_id, &err).await?;
            return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
        }

        let backend_resp: BackendResponse = match resp.json().await {
            Ok(r) => r,
            Err(e) => {
                let err = format!("invalid response from agent {agent_name}: {e}");
                eprintln!("{err}");
                self.send_text(&args.session_id, &err).await?;
                return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
            }
        };

        self.send_text(&args.session_id, &backend_resp.response)
            .await?;

        Ok(acp::PromptResponse::new(acp::StopReason::EndTurn))
    }

    async fn cancel(&self, _args: acp::CancelNotification) -> Result<(), acp::Error> {
        Ok(())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), acp::Error> {
    let args = Args::parse();
    let config = load_config(&args.config);

    eprintln!(
        "oc-agent: loaded {} agent(s), default: {}",
        config.agents.len(),
        config.default.agent
    );
    for (name, agent) in &config.agents {
        eprintln!("  {name} -> {}", agent.url);
    }

    let outgoing = tokio::io::stdout().compat_write();
    let incoming = tokio::io::stdin().compat();

    let local_set = tokio::task::LocalSet::new();
    local_set
        .run_until(async move {
            let (tx, mut rx) =
                mpsc::unbounded_channel::<(acp::SessionNotification, oneshot::Sender<()>)>();

            let gateway = Gateway::new(config, tx);
            let (conn, handle_io) =
                acp::AgentSideConnection::new(gateway, outgoing, incoming, |fut| {
                    tokio::task::spawn_local(fut);
                });

            tokio::task::spawn_local(async move {
                while let Some((notification, done)) = rx.recv().await {
                    if let Err(e) = conn.session_notification(notification).await {
                        eprintln!("notification error: {e}");
                        break;
                    }
                    done.send(()).ok();
                }
            });

            handle_io.await
        })
        .await
}

use std::cell::RefCell;

use acp::Client as _;
use agent_client_protocol as acp;
use clap::Parser;
use serde::Deserialize;
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

#[derive(Deserialize)]
struct BackendResponse {
    response: String,
}

#[derive(Parser)]
struct Args {
    /// Backend agent URL
    #[arg(long, env = "AGENT_BACKEND_URL")]
    backend_url: String,
}

struct Gateway {
    backend_url: String,
    client: reqwest::Client,
    notify_tx: mpsc::UnboundedSender<(acp::SessionNotification, oneshot::Sender<()>)>,
    next_session_id: RefCell<u64>,
}

impl Gateway {
    fn new(
        backend_url: String,
        notify_tx: mpsc::UnboundedSender<(acp::SessionNotification, oneshot::Sender<()>)>,
    ) -> Self {
        Self {
            backend_url,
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

        let resp = match self
            .client
            .post(&self.backend_url)
            .json(&serde_json::json!({ "message": message }))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let err = format!("failed to reach backend: {e}");
                eprintln!("{err}");
                self.send_text(&args.session_id, &err).await?;
                return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
            }
        };

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            let err = format!("backend returned {status}: {body}");
            eprintln!("{err}");
            self.send_text(&args.session_id, &err).await?;
            return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
        }

        let backend_resp: BackendResponse = match resp.json().await {
            Ok(r) => r,
            Err(e) => {
                let err = format!("invalid response from backend: {e}");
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

    eprintln!("oc-agent: backend -> {}", args.backend_url);

    let outgoing = tokio::io::stdout().compat_write();
    let incoming = tokio::io::stdin().compat();

    let local_set = tokio::task::LocalSet::new();
    local_set
        .run_until(async move {
            let (tx, mut rx) =
                mpsc::unbounded_channel::<(acp::SessionNotification, oneshot::Sender<()>)>();

            let gateway = Gateway::new(args.backend_url, tx);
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

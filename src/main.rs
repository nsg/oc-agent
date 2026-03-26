use std::cell::RefCell;

use acp::Client as _;
use agent_client_protocol as acp;
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

fn backend_url() -> String {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--backend-url" {
            return args.next().expect("--backend-url requires a value");
        }
    }
    std::env::var("AGENT_BACKEND_URL").expect("provide --backend-url or set AGENT_BACKEND_URL")
}

struct Relay {
    backend_url: String,
    client: reqwest::Client,
    notify_tx: mpsc::UnboundedSender<(acp::SessionNotification, oneshot::Sender<()>)>,
    next_session_id: RefCell<u64>,
}

impl Relay {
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
        let notification = acp::SessionNotification::new(
            session_id.clone(),
            acp::SessionUpdate::AgentMessageChunk(acp::ContentChunk::new(acp::ContentBlock::Text(
                acp::TextContent::new(text),
            ))),
        );
        let (tx, rx) = oneshot::channel();
        self.notify_tx
            .send((notification, tx))
            .map_err(|_| acp::Error::internal_error())?;
        rx.await.map_err(|_| acp::Error::internal_error())
    }
}

#[async_trait::async_trait(?Send)]
impl acp::Agent for Relay {
    async fn initialize(
        &self,
        _args: acp::InitializeRequest,
    ) -> Result<acp::InitializeResponse, acp::Error> {
        Ok(
            acp::InitializeResponse::new(acp::ProtocolVersion::V1).agent_info(
                acp::Implementation::new("oc-agent", env!("CARGO_PKG_VERSION")).title("OC Agent"),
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
            .json(&serde_json::json!({ "message": message, "session_id": args.session_id.to_string() }))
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

        let body: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                let err = format!("invalid response from backend: {e}");
                eprintln!("{err}");
                self.send_text(&args.session_id, &err).await?;
                return Ok(acp::PromptResponse::new(acp::StopReason::EndTurn));
            }
        };

        let text = body["response"].as_str().unwrap_or_default();
        self.send_text(&args.session_id, text).await?;

        Ok(acp::PromptResponse::new(acp::StopReason::EndTurn))
    }

    async fn cancel(&self, _args: acp::CancelNotification) -> Result<(), acp::Error> {
        Ok(())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), acp::Error> {
    let url = backend_url();
    eprintln!("oc-agent: backend -> {url}");

    let local_set = tokio::task::LocalSet::new();
    local_set
        .run_until(async move {
            let (tx, mut rx) =
                mpsc::unbounded_channel::<(acp::SessionNotification, oneshot::Sender<()>)>();

            let relay = Relay::new(url, tx);
            let (conn, handle_io) = acp::AgentSideConnection::new(
                relay,
                tokio::io::stdout().compat_write(),
                tokio::io::stdin().compat(),
                |fut| {
                    tokio::task::spawn_local(fut);
                },
            );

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

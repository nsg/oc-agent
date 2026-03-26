use std::{collections::HashMap, path::PathBuf, sync::Arc};

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use clap::Parser;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct AgentRequest {
    message: String,
    agent: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct AgentResponse {
    response: String,
}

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

#[derive(Parser)]
struct Args {
    /// Path to agents.toml config file
    #[arg(long, env = "AGENT_CONFIG")]
    config: PathBuf,

    /// Address to bind the server to
    #[arg(long, default_value = "127.0.0.1:8090")]
    bind: String,
}

fn load_config(path: &PathBuf) -> Config {
    let content = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read config {}: {e}", path.display()));
    toml::from_str(&content)
        .unwrap_or_else(|e| panic!("failed to parse config {}: {e}", path.display()))
}

struct AppState {
    config: Config,
    client: reqwest::Client,
}

async fn handle_message(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AgentRequest>,
) -> Result<Json<AgentResponse>, (StatusCode, String)> {
    let agent_name = req.agent.as_deref().unwrap_or(&state.config.default.agent);

    let agent = state.config.agents.get(agent_name).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            format!("unknown agent: {agent_name}"),
        )
    })?;

    let resp = state
        .client
        .post(&agent.url)
        .json(&serde_json::json!({ "message": req.message }))
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                format!("failed to reach agent {agent_name}: {e}"),
            )
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err((
            StatusCode::BAD_GATEWAY,
            format!("agent {agent_name} returned {status}: {body}"),
        ));
    }

    let agent_resp: AgentResponse = resp.json().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            format!("invalid response from agent {agent_name}: {e}"),
        )
    })?;

    Ok(Json(agent_resp))
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let config = load_config(&args.config);

    println!(
        "Loaded {} agent(s), default: {}",
        config.agents.len(),
        config.default.agent
    );
    for (name, agent) in &config.agents {
        println!("  {name} -> {}", agent.url);
    }

    let state = Arc::new(AppState {
        config,
        client: reqwest::Client::new(),
    });

    let app = Router::new()
        .route("/agent", post(handle_message))
        .with_state(state);

    println!("Listening on {}", args.bind);
    let listener = tokio::net::TcpListener::bind(&args.bind).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

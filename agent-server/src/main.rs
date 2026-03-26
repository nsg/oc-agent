use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct AgentRequest {
    message: String,
}

#[derive(Serialize)]
struct AgentResponse {
    response: String,
}

async fn handle_message(Json(req): Json<AgentRequest>) -> Json<AgentResponse> {
    let _ = &req.message;
    Json(AgentResponse {
        response: "Hello, World!".to_string(),
    })
}

#[tokio::main]
async fn main() {
    let app = Router::new().route("/agent", post(handle_message));

    let addr = "127.0.0.1:8090";
    println!("Agent server listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

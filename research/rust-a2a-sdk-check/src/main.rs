// SPIKE (throwaway): can a2a-server-lf host agent2mind's gateway contract?
use a2a::*;
use a2a_server::{RequestHandler, ServiceParams};
use async_trait::async_trait;
use axum::{body::Body, http::{Request, StatusCode}, middleware::{self, Next}, response::{IntoResponse, Response}, routing::get, Router};
use futures::stream::BoxStream;
use std::sync::Arc;
use tower_http::limit::RequestBodyLimitLayer;

struct Gateway; // our own handler: our JSONL store, our semantics

fn tenant_ok(t: &Option<String>) -> Result<String, A2AError> {
    // item 2: tenant required; unreachable tenant -> -32001 "task not found", no project list revealed
    match t.as_deref() {
        None => Err(A2AError::new(-32602, "tenant is required")),
        Some("agent2mind") => Ok("agent2mind".into()),
        Some(_) => Err(A2AError::new(-32001, "task not found")),
    }
}

#[async_trait]
impl RequestHandler for Gateway {
    async fn send_message(&self, _p: &ServiceParams, req: SendMessageRequest) -> Result<SendMessageResponse, A2AError> {
        tenant_ok(&req.tenant)?;
        // item 5: always returns at once, SUBMITTED, "awaiting orchestrator approval"
        Ok(SendMessageResponse::Task(Task {
            id: "a2a-spike".into(), context_id: "ctx".into(),
            status: TaskStatus { state: TaskState::Submitted, message: None, timestamp: None },
            artifacts: None, history: None, metadata: None,
        }))
    }
    async fn send_streaming_message(&self, _p: &ServiceParams, _r: SendMessageRequest) -> Result<BoxStream<'static, Result<StreamResponse, A2AError>>, A2AError> { Err(A2AError::unsupported_operation("streaming off")) }
    async fn get_task(&self, _p: &ServiceParams, r: GetTaskRequest) -> Result<Task, A2AError> { tenant_ok(&r.tenant)?; Err(A2AError::new(-32001, "task not found")) }
    async fn list_tasks(&self, _p: &ServiceParams, r: ListTasksRequest) -> Result<ListTasksResponse, A2AError> { tenant_ok(&r.tenant)?; Ok(ListTasksResponse { tasks: vec![], next_page_token: String::new(), page_size: 50, total_size: 0 }) }
    async fn cancel_task(&self, _p: &ServiceParams, r: CancelTaskRequest) -> Result<Task, A2AError> { tenant_ok(&r.tenant)?; Err(A2AError::new(-32002, "task not cancelable")) }
    async fn subscribe_to_task(&self, _p: &ServiceParams, _r: SubscribeToTaskRequest) -> Result<BoxStream<'static, Result<StreamResponse, A2AError>>, A2AError> { Err(A2AError::unsupported_operation("streaming off")) }
    async fn create_push_config(&self, _p: &ServiceParams, _r: TaskPushNotificationConfig) -> Result<TaskPushNotificationConfig, A2AError> { Err(A2AError::new(-32003, "push off")) }
    async fn get_push_config(&self, _p: &ServiceParams, _r: GetTaskPushNotificationConfigRequest) -> Result<TaskPushNotificationConfig, A2AError> { Err(A2AError::new(-32003, "push off")) }
    async fn list_push_configs(&self, _p: &ServiceParams, _r: ListTaskPushNotificationConfigsRequest) -> Result<ListTaskPushNotificationConfigsResponse, A2AError> { Err(A2AError::new(-32003, "push off")) }
    async fn delete_push_config(&self, _p: &ServiceParams, _r: DeleteTaskPushNotificationConfigRequest) -> Result<(), A2AError> { Err(A2AError::new(-32003, "push off")) }
    async fn get_extended_agent_card(&self, _p: &ServiceParams, _r: GetExtendedAgentCardRequest) -> Result<AgentCard, A2AError> { Err(A2AError::new(-32007, "no extended card")) }
}

// item 3: refuse any request carrying Origin (403) and run our own bearer check before the SDK sees it
async fn guard(mut req: Request<Body>, next: Next) -> Response {
    // contract: A2A-Version is optional; absent means 1.0 (SDK would assume 0.3)
    if !req.headers().contains_key("a2a-version") { req.headers_mut().insert("a2a-version", "1.0".parse().unwrap()); }
    if req.headers().contains_key("origin") { return StatusCode::FORBIDDEN.into_response(); }
    if req.headers().get("authorization").map(|v| v.as_bytes()) != Some(b"Bearer spike-token") && req.uri().path() != "/.well-known/agent-card.json" {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}

// item 1: our own per-caller card route (SDK's card router derives ETag from card.version only)
async fn card() -> impl IntoResponse { ([("etag", "\"per-caller-hash\""), ("cache-control", "no-cache")], "{}") }

#[tokio::main]
async fn main() {
    let app = Router::new()
        .nest("/rpc", a2a_server::jsonrpc::jsonrpc_router(Arc::new(Gateway)))
        .route("/.well-known/agent-card.json", get(card))
        .layer(RequestBodyLimitLayer::new(256 * 1024)) // item 6: 256 KiB -> 413
        .layer(middleware::from_fn(guard));
    let l = tokio::net::TcpListener::bind("127.0.0.1:47399").await.unwrap();
    axum::serve(l, app).await.unwrap();
}

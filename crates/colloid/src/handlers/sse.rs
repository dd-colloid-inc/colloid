//! Server-Sent Events handler for MCP streaming.

use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
    Extension,
};
use colloid_admin::Identity;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::IntervalStream;
use tokio_stream::StreamExt;

use crate::AppState;

/// SSE endpoint for MCP streaming.
pub async fn sse_handler(
    State(state): State<Arc<AppState>>,
    Extension(identity): Extension<Identity>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    tracing::info!(user = %identity.subject, "SSE connection established");

    // Create session for this SSE connection
    let session = state.sessions.create();
    let session_id = session.id.0.clone();

    // Send initial connection event with session ID
    let initial_event = Event::default()
        .event("connected")
        .data(serde_json::json!({"session_id": session_id}).to_string());

    // Heartbeat stream
    let interval = tokio::time::interval(Duration::from_secs(30));
    let heartbeat = IntervalStream::new(interval).map(move |_| {
        Ok(Event::default()
            .event("heartbeat")
            .data(serde_json::json!({"status": "ok"}).to_string()))
    });

    // Prepend initial event
    let stream = tokio_stream::once(Ok(initial_event)).chain(heartbeat);

    Sse::new(stream).keep_alive(KeepAlive::default())
}

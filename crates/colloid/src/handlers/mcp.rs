//! MCP JSON-RPC handler.

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Extension, Json,
};
use colloid_admin::{
    inc_requests_error, inc_requests_success, inc_requests_total, inc_tool_calls, AuditOutcome,
    Identity, RateLimiterMetrics, RequestMetrics,
};
use colloid_core::{
    error_codes, CallToolParams, InspectionContext, InspectionResult, JsonRpcError, JsonRpcRequest,
    JsonRpcResponse, ListToolsResult, Tool,
};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use crate::AppState;

/// Monotonic counter for generating unique JSON-RPC request IDs to backend servers.
static NEXT_REQUEST_ID: AtomicI64 = AtomicI64::new(1);

/// Header name for idempotency key.
const IDEMPOTENCY_KEY_HEADER: &str = "x-idempotency-key";

#[tracing::instrument(
    skip(state, headers, request),
    fields(
        otel.kind = "server",
        mcp.method = %request.method,
        user.subject = %identity.subject,
    )
)]
pub async fn mcp_handler(
    State(state): State<Arc<AppState>>,
    Extension(identity): Extension<Identity>,
    headers: HeaderMap,
    Json(request): Json<JsonRpcRequest>,
) -> Result<Json<JsonRpcResponse>, StatusCode> {
    // Increment total requests counter
    inc_requests_total();

    let metrics = RequestMetrics::start(&request.method).with_subject(&identity.subject);

    // Check idempotency key — scoped per user to prevent cross-user cache poisoning
    let idempotency_key = headers
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|k| format!("{}:{}", identity.subject, k));

    // Return cached response if idempotency key exists
    if let Some(ref key) = idempotency_key {
        if let Some(cached_response) = state.idempotency.get(key) {
            tracing::debug!(idempotency_key = %key, "Returning cached response");
            inc_requests_success();
            metrics.record_success();
            return Ok(Json(cached_response));
        }
    }

    // Namespace rate limiter key per auth method to prevent cross-method bucket sharing
    let rate_key = format!("{}:{}", identity.auth_method, identity.subject);
    if !state.rate_limiter.check(&rate_key) {
        RateLimiterMetrics::record_rejection(&identity.subject);
        let response = JsonRpcResponse::error(
            request.id.clone(),
            JsonRpcError::new(error_codes::RATE_LIMITED, "Rate limit exceeded"),
        );
        metrics.record_failure(error_codes::RATE_LIMITED, "Rate limit exceeded");
        return Ok(Json(response));
    }

    // MCP Call Inspection - inspect the request before processing
    let mut request = request;
    let request_id = uuid::Uuid::new_v4().to_string();

    // Build inspection context with optional tool name for tools/call requests
    let tool_name = (request.method == "tools/call")
        .then(|| {
            request
                .params
                .as_ref()
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .flatten();

    // Use "http" as session_id for non-SSE requests (SSE handler manages its own sessions)
    let mut inspection_ctx =
        InspectionContext::new(request_id, identity.subject.clone(), "http".to_string())
            .with_roles(identity.roles.clone());

    if let Some(name) = tool_name {
        inspection_ctx = inspection_ctx.with_tool(name);
    }

    match state
        .inspection
        .inspect_request(&inspection_ctx, &mut request)
        .await
    {
        Ok(InspectionResult::Block(error)) => {
            tracing::warn!(
                subject = %identity.subject,
                method = %request.method,
                "Request blocked by inspection policy"
            );
            let response = JsonRpcResponse::error(request.id.clone(), error);
            inc_requests_error();
            metrics.record_failure(
                response.error.as_ref().map(|e| e.code).unwrap_or(-1),
                "Blocked by policy",
            );
            return Ok(Json(response));
        }
        Ok(InspectionResult::Modified) => {
            tracing::debug!(
                subject = %identity.subject,
                method = %request.method,
                "Request modified by inspection policy"
            );
        }
        Ok(InspectionResult::Continue) => {
            // Request passed inspection
        }
        Err(e) => {
            tracing::error!(error = %e, "Inspection error - failing closed");
            let response = JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(error_codes::INTERNAL_ERROR, "Request processing error"),
            );
            inc_requests_error();
            metrics.record_failure(error_codes::INTERNAL_ERROR, "Inspection error");
            return Ok(Json(response));
        }
    }

    let response = match request.method.as_str() {
        "initialize" => handle_initialize(&request),
        "tools/list" => handle_tools_list(&state, &request).await,
        "tools/call" => {
            inc_tool_calls();
            handle_tools_call(&state, &identity, &request).await
        }
        "workflows/list" => super::workflow::handle_workflows_list(&state.workflows, &request),
        "workflows/execute" => {
            super::workflow::handle_workflows_execute(&state, &state.workflows, &identity, &request)
                .await
        }
        _ => JsonRpcResponse::error(
            request.id.clone(),
            JsonRpcError::new(
                error_codes::METHOD_NOT_FOUND,
                format!("Method not found: {}", request.method),
            ),
        ),
    };

    // Record metrics based on response
    if let Some(ref error) = response.error {
        inc_requests_error();
        metrics.record_failure(error.code, &error.message);
    } else {
        inc_requests_success();
        metrics.record_success();
    }

    // Cache response if idempotency key was provided
    if let Some(key) = idempotency_key {
        state.idempotency.set(key, response.clone());
    }

    Ok(Json(response))
}

fn handle_initialize(request: &JsonRpcRequest) -> JsonRpcResponse {
    JsonRpcResponse::success(
        request.id.clone(),
        serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {
                "tools": {},
                "workflows": {}
            },
            "serverInfo": { "name": "colloid", "version": env!("CARGO_PKG_VERSION") }
        }),
    )
}

async fn handle_tools_list(state: &AppState, request: &JsonRpcRequest) -> JsonRpcResponse {
    let server_ids = state.servers.list();

    // Fan out tools/list requests to all servers in parallel
    let mut join_set = tokio::task::JoinSet::new();

    for server_id in server_ids {
        let server = state.servers.get(&server_id);
        join_set.spawn(async move {
            let server = match server {
                Some(s) => s,
                None => return (server_id, Vec::new()),
            };
            let list_request = JsonRpcRequest::new(
                NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
                "tools/list",
            );

            match server.transport.request(&list_request).await {
                Ok(response) => {
                    let tools = response
                        .result
                        .and_then(|r| serde_json::from_value::<ListToolsResult>(r).ok())
                        .map(|lr| lr.tools)
                        .unwrap_or_default();
                    (server_id, tools)
                }
                Err(e) => {
                    tracing::warn!(
                        server_id = %server_id,
                        error = %e,
                        "Failed to fetch tools from server"
                    );
                    (server_id, Vec::new())
                }
            }
        });
    }

    // Collect results and namespace tools
    let mut aggregated_tools = Vec::new();
    while let Some(result) = join_set.join_next().await {
        if let Ok((server_id, tools)) = result {
            for tool in tools {
                aggregated_tools.push(Tool {
                    name: state.tool_router.namespace_tool(&server_id, &tool.name),
                    description: tool.description,
                    input_schema: tool.input_schema,
                });
            }
        }
    }

    tracing::debug!(
        tool_count = aggregated_tools.len(),
        "Aggregated tools from all servers"
    );

    let result = serde_json::to_value(ListToolsResult {
        tools: aggregated_tools,
        next_cursor: None,
    })
    .unwrap_or_else(|_| serde_json::json!({"tools": [], "next_cursor": null}));

    JsonRpcResponse::success(request.id.clone(), result)
}

#[tracing::instrument(
    skip(state, request),
    fields(
        tool.name = tracing::field::Empty,
        server.id = tracing::field::Empty,
    )
)]
pub async fn handle_tools_call(
    state: &AppState,
    identity: &Identity,
    request: &JsonRpcRequest,
) -> JsonRpcResponse {
    let params: CallToolParams = match request
        .params
        .as_ref()
        .and_then(|p| serde_json::from_value(p.clone()).ok())
    {
        Some(p) => p,
        None => {
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(error_codes::INVALID_PARAMS, "Missing or invalid params"),
            )
        }
    };

    // Record tool name in span
    tracing::Span::current().record("tool.name", &params.name);

    // Input validation
    if let Err(e) = state
        .validator
        .validate_call_tool(&params.name, &params.arguments)
    {
        return JsonRpcResponse::error(
            request.id.clone(),
            JsonRpcError::new(error_codes::VALIDATION_ERROR, e.to_string()),
        );
    }

    if !state.rbac.can_execute_tool(&identity.roles, &params.name) {
        state
            .audit
            .log_authz_denied(&identity.subject, &params.name);
        tracing::warn!(
            tool = %params.name,
            subject = %identity.subject,
            "Authorization denied for tool execution"
        );
        return JsonRpcResponse::error(
            request.id.clone(),
            JsonRpcError::new(
                error_codes::AUTHORIZATION_DENIED,
                format!("Not authorized to execute tool: {}", params.name),
            ),
        );
    }

    let (server_id, tool_name) = match state.tool_router.parse_tool_name(&params.name) {
        Ok(parsed) => parsed,
        Err(_) => {
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(
                    error_codes::INVALID_PARAMS,
                    format!("Invalid tool name format: {}", params.name),
                ),
            )
        }
    };

    // Record server ID in span
    tracing::Span::current().record("server.id", server_id);

    let server = match state.servers.get(server_id) {
        Some(s) => s,
        None => {
            tracing::warn!(server_id = %server_id, "Server not found");
            return JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(
                    error_codes::SERVER_NOT_FOUND,
                    format!("Server not found: {}", server_id),
                ),
            );
        }
    };

    let call_request = JsonRpcRequest::new(
        NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
        "tools/call",
    )
    .with_params(serde_json::json!({
        "name": tool_name,
        "arguments": params.arguments
    }));

    let start = std::time::Instant::now();

    match server.transport.request(&call_request).await {
        Ok(resp) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            tracing::info!(
                tool = %params.name,
                server_id = %server_id,
                duration_ms = duration_ms,
                "Tool call succeeded"
            );
            state
                .audit
                .log_tool_call(&identity.subject, &params.name, AuditOutcome::Success);
            JsonRpcResponse::success(request.id.clone(), resp.result.unwrap_or_default())
        }
        Err(e) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            tracing::error!(
                tool = %params.name,
                server_id = %server_id,
                duration_ms = duration_ms,
                error = %e,
                "Tool call failed"
            );
            state
                .audit
                .log_tool_call(&identity.subject, &params.name, AuditOutcome::Failure);
            JsonRpcResponse::error(
                request.id.clone(),
                JsonRpcError::new(error_codes::INTERNAL_ERROR, e.to_string()),
            )
        }
    }
}

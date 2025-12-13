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
use std::sync::Arc;

use crate::AppState;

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

    // Check idempotency key
    let idempotency_key = headers
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(String::from);

    // Return cached response if idempotency key exists
    if let Some(ref key) = idempotency_key {
        if let Some(cached_response) = state.idempotency.get(key) {
            tracing::debug!(idempotency_key = %key, "Returning cached response");
            inc_requests_success();
            metrics.record_success();
            return Ok(Json(cached_response));
        }
    }

    if !state.rate_limiter.check(&identity.subject) {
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
    // Note: HTTP requests don't have persistent sessions, using request_id as context
    let inspection_ctx = InspectionContext::new(
        request_id.clone(),
        identity.subject.clone(),
        request_id, // Per-request context for stateless HTTP
    )
    .with_roles(identity.roles.clone());

    // Extract tool name if this is a tools/call request
    let inspection_ctx = if request.method == "tools/call" {
        if let Some(ref params) = request.params {
            if let Some(tool_name) = params.get("name").and_then(|v| v.as_str()) {
                inspection_ctx.with_tool(tool_name.to_string())
            } else {
                inspection_ctx
            }
        } else {
            inspection_ctx
        }
    } else {
        inspection_ctx
    };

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
            tracing::error!(error = %e, "Inspection error");
            // On inspection error, continue with request (fail-open)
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
    let mut aggregated_tools = Vec::new();

    for server_id in state.servers.list() {
        if let Some(server) = state.servers.get(&server_id) {
            // Send tools/list request to the server
            let list_request = JsonRpcRequest::new(1i64, "tools/list");

            match server.transport.send(&list_request).await {
                Ok(_) => {
                    if let Ok(response) = server.transport.receive().await {
                        // Parse tools from response
                        if let Some(result) = response.result {
                            if let Ok(tools_result) =
                                serde_json::from_value::<ListToolsResult>(result)
                            {
                                // Namespace each tool with server_id prefix
                                for tool in tools_result.tools {
                                    let namespaced_tool = Tool {
                                        name: state
                                            .tool_router
                                            .namespace_tool(&server_id, &tool.name),
                                        description: tool.description,
                                        input_schema: tool.input_schema,
                                    };
                                    aggregated_tools.push(namespaced_tool);
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        server_id = %server_id,
                        error = %e,
                        "Failed to fetch tools from server"
                    );
                }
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

    let call_request = JsonRpcRequest::new(1i64, "tools/call").with_params(serde_json::json!({
        "name": tool_name,
        "arguments": params.arguments
    }));

    let start = std::time::Instant::now();

    match server.transport.send(&call_request).await {
        Ok(_) => match server.transport.receive().await {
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
                    "Tool call failed - receive error"
                );
                state
                    .audit
                    .log_tool_call(&identity.subject, &params.name, AuditOutcome::Failure);
                JsonRpcResponse::error(
                    request.id.clone(),
                    JsonRpcError::new(error_codes::INTERNAL_ERROR, e.to_string()),
                )
            }
        },
        Err(e) => {
            let duration_ms = start.elapsed().as_millis() as u64;
            tracing::error!(
                tool = %params.name,
                server_id = %server_id,
                duration_ms = duration_ms,
                error = %e,
                "Tool call failed - send error"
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

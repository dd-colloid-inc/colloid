#!/bin/bash
# MCP Client Example using curl
# Simple shell script to interact with Colloid MCP Gateway

set -e

# Configuration
COLLOID_URL="${COLLOID_URL:-http://localhost:3001}"
API_KEY="${COLLOID_API_KEY:-test-api-key-for-development-32chars}"
SESSION_ID=$(uuidgen 2>/dev/null || cat /proc/sys/kernel/random/uuid 2>/dev/null || echo "test-session-$(date +%s)")

echo "============================================================"
echo "MCP Client Example (curl)"
echo "============================================================"
echo ""
echo "Gateway URL: $COLLOID_URL"
echo "Session ID:  $SESSION_ID"
echo ""

# Helper function for JSON-RPC requests
send_rpc() {
    local method="$1"
    local params="$2"
    local id="$3"

    if [ -z "$params" ]; then
        body="{\"jsonrpc\":\"2.0\",\"id\":$id,\"method\":\"$method\"}"
    else
        body="{\"jsonrpc\":\"2.0\",\"id\":$id,\"method\":\"$method\",\"params\":$params}"
    fi

    curl -s -X POST "$COLLOID_URL/mcp" \
        -H "Content-Type: application/json" \
        -H "X-API-Key: $API_KEY" \
        -H "X-Session-ID: $SESSION_ID" \
        -d "$body"
}

# 1. Health Check
echo "----------------------------------------"
echo "1. Health Check"
echo "----------------------------------------"
curl -s "$COLLOID_URL/health" | jq .
echo ""

# 2. List Servers
echo "----------------------------------------"
echo "2. List Registered Servers"
echo "----------------------------------------"
curl -s "$COLLOID_URL/servers" \
    -H "X-API-Key: $API_KEY" | jq .
echo ""

# 3. Initialize Session
echo "----------------------------------------"
echo "3. Initialize MCP Session"
echo "----------------------------------------"
send_rpc "initialize" '{
    "protocolVersion": "2025-06-18",
    "capabilities": {},
    "clientInfo": {"name": "curl-client", "version": "1.0.0"}
}' 1 | jq .
echo ""

# 4. List Tools
echo "----------------------------------------"
echo "4. List Available Tools"
echo "----------------------------------------"
send_rpc "tools/list" "" 2 | jq .
echo ""

# 5. Call echo:echo tool
echo "----------------------------------------"
echo "5. Call Tool: echo:echo"
echo "----------------------------------------"
send_rpc "tools/call" '{
    "name": "echo:echo",
    "arguments": {"message": "Hello from curl!"}
}' 3 | jq .
echo ""

# 6. Call echo:add tool
echo "----------------------------------------"
echo "6. Call Tool: echo:add"
echo "----------------------------------------"
send_rpc "tools/call" '{
    "name": "echo:add",
    "arguments": {"a": 42, "b": 58}
}' 4 | jq .
echo ""

# 7. Call echo:get_time tool
echo "----------------------------------------"
echo "7. Call Tool: echo:get_time"
echo "----------------------------------------"
send_rpc "tools/call" '{
    "name": "echo:get_time",
    "arguments": {}
}' 5 | jq .
echo ""

echo "============================================================"
echo "Done!"
echo "============================================================"

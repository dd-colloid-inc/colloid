#!/usr/bin/env python3
"""
MCP Client Example for Colloid Gateway

This client demonstrates how to connect to Colloid MCP Gateway and:
1. Initialize a session
2. List available tools
3. Call tools on registered MCP servers

Usage:
    python mcp_client.py

Requirements:
    pip install requests sseclient-py

Configuration:
    Set environment variables or modify the defaults below:
    - COLLOID_URL: Gateway URL (default: http://localhost:3001)
    - COLLOID_API_KEY: API key for authentication
"""

import json
import os
import sys
import uuid
from typing import Any, Optional

import requests

# Configuration
COLLOID_URL = os.getenv("COLLOID_URL", "http://localhost:3001")
API_KEY = os.getenv("COLLOID_API_KEY", "test-api-key-for-development-32chars")


class MCPClient:
    """Simple MCP client for Colloid Gateway."""

    def __init__(self, base_url: str, api_key: str):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.session_id: Optional[str] = None
        self.request_id = 0

    def _headers(self) -> dict:
        """Get request headers."""
        headers = {
            "Content-Type": "application/json",
            "Accept": "application/json",
        }
        if self.api_key:
            headers["X-API-Key"] = self.api_key
        if self.session_id:
            headers["X-Session-ID"] = self.session_id
        return headers

    def _next_id(self) -> int:
        """Get next request ID."""
        self.request_id += 1
        return self.request_id

    def _send_request(self, method: str, params: Optional[dict] = None) -> dict:
        """Send JSON-RPC request to gateway."""
        request = {
            "jsonrpc": "2.0",
            "id": self._next_id(),
            "method": method,
        }
        if params:
            request["params"] = params

        response = requests.post(
            f"{self.base_url}/mcp",
            headers=self._headers(),
            json=request,
            timeout=30,
        )
        response.raise_for_status()
        return response.json()

    def health_check(self) -> dict:
        """Check gateway health."""
        response = requests.get(
            f"{self.base_url}/health",
            headers=self._headers(),
            timeout=10,
        )
        response.raise_for_status()
        return response.json()

    def list_servers(self) -> list:
        """List registered MCP servers."""
        response = requests.get(
            f"{self.base_url}/servers",
            headers=self._headers(),
            timeout=10,
        )
        response.raise_for_status()
        return response.json()

    def initialize(self) -> dict:
        """Initialize MCP session."""
        self.session_id = str(uuid.uuid4())
        result = self._send_request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "mcp-client-example", "version": "1.0.0"},
            },
        )
        return result

    def list_tools(self) -> list:
        """List available tools from all servers."""
        result = self._send_request("tools/list")
        if "result" in result and "tools" in result["result"]:
            return result["result"]["tools"]
        return []

    def call_tool(self, name: str, arguments: Optional[dict] = None) -> dict:
        """Call a tool by name.

        Tool names are namespaced as: server_id:tool_name
        Example: echo:echo, github:create_issue
        """
        params = {"name": name}
        if arguments:
            params["arguments"] = arguments
        return self._send_request("tools/call", params)


def print_json(data: Any, indent: int = 2) -> None:
    """Pretty print JSON data."""
    print(json.dumps(data, indent=indent))


def main():
    """Main entry point."""
    print("=" * 60)
    print("MCP Client Example for Colloid Gateway")
    print("=" * 60)
    print(f"\nConnecting to: {COLLOID_URL}")
    print(f"API Key: {API_KEY[:10]}...")

    client = MCPClient(COLLOID_URL, API_KEY)

    # 1. Health check
    print("\n" + "-" * 40)
    print("1. Health Check")
    print("-" * 40)
    try:
        health = client.health_check()
        print_json(health)
    except Exception as e:
        print(f"Error: {e}")
        print("\nMake sure Colloid gateway is running:")
        print("  cargo run -p colloid")
        sys.exit(1)

    # 2. List servers
    print("\n" + "-" * 40)
    print("2. List Registered Servers")
    print("-" * 40)
    servers = client.list_servers()
    print_json(servers)

    # 3. Initialize session
    print("\n" + "-" * 40)
    print("3. Initialize MCP Session")
    print("-" * 40)
    init_result = client.initialize()
    print_json(init_result)

    # 4. List tools
    print("\n" + "-" * 40)
    print("4. List Available Tools")
    print("-" * 40)
    tools = client.list_tools()
    if tools:
        for tool in tools:
            print(f"  - {tool['name']}: {tool.get('description', 'No description')}")
    else:
        print("  No tools available")

    # 5. Call echo tool (if available)
    print("\n" + "-" * 40)
    print("5. Call Tool: echo:echo")
    print("-" * 40)
    try:
        result = client.call_tool("echo:echo", {"message": "Hello from MCP client!"})
        print_json(result)
    except Exception as e:
        print(f"Error: {e}")
        print("(echo server may not be registered)")

    # 6. Call add tool (if available)
    print("\n" + "-" * 40)
    print("6. Call Tool: echo:add")
    print("-" * 40)
    try:
        result = client.call_tool("echo:add", {"a": 10, "b": 25})
        print_json(result)
    except Exception as e:
        print(f"Error: {e}")
        print("(echo server may not be registered)")

    # 7. Call get_time tool (if available)
    print("\n" + "-" * 40)
    print("7. Call Tool: echo:get_time")
    print("-" * 40)
    try:
        result = client.call_tool("echo:get_time", {})
        print_json(result)
    except Exception as e:
        print(f"Error: {e}")
        print("(echo server may not be registered)")

    print("\n" + "=" * 60)
    print("Done!")
    print("=" * 60)


if __name__ == "__main__":
    main()

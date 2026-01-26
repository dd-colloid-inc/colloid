#!/usr/bin/env python3
"""
Async MCP Client Example for Colloid Gateway with SSE Support

This client demonstrates:
1. Async HTTP communication with the gateway
2. Server-Sent Events (SSE) for streaming responses
3. Multiple concurrent tool calls

Usage:
    python mcp_client_async.py

Requirements:
    pip install aiohttp aiohttp-sse-client
"""

import asyncio
import json
import os
import uuid
from typing import Any, Optional

import aiohttp

# Configuration
COLLOID_URL = os.getenv("COLLOID_URL", "http://localhost:3001")
API_KEY = os.getenv("COLLOID_API_KEY", "test-api-key-for-development-32chars")


class AsyncMCPClient:
    """Async MCP client for Colloid Gateway."""

    def __init__(self, base_url: str, api_key: str):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.session_id: Optional[str] = None
        self.request_id = 0
        self._session: Optional[aiohttp.ClientSession] = None

    async def __aenter__(self):
        """Async context manager entry."""
        self._session = aiohttp.ClientSession()
        return self

    async def __aexit__(self, exc_type, exc_val, exc_tb):
        """Async context manager exit."""
        if self._session:
            await self._session.close()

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

    async def _send_request(self, method: str, params: Optional[dict] = None) -> dict:
        """Send JSON-RPC request to gateway."""
        if not self._session:
            raise RuntimeError("Client not initialized. Use async with statement.")

        request = {
            "jsonrpc": "2.0",
            "id": self._next_id(),
            "method": method,
        }
        if params:
            request["params"] = params

        async with self._session.post(
            f"{self.base_url}/mcp",
            headers=self._headers(),
            json=request,
        ) as response:
            response.raise_for_status()
            return await response.json()

    async def health_check(self) -> dict:
        """Check gateway health."""
        if not self._session:
            raise RuntimeError("Client not initialized.")

        async with self._session.get(
            f"{self.base_url}/health",
            headers=self._headers(),
        ) as response:
            response.raise_for_status()
            return await response.json()

    async def list_servers(self) -> list:
        """List registered MCP servers."""
        if not self._session:
            raise RuntimeError("Client not initialized.")

        async with self._session.get(
            f"{self.base_url}/servers",
            headers=self._headers(),
        ) as response:
            response.raise_for_status()
            return await response.json()

    async def initialize(self) -> dict:
        """Initialize MCP session."""
        self.session_id = str(uuid.uuid4())
        return await self._send_request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "mcp-client-async", "version": "1.0.0"},
            },
        )

    async def list_tools(self) -> list:
        """List available tools from all servers."""
        result = await self._send_request("tools/list")
        if "result" in result and "tools" in result["result"]:
            return result["result"]["tools"]
        return []

    async def call_tool(self, name: str, arguments: Optional[dict] = None) -> dict:
        """Call a tool by name."""
        params = {"name": name}
        if arguments:
            params["arguments"] = arguments
        return await self._send_request("tools/call", params)


def print_json(data: Any, indent: int = 2) -> None:
    """Pretty print JSON data."""
    print(json.dumps(data, indent=indent))


async def demo_concurrent_calls(client: AsyncMCPClient):
    """Demonstrate concurrent tool calls."""
    print("\n" + "-" * 40)
    print("Concurrent Tool Calls")
    print("-" * 40)

    # Call multiple tools concurrently
    tasks = [
        client.call_tool("echo:echo", {"message": "Concurrent call 1"}),
        client.call_tool("echo:echo", {"message": "Concurrent call 2"}),
        client.call_tool("echo:add", {"a": 100, "b": 200}),
        client.call_tool("echo:get_time", {}),
    ]

    try:
        results = await asyncio.gather(*tasks, return_exceptions=True)
        for i, result in enumerate(results, 1):
            print(f"\nResult {i}:")
            if isinstance(result, Exception):
                print(f"  Error: {result}")
            else:
                print_json(result)
    except Exception as e:
        print(f"Error: {e}")


async def main():
    """Main entry point."""
    print("=" * 60)
    print("Async MCP Client Example for Colloid Gateway")
    print("=" * 60)
    print(f"\nConnecting to: {COLLOID_URL}")

    async with AsyncMCPClient(COLLOID_URL, API_KEY) as client:
        # 1. Health check
        print("\n" + "-" * 40)
        print("1. Health Check")
        print("-" * 40)
        try:
            health = await client.health_check()
            print_json(health)
        except Exception as e:
            print(f"Error: {e}")
            print("\nMake sure Colloid gateway is running:")
            print("  cargo run -p colloid")
            return

        # 2. List servers
        print("\n" + "-" * 40)
        print("2. List Registered Servers")
        print("-" * 40)
        servers = await client.list_servers()
        print_json(servers)

        # 3. Initialize session
        print("\n" + "-" * 40)
        print("3. Initialize MCP Session")
        print("-" * 40)
        init_result = await client.initialize()
        print_json(init_result)

        # 4. List tools
        print("\n" + "-" * 40)
        print("4. List Available Tools")
        print("-" * 40)
        tools = await client.list_tools()
        if tools:
            for tool in tools:
                print(f"  - {tool['name']}: {tool.get('description', 'No description')}")
        else:
            print("  No tools available")

        # 5. Concurrent calls demo
        await demo_concurrent_calls(client)

    print("\n" + "=" * 60)
    print("Done!")
    print("=" * 60)


if __name__ == "__main__":
    asyncio.run(main())

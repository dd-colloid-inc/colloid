#!/usr/bin/env python3
"""
Create GitHub Issue via Colloid MCP Gateway using SSE (Server-Sent Events)

This example demonstrates:
1. Connecting to SSE for real-time event streaming
2. Sending requests via POST /mcp
3. Receiving responses through SSE stream

Usage:
    python create_github_issue_sse.py

Requirements:
    pip install requests

Make sure:
    1. Colloid gateway is running: cargo run -p colloid
    2. GitHub server is configured in config.yaml with valid GITHUB_PERSONAL_ACCESS_TOKEN
"""

import json
import uuid
import threading
import queue
import requests

# =============================================================================
# Configuration
# =============================================================================
COLLOID_URL = "http://localhost:3001"
API_KEY = "test-api-key-for-development-32chars"

# GitHub Issue Details
GITHUB_OWNER = "bejono17"
GITHUB_REPO = "book-generator"
ISSUE_TITLE = "Test Issue via SSE: Created via Colloid MCP Gateway"
ISSUE_BODY = """## Description
This issue was created using SSE (Server-Sent Events) endpoint.

## Details
- Transport: SSE
- Endpoint: /mcp/sse
- Protocol: JSON-RPC 2.0
"""

# =============================================================================
# SSE Event Listener (runs in background thread)
# =============================================================================

def sse_listener(url: str, headers: dict, event_queue: queue.Queue, stop_event: threading.Event):
    """Listen for SSE events in background"""
    try:
        with requests.get(url, headers=headers, stream=True, timeout=120) as response:
            response.raise_for_status()
            buffer = ""
            for chunk in response.iter_content(chunk_size=1, decode_unicode=True):
                if stop_event.is_set():
                    break
                if chunk:
                    buffer += chunk
                    while "\n\n" in buffer:
                        event_str, buffer = buffer.split("\n\n", 1)
                        event = parse_sse_event(event_str)
                        if event:
                            event_queue.put(event)
    except Exception as e:
        event_queue.put({"error": str(e)})


def parse_sse_event(event_str: str) -> dict:
    """Parse SSE event string into dict"""
    event = {}
    for line in event_str.strip().split("\n"):
        if line.startswith("event:"):
            event["event"] = line[6:].strip()
        elif line.startswith("data:"):
            data = line[5:].strip()
            try:
                event["data"] = json.loads(data)
            except json.JSONDecodeError:
                event["data"] = data
        elif line.startswith("id:"):
            event["id"] = line[3:].strip()
    return event if event else None


# =============================================================================
# MCP Client with SSE support
# =============================================================================

class MCPSSEClient:
    def __init__(self, base_url: str, api_key: str):
        self.base_url = base_url
        self.api_key = api_key
        self.session_id = str(uuid.uuid4())
        self.message_id = 0
        self.event_queue = queue.Queue()
        self.stop_event = threading.Event()
        self.sse_thread = None

    def connect_sse(self):
        """Start SSE listener in background"""
        headers = {
            "X-API-Key": self.api_key,
            "X-Session-ID": self.session_id,
            "Accept": "text/event-stream",
            "Cache-Control": "no-cache",
        }

        self.sse_thread = threading.Thread(
            target=sse_listener,
            args=(f"{self.base_url}/mcp/sse", headers, self.event_queue, self.stop_event),
            daemon=True
        )
        self.sse_thread.start()
        print(f"SSE listener started. Session: {self.session_id}")
        return self

    def send_request(self, method: str, params: dict = None) -> dict:
        """Send JSON-RPC request via POST"""
        self.message_id += 1

        message = {
            "jsonrpc": "2.0",
            "id": self.message_id,
            "method": method,
        }
        if params:
            message["params"] = params

        headers = {
            "Content-Type": "application/json",
            "X-API-Key": self.api_key,
            "X-Session-ID": self.session_id,
        }

        resp = requests.post(
            f"{self.base_url}/mcp",
            headers=headers,
            json=message,
            timeout=60
        )
        return resp.json()

    def get_sse_events(self, timeout: float = 0.5) -> list:
        """Get all pending SSE events"""
        events = []
        while True:
            try:
                event = self.event_queue.get(timeout=timeout)
                events.append(event)
                print(f"  SSE Event: {event.get('event', 'message')}")
            except queue.Empty:
                break
        return events

    def close(self):
        """Stop SSE listener"""
        self.stop_event.set()
        if self.sse_thread:
            self.sse_thread.join(timeout=2)
        print("SSE connection closed")


# =============================================================================
# Main
# =============================================================================

def main():
    print("=" * 60)
    print("Create GitHub Issue via SSE Endpoint")
    print("=" * 60)

    # Step 1: Health check
    print("\n" + "-" * 40)
    print("Step 1: Health Check")
    print("-" * 40)
    try:
        resp = requests.get(f"{COLLOID_URL}/health", timeout=10)
        resp.raise_for_status()
        print(f"Gateway status: {resp.json()}")
    except Exception as e:
        print(f"Error: {e}")
        print("\nMake sure Colloid gateway is running:")
        print("  cargo run -p colloid")
        return

    # Step 2: Create client with SSE
    print("\n" + "-" * 40)
    print("Step 2: Connect SSE & Initialize")
    print("-" * 40)

    client = MCPSSEClient(COLLOID_URL, API_KEY)

    try:
        # Start SSE listener
        client.connect_sse()

        # Initialize session
        result = client.send_request("initialize", {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "sse-client", "version": "1.0.0"}
        })

        if "error" in result:
            print(f"Error: {result['error']}")
            return
        print("Session initialized successfully")

        # Check for SSE events
        client.get_sse_events()

        # Step 3: List tools
        print("\n" + "-" * 40)
        print("Step 3: List Available Tools")
        print("-" * 40)

        result = client.send_request("tools/list")

        if "result" in result and "tools" in result["result"]:
            github_tools = [t["name"] for t in result["result"]["tools"] if t["name"].startswith("github:")]
            print(f"Found {len(github_tools)} GitHub tools")

            if "github:issue_write" in github_tools:
                print("  Using: github:issue_write (official server)")
                tool_name = "github:issue_write"
                arguments = {
                    "method": "create",
                    "owner": GITHUB_OWNER,
                    "repo": GITHUB_REPO,
                    "title": ISSUE_TITLE,
                    "body": ISSUE_BODY,
                }
            elif "github:create_issue" in github_tools:
                print("  Using: github:create_issue (community server)")
                tool_name = "github:create_issue"
                arguments = {
                    "owner": GITHUB_OWNER,
                    "repo": GITHUB_REPO,
                    "title": ISSUE_TITLE,
                    "body": ISSUE_BODY,
                }
            else:
                print("ERROR: No issue creation tool found!")
                return
        else:
            print(f"Error listing tools: {result}")
            return

        # Check for SSE events
        client.get_sse_events()

        # Step 4: Create the issue
        print("\n" + "-" * 40)
        print("Step 4: Create GitHub Issue")
        print("-" * 40)

        print(f"\nSending request...")
        print(f"  Tool: {tool_name}")
        print(f"  Owner: {GITHUB_OWNER}")
        print(f"  Repo: {GITHUB_REPO}")
        print(f"  Title: {ISSUE_TITLE}")

        result = client.send_request("tools/call", {
            "name": tool_name,
            "arguments": arguments
        })

        # Check for SSE events during tool call
        print("\nSSE events during tool call:")
        client.get_sse_events(timeout=1.0)

        print("\n" + "-" * 40)
        print("Result")
        print("-" * 40)

        if "error" in result:
            print(f"ERROR: {result['error'].get('message', result['error'])}")
        elif "result" in result and result["result"] is not None:
            content = result["result"].get("content", [])
            for item in content:
                if item.get("type") == "text":
                    text = item.get("text", "")
                    try:
                        parsed = json.loads(text)
                        print(json.dumps(parsed, indent=2))

                        if isinstance(parsed, dict) and "url" in parsed:
                            print(f"\nSUCCESS! Issue created:")
                            print(f"  URL: {parsed['url']}")
                    except json.JSONDecodeError:
                        print(text)
            if not content:
                print(json.dumps(result, indent=2))
        else:
            print(json.dumps(result, indent=2))

    finally:
        client.close()

    print("\n" + "=" * 60)
    print("Done!")
    print("=" * 60)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""
Create GitHub Issue via Colloid MCP Gateway

This is a working example to create a GitHub issue.

Usage:
    python create_github_issue.py

Requirements:
    pip install requests

Make sure:
    1. Colloid gateway is running: cargo run -p colloid
    2. GitHub server is configured in config.yaml with valid GITHUB_TOKEN
"""

import json
import uuid
import requests

# =============================================================================
# Configuration - Modify these values
# =============================================================================
COLLOID_URL = "http://localhost:3001"
API_KEY = "test-api-key-for-development-32chars"

# GitHub Issue Details - CHANGE THESE!
GITHUB_OWNER = "bejono17"          # Repository owner (username or org)
GITHUB_REPO = "book-generator"     # Repository name
ISSUE_TITLE = "Test Issue: Created via Colloid MCP Gateway"
ISSUE_BODY = """## Description
This is a test issue created via Colloid MCP Gateway.

## Details
- Created by: MCP Client Example
- Gateway: Colloid
- Protocol: JSON-RPC 2.0

## Test Checklist
- [ ] Item 1
- [ ] Item 2
- [ ] Item 3
"""
ISSUE_LABELS = ["documentation"]   # Optional labels
ISSUE_ASSIGNEES = []               # Optional assignees (GitHub usernames)

# =============================================================================
# Main Code - Don't modify below unless needed
# =============================================================================

def main():
    session_id = str(uuid.uuid4())
    headers = {
        "Content-Type": "application/json",
        "X-API-Key": API_KEY,
        "X-Session-ID": session_id,
    }

    print("=" * 60)
    print("Create GitHub Issue via Colloid MCP Gateway")
    print("=" * 60)
    print(f"\nGateway URL: {COLLOID_URL}")
    print(f"Session ID: {session_id}")
    print(f"\nTarget: {GITHUB_OWNER}/{GITHUB_REPO}")
    print(f"Title: {ISSUE_TITLE}")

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

    # Step 2: Initialize session
    print("\n" + "-" * 40)
    print("Step 2: Initialize MCP Session")
    print("-" * 40)
    init_request = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "create-issue-client", "version": "1.0.0"}
        }
    }
    resp = requests.post(f"{COLLOID_URL}/mcp", headers=headers, json=init_request, timeout=30)
    result = resp.json()
    if "error" in result:
        print(f"Error: {result['error']}")
        return
    print("Session initialized successfully")

    # Step 3: List tools to verify github server is available
    print("\n" + "-" * 40)
    print("Step 3: Check GitHub Tools Available")
    print("-" * 40)
    list_request = {
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list"
    }
    resp = requests.post(f"{COLLOID_URL}/mcp", headers=headers, json=list_request, timeout=30)
    result = resp.json()

    if "result" in result and "tools" in result["result"]:
        github_tools = [t["name"] for t in result["result"]["tools"] if t["name"].startswith("github:")]
        if github_tools:
            print(f"Found {len(github_tools)} GitHub tools")
            # Check if issue_write is available (official GitHub MCP server)
            if "github:issue_write" in github_tools:
                print("  github:issue_write is available (official server)")
            elif "github:create_issue" in github_tools:
                print("  github:create_issue is available (community server)")
            else:
                print("  WARNING: issue creation tool not found!")
                print(f"  Available tools: {github_tools[:10]}...")
        else:
            print("ERROR: No GitHub tools found!")
            print("Make sure GitHub server is configured in config.yaml")
            return
    else:
        print(f"Error listing tools: {result}")
        return

    # Step 4: Create the issue
    print("\n" + "-" * 40)
    print("Step 4: Create GitHub Issue")
    print("-" * 40)

    # Determine which tool to use based on available tools
    use_official_server = "github:issue_write" in github_tools

    # Build arguments based on server type
    if use_official_server:
        # Official GitHub MCP Server uses issue_write with method parameter
        arguments = {
            "method": "create",
            "owner": GITHUB_OWNER,
            "repo": GITHUB_REPO,
            "title": ISSUE_TITLE,
            "body": ISSUE_BODY,
        }
        if ISSUE_LABELS:
            arguments["labels"] = ISSUE_LABELS
        if ISSUE_ASSIGNEES:
            arguments["assignees"] = ISSUE_ASSIGNEES
        tool_name = "github:issue_write"
    else:
        # Community server uses create_issue
        arguments = {
            "owner": GITHUB_OWNER,
            "repo": GITHUB_REPO,
            "title": ISSUE_TITLE,
            "body": ISSUE_BODY,
        }
        if ISSUE_LABELS:
            arguments["labels"] = ISSUE_LABELS
        if ISSUE_ASSIGNEES:
            arguments["assignees"] = ISSUE_ASSIGNEES
        tool_name = "github:create_issue"

    create_request = {
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": arguments
        }
    }

    print(f"\nSending request to create issue...")
    print(f"  Owner: {GITHUB_OWNER}")
    print(f"  Repo: {GITHUB_REPO}")
    print(f"  Title: {ISSUE_TITLE}")

    resp = requests.post(f"{COLLOID_URL}/mcp", headers=headers, json=create_request, timeout=60)
    result = resp.json()

    print("\n" + "-" * 40)
    print("Result")
    print("-" * 40)

    if "error" in result:
        print(f"ERROR: {result['error'].get('message', result['error'])}")
        print("\nPossible causes:")
        print("  1. Invalid GITHUB_TOKEN in config.yaml")
        print("  2. No permission to create issues in this repo")
        print("  3. Repository doesn't exist")
    elif "result" in result and result["result"] is not None:
        content = result["result"].get("content", [])
        for item in content:
            if item.get("type") == "text":
                text = item.get("text", "")
                try:
                    # Try to parse as JSON
                    parsed = json.loads(text)
                    print(json.dumps(parsed, indent=2))

                    # Extract useful info
                    if isinstance(parsed, dict):
                        if "html_url" in parsed:
                            print(f"\n SUCCESS! Issue created:")
                            print(f"   URL: {parsed['html_url']}")
                            print(f"   Number: #{parsed.get('number', 'N/A')}")
                except json.JSONDecodeError:
                    print(text)
        if not content:
            print("Result returned but no content. Full response:")
            print(json.dumps(result, indent=2))
    else:
        print("Full response:")
        print(json.dumps(result, indent=2))

    print("\n" + "=" * 60)
    print("Done!")
    print("=" * 60)


if __name__ == "__main__":
    main()

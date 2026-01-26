# MCP Client Examples

Example clients for interacting with Colloid MCP Gateway.

## Directory Structure

```
examples/
├── basic/           # Basic MCP client examples
│   ├── mcp_client.py        # Sync Python client
│   ├── mcp_client_async.py  # Async Python client
│   └── mcp_client.sh        # Shell/curl client
├── github/          # GitHub MCP integration examples
│   ├── create_github_issue.py      # Create issue (HTTP)
│   └── create_github_issue_sse.py  # Create issue (SSE)
└── nba/             # NBA MCP server examples
    ├── config.example.yaml  # Gateway configuration
    ├── client.py    # Python client
    └── client.sh    # Shell client
```

## Prerequisites

1. Start the Colloid gateway:
   ```bash
   cargo run -p colloid
   ```

2. Make sure the echo server container is built (for testing):
   ```bash
   docker build -t mcp-echo-server:latest tests/mcp-echo-server/
   ```

## Configuration

Set environment variables to customize:

| Variable | Default | Description |
|----------|---------|-------------|
| `COLLOID_URL` | `http://localhost:3001` | Gateway URL |
| `COLLOID_API_KEY` | `dev-key-not-for-production-minimum-32-chars` | API key |

Example:
```bash
export COLLOID_URL=http://gateway.example.com:3001
export COLLOID_API_KEY=your-api-key
```

## Authentication

The gateway uses `X-API-Key` header for authentication:

```bash
curl -H "X-API-Key: your-api-key" http://localhost:3001/mcp
```

---

## Basic Examples

Basic MCP client examples demonstrating core functionality.

### Shell (curl)

```bash
cd basic
chmod +x mcp_client.sh
./mcp_client.sh
```

### Python (Sync)

```bash
pip install requests
python basic/mcp_client.py
```

### Python (Async)

```bash
pip install aiohttp
python basic/mcp_client_async.py
```

---

## GitHub Examples

GitHub MCP integration examples for creating issues.

### Create Issue (HTTP)

```bash
pip install requests
python github/create_github_issue.py
```

### Create Issue (SSE)

```bash
pip install aiohttp
python github/create_github_issue_sse.py
```

---

## NBA Examples

Examples for using the [NBA MCP Server](https://github.com/obinopaul/nba-mcp-server) with Colloid.

### Setup NBA MCP Server

```bash
# Clone the NBA MCP server
git clone https://github.com/obinopaul/nba-mcp-server.git
cd nba-mcp-server

# Install dependencies
pip install -r requirements.txt

# Copy and update the config
# cp examples/nba/config.example.yaml examples/nba/config.yaml
# Update the path in nba/config.yaml
# Then start Colloid with NBA config
cd /path/to/colloid
cargo run -p colloid -- --config examples/nba/config.yaml
```

### Python Client

```bash
pip install requests
python nba/client.py
```

### Shell Script

```bash
cd nba
chmod +x client.sh

# Run all examples
./client.sh

# Get today's scoreboard
./client.sh scoreboard

# Get box score for a game
./client.sh boxscore 0022400123

# Get player info (LeBron James)
./client.sh player 2544

# Get team game log (Lakers)
./client.sh team Lakers 2024-25

# Get current standings
./client.sh standings
```

### Available NBA Tools

| Tool | Description |
|------|-------------|
| `nba:nba_live_scoreboard` | Today's NBA scoreboard with game IDs, scores |
| `nba:nba_live_boxscore` | Real-time box score for a game |
| `nba:nba_live_play_by_play` | Live play-by-play actions |
| `nba:nba_common_player_info` | Player biographical data |
| `nba:nba_player_career_stats` | Player career statistics |
| `nba:nba_team_game_logs_by_name` | Team game logs by name |
| `nba:nba_team_standings` | Current NBA standings |
| `nba:nba_list_active_players` | List all active NBA players |
| `nba:nba_list_todays_games` | Get games for a specific date |
| `nba:nba_fetch_game_results` | Get game results for a team |
| `nba:nba_team_stats_by_name` | Get team stats by name |
| `nba:nba_all_teams_stats` | Get all teams stats |
| `nba:nba_player_game_logs` | Get player game logs |

### Common IDs

**Player IDs:**
- LeBron James: `2544`
- Stephen Curry: `201939`
- Kevin Durant: `201142`
- Giannis Antetokounmpo: `203507`

**Team Names:**
- `Lakers`, `Warriors`, `Celtics`, `Heat`
- Or full names: `Los Angeles Lakers`, `Golden State Warriors`

---

## MCP Protocol Overview

### JSON-RPC Request Format

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "server_id:tool_name",
    "arguments": {}
  }
}
```

### Tool Naming Convention

Tools are namespaced by server ID:
- `echo:echo` - Echo tool on the echo server
- `github:create_issue` - Create issue on GitHub server
- `nba:nba_live_scoreboard` - NBA scoreboard tool

### Common Methods

| Method | Description |
|--------|-------------|
| `initialize` | Initialize MCP session |
| `tools/list` | List all available tools |
| `tools/call` | Call a specific tool |
| `resources/list` | List available resources |
| `resources/read` | Read a resource |

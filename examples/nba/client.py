#!/usr/bin/env python3
"""
NBA MCP Client Example for Colloid Gateway

This client demonstrates how to use the NBA MCP Server through Colloid Gateway.
NBA MCP Server: https://github.com/obinopaul/nba-mcp-server

Available tools:
  - nba:nba_live_scoreboard       - Get today's NBA scoreboard
  - nba:nba_live_boxscore         - Get box score for a specific game
  - nba:nba_live_play_by_play     - Get play-by-play for a game
  - nba:nba_common_player_info    - Get player biographical data
  - nba:nba_player_career_stats   - Get player career statistics
  - nba:nba_team_standings        - Get current NBA standings
  - nba:nba_team_game_logs_by_name - Get team game logs by name
  - nba:nba_list_active_players   - List all active NBA players
  - nba:nba_list_todays_games     - Get games for a specific date
  - nba:nba_fetch_game_results    - Get game results for a team
  - nba:nba_team_stats_by_name    - Get team stats by name
  - nba:nba_all_teams_stats       - Get all teams stats
  - nba:nba_player_game_logs      - Get player game logs

Usage:
    python nba_client.py

Requirements:
    pip install requests

Configuration:
    Set environment variables:
    - COLLOID_URL: Gateway URL (default: http://localhost:3001)
    - COLLOID_API_KEY: API key for authentication
"""

import json
import os
import sys
from typing import Any, Optional

import requests

# Configuration
COLLOID_URL = os.getenv("COLLOID_URL", "http://localhost:3001")
API_KEY = os.getenv("COLLOID_API_KEY", "dev-key-not-for-production-minimum-32-chars")


class NBAClient:
    """NBA MCP client for Colloid Gateway."""

    def __init__(self, base_url: str, api_key: str):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.request_id = 0

    def _headers(self) -> dict:
        """Get request headers."""
        return {
            "Content-Type": "application/json",
            "Accept": "application/json",
            "X-API-Key": self.api_key,
        }

    def _next_id(self) -> int:
        """Get next request ID."""
        self.request_id += 1
        return self.request_id

    def _call_tool(self, tool_name: str, arguments: Optional[dict] = None) -> dict:
        """Call an NBA tool via Colloid Gateway."""
        request = {
            "jsonrpc": "2.0",
            "id": self._next_id(),
            "method": "tools/call",
            "params": {
                "name": f"nba:{tool_name}",
                "arguments": arguments or {},
            },
        }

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

    def list_tools(self) -> list:
        """List available NBA tools."""
        request = {
            "jsonrpc": "2.0",
            "id": self._next_id(),
            "method": "tools/list",
        }
        response = requests.post(
            f"{self.base_url}/mcp",
            headers=self._headers(),
            json=request,
            timeout=30,
        )
        response.raise_for_status()
        result = response.json()
        if "result" in result and "tools" in result["result"]:
            # Filter NBA tools only
            return [t for t in result["result"]["tools"] if t["name"].startswith("nba:")]
        return []

    # ========================================
    # NBA Live Data Tools
    # ========================================

    def get_live_scoreboard(self) -> dict:
        """
        Get today's NBA scoreboard.

        Returns game IDs, start times, scores, and broadcast details
        for all games today.
        """
        return self._call_tool("nba_live_scoreboard")

    def get_live_boxscore(self, game_id: str) -> dict:
        """
        Get real-time box score for a specific game.

        Args:
            game_id: NBA game ID (e.g., "0022400123")

        Returns detailed player and team statistics.
        """
        return self._call_tool("nba_live_boxscore", {"game_id": game_id})

    def get_play_by_play(self, game_id: str) -> dict:
        """
        Get live play-by-play actions for a specific game.

        Args:
            game_id: NBA game ID (e.g., "0022400123")

        Returns scoring plays, fouls, timeouts, substitutions.
        """
        return self._call_tool("nba_live_play_by_play", {"game_id": game_id})

    # ========================================
    # Player Data Tools
    # ========================================

    def get_player_info(self, player_id: str) -> dict:
        """
        Get player biographical data.

        Args:
            player_id: NBA player ID (e.g., "2544" for LeBron James)
        """
        return self._call_tool("nba_common_player_info", {"player_id": player_id})

    def get_player_career_stats(self, player_id: str) -> dict:
        """
        Get player career statistics.

        Args:
            player_id: NBA player ID (e.g., "2544" for LeBron James)
        """
        return self._call_tool("nba_player_career_stats", {"player_id": player_id})

    # ========================================
    # Team Data Tools
    # ========================================

    def get_team_game_log(self, team_name: str, season: str, season_type: str = "Regular Season") -> dict:
        """
        Get team game logs by team name.

        Args:
            team_name: NBA team name (e.g., "Lakers", "Los Angeles Lakers")
            season: Season string (e.g., "2024-25")
            season_type: "Regular Season", "Playoffs", etc.
        """
        return self._call_tool("nba_team_game_logs_by_name", {
            "team_name": team_name,
            "season": season,
            "season_type": season_type
        })

    def get_standings(self, season: Optional[str] = None, season_type: str = "Regular Season") -> dict:
        """
        Get current NBA standings.

        Args:
            season: Season string (e.g., "2024-25"), defaults to current
            season_type: "Regular Season", "Playoffs", etc.
        """
        args = {"season_type": season_type}
        if season:
            args["season"] = season
        return self._call_tool("nba_team_standings", args)


def print_json(data: Any, indent: int = 2) -> None:
    """Pretty print JSON data."""
    print(json.dumps(data, indent=indent))


def print_section(title: str) -> None:
    """Print section header."""
    print("\n" + "=" * 60)
    print(f" {title}")
    print("=" * 60)


def main():
    """Main entry point."""
    print_section("NBA MCP Client Example for Colloid Gateway")
    print(f"\nConnecting to: {COLLOID_URL}")
    print(f"API Key: {API_KEY[:20]}...")

    client = NBAClient(COLLOID_URL, API_KEY)

    # 1. Health check
    print_section("1. Gateway Health Check")
    try:
        health = client.health_check()
        print_json(health)
    except requests.exceptions.ConnectionError:
        print("ERROR: Cannot connect to Colloid Gateway")
        print("\nMake sure Colloid is running:")
        print("  cargo run -p colloid -- --config examples/config.nba.yaml")
        sys.exit(1)
    except Exception as e:
        print(f"ERROR: {e}")
        sys.exit(1)

    # 2. List NBA tools
    print_section("2. Available NBA Tools")
    try:
        tools = client.list_tools()
        if tools:
            for tool in tools:
                desc = tool.get("description", "No description")
                # Truncate long descriptions
                if len(desc) > 60:
                    desc = desc[:57] + "..."
                print(f"  - {tool['name']}: {desc}")
        else:
            print("  No NBA tools found.")
            print("\n  Make sure NBA MCP server is configured in config.yaml")
            print("  See: examples/config.nba.yaml")
            sys.exit(1)
    except Exception as e:
        print(f"ERROR: {e}")
        sys.exit(1)

    # 3. Get live scoreboard
    print_section("3. NBA Live Scoreboard (Today's Games)")
    try:
        result = client.get_live_scoreboard()
        if "result" in result:
            print_json(result["result"])
        elif "error" in result:
            print(f"Error: {result['error']}")
        else:
            print_json(result)
    except Exception as e:
        print(f"ERROR: {e}")

    # 4. Get standings
    print_section("4. NBA Standings")
    try:
        result = client.get_standings()
        if "result" in result:
            print_json(result["result"])
        elif "error" in result:
            print(f"Error: {result['error']}")
        else:
            print_json(result)
    except Exception as e:
        print(f"ERROR: {e}")

    # 5. Example: Get box score (requires a valid game_id)
    print_section("5. Box Score Example")
    print("To get a box score, you need a valid game_id from the scoreboard.")
    print("\nExample usage:")
    print('  result = client.get_live_boxscore("0022400123")')
    print('  result = client.get_play_by_play("0022400123")')

    # 6. Example: Get player info
    print_section("6. Player Info Example")
    print("To get player info, use an NBA player_id.")
    print("\nCommon player IDs:")
    print("  - LeBron James: 2544")
    print("  - Stephen Curry: 201939")
    print("  - Kevin Durant: 201142")
    print("  - Giannis Antetokounmpo: 203507")
    print("\nExample usage:")
    print('  result = client.get_player_info("2544")')
    print('  result = client.get_player_career_stats("2544")')

    # 7. Example: Get team game log
    print_section("7. Team Game Log Example")
    print("To get team game logs, use an NBA team_id.")
    print("\nCommon team IDs:")
    print("  - Los Angeles Lakers: 1610612747")
    print("  - Golden State Warriors: 1610612744")
    print("  - Boston Celtics: 1610612738")
    print("  - Miami Heat: 1610612748")
    print("\nExample usage:")
    print('  result = client.get_team_game_log("1610612747")')

    print_section("Done!")
    print("\nFor more examples, see:")
    print("  - examples/config.nba.yaml (configuration)")
    print("  - examples/nba_client.sh (shell script)")


if __name__ == "__main__":
    main()

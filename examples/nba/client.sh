#!/bin/bash
#
# NBA MCP Client Example for Colloid Gateway (Shell/curl)
#
# This script demonstrates how to use the NBA MCP Server through Colloid Gateway.
# NBA MCP Server: https://github.com/obinopaul/nba-mcp-server
#
# Usage:
#   chmod +x nba_client.sh
#   ./nba_client.sh
#
# Requirements:
#   - curl
#   - jq (for JSON formatting)
#
# Configuration:
#   export COLLOID_URL=http://localhost:3001
#   export COLLOID_API_KEY=your-api-key

set -e

# Configuration
COLLOID_URL="${COLLOID_URL:-http://localhost:3001}"
API_KEY="${COLLOID_API_KEY:-dev-key-not-for-production-minimum-32-chars}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Request ID counter
REQUEST_ID=0

# Print section header
print_section() {
    echo ""
    echo -e "${BLUE}============================================================${NC}"
    echo -e "${BLUE} $1${NC}"
    echo -e "${BLUE}============================================================${NC}"
}

# Print success message
print_success() {
    echo -e "${GREEN}$1${NC}"
}

# Print error message
print_error() {
    echo -e "${RED}ERROR: $1${NC}"
}

# Print info message
print_info() {
    echo -e "${YELLOW}$1${NC}"
}

# Get next request ID
next_id() {
    REQUEST_ID=$((REQUEST_ID + 1))
    echo $REQUEST_ID
}

# Call NBA tool via Colloid Gateway
call_nba_tool() {
    local tool_name=$1
    local arguments=${2:-'{}'}
    local id=$(next_id)

    curl -s -X POST "${COLLOID_URL}/mcp" \
        -H "Content-Type: application/json" \
        -H "X-API-Key: ${API_KEY}" \
        -d "{
            \"jsonrpc\": \"2.0\",
            \"id\": ${id},
            \"method\": \"tools/call\",
            \"params\": {
                \"name\": \"nba:${tool_name}\",
                \"arguments\": ${arguments}
            }
        }"
}

# List tools
list_tools() {
    local id=$(next_id)

    curl -s -X POST "${COLLOID_URL}/mcp" \
        -H "Content-Type: application/json" \
        -H "X-API-Key: ${API_KEY}" \
        -d "{
            \"jsonrpc\": \"2.0\",
            \"id\": ${id},
            \"method\": \"tools/list\"
        }"
}

# Health check
health_check() {
    curl -s "${COLLOID_URL}/health" \
        -H "X-API-Key: ${API_KEY}"
}

# Main script
main() {
    print_section "NBA MCP Client Example for Colloid Gateway"
    echo ""
    echo "Gateway URL: ${COLLOID_URL}"
    echo "API Key: ${API_KEY:0:20}..."

    # Check if jq is available
    if ! command -v jq &> /dev/null; then
        print_error "jq is not installed. Output will not be formatted."
        print_info "Install jq: brew install jq (macOS) or apt install jq (Linux)"
        JQ_CMD="cat"
    else
        JQ_CMD="jq ."
    fi

    # 1. Health check
    print_section "1. Gateway Health Check"
    HEALTH=$(health_check)
    if [ $? -ne 0 ]; then
        print_error "Cannot connect to Colloid Gateway"
        echo ""
        echo "Make sure Colloid is running:"
        echo "  cargo run -p colloid -- --config examples/config.nba.yaml"
        exit 1
    fi
    echo "$HEALTH" | $JQ_CMD
    print_success "Gateway is healthy!"

    # 2. List NBA tools
    print_section "2. List Available NBA Tools"
    TOOLS=$(list_tools)
    if command -v jq &> /dev/null; then
        echo "$TOOLS" | jq '.result.tools[] | select(.name | startswith("nba:")) | {name, description}'
    else
        echo "$TOOLS"
    fi

    # 3. Get live scoreboard
    print_section "3. NBA Live Scoreboard (Today's Games)"
    print_info "Fetching today's NBA games..."
    SCOREBOARD=$(call_nba_tool "nba_live_scoreboard")
    echo "$SCOREBOARD" | $JQ_CMD

    # 4. Get standings
    print_section "4. NBA Standings"
    print_info "Fetching current NBA standings..."
    STANDINGS=$(call_nba_tool "nba_team_standings")
    echo "$STANDINGS" | $JQ_CMD

    # 5. Examples
    print_section "5. More Examples"
    echo ""
    echo "Get box score for a game:"
    echo -e "${YELLOW}  ./nba_client.sh boxscore 0022400123${NC}"
    echo ""
    echo "Get play-by-play for a game:"
    echo -e "${YELLOW}  ./nba_client.sh playbyplay 0022400123${NC}"
    echo ""
    echo "Get player info (LeBron James = 2544):"
    echo -e "${YELLOW}  ./nba_client.sh player 2544${NC}"
    echo ""
    echo "Get team game log (Lakers = 1610612747):"
    echo -e "${YELLOW}  ./nba_client.sh team 1610612747${NC}"

    print_section "Done!"
}

# Handle command line arguments
case "${1:-}" in
    boxscore)
        if [ -z "${2:-}" ]; then
            print_error "Usage: $0 boxscore <game_id>"
            exit 1
        fi
        print_section "Box Score for Game: $2"
        call_nba_tool "nba_live_boxscore" "{\"game_id\": \"$2\"}" | jq .
        ;;
    playbyplay)
        if [ -z "${2:-}" ]; then
            print_error "Usage: $0 playbyplay <game_id>"
            exit 1
        fi
        print_section "Play-by-Play for Game: $2"
        call_nba_tool "nba_live_play_by_play" "{\"game_id\": \"$2\"}" | jq .
        ;;
    player)
        if [ -z "${2:-}" ]; then
            print_error "Usage: $0 player <player_id>"
            echo ""
            echo "Common player IDs:"
            echo "  - LeBron James: 2544"
            echo "  - Stephen Curry: 201939"
            echo "  - Kevin Durant: 201142"
            exit 1
        fi
        print_section "Player Info: $2"
        call_nba_tool "nba_common_player_info" "{\"player_id\": \"$2\"}" | jq .
        print_section "Player Career Stats: $2"
        call_nba_tool "nba_player_career_stats" "{\"player_id\": \"$2\"}" | jq .
        ;;
    team)
        if [ -z "${2:-}" ]; then
            print_error "Usage: $0 team <team_name> [season]"
            echo ""
            echo "Examples:"
            echo "  ./nba_client.sh team Lakers 2024-25"
            echo "  ./nba_client.sh team \"Golden State Warriors\" 2024-25"
            exit 1
        fi
        SEASON="${3:-2024-25}"
        print_section "Team Game Log: $2 (Season: $SEASON)"
        call_nba_tool "nba_team_game_logs_by_name" "{\"team_name\": \"$2\", \"season\": \"$SEASON\", \"season_type\": \"Regular Season\"}" | jq .
        ;;
    standings)
        print_section "NBA Standings"
        call_nba_tool "nba_team_standings" | jq .
        ;;
    scoreboard)
        print_section "NBA Live Scoreboard"
        call_nba_tool "nba_live_scoreboard" | jq .
        ;;
    *)
        main
        ;;
esac

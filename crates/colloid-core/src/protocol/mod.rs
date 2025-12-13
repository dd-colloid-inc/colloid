//! MCP protocol types based on JSON-RPC 2.0.

mod jsonrpc;
mod mcp;

pub use jsonrpc::*;
pub use mcp::*;

/// Standard JSON-RPC error codes.
pub mod error_codes {
    pub const PARSE_ERROR: i32 = -32700;
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL_ERROR: i32 = -32603;
    pub const SERVER_NOT_INITIALIZED: i32 = -32002;

    // Colloid-specific (-32100 to -32199)
    pub const SESSION_NOT_FOUND: i32 = -32100;
    pub const SERVER_NOT_FOUND: i32 = -32101;
    pub const TOOL_NOT_FOUND: i32 = -32102;
    pub const AUTHORIZATION_DENIED: i32 = -32103;
    pub const RATE_LIMITED: i32 = -32104;
    pub const TIMEOUT: i32 = -32105;
    pub const CIRCUIT_OPEN: i32 = -32106;
    pub const VALIDATION_ERROR: i32 = -32107;
}

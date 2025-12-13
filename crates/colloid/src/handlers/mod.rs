//! HTTP request handlers.

pub mod config;
pub mod health;
pub mod mcp;
pub mod metrics;
pub mod servers;
pub mod sse;
pub mod ui;
pub mod workflow;

pub use config::{client_config, list_clients};
pub use health::health_handler;
pub use mcp::mcp_handler;
pub use metrics::metrics_handler;
pub use servers::list_servers;
pub use sse::sse_handler;
pub use ui::ui_handler;
pub use workflow::WorkflowRegistry;

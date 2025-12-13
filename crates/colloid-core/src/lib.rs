//! Core protocol types and transport for Colloid.

pub mod error;
pub mod filter;
pub mod inspection;
pub mod protocol;
pub mod router;
pub mod session;
pub mod transport;
pub mod validation;
pub mod workflow;

pub use error::{CoreError, Result};
pub use filter::{
    FilterAction, FilterContext, FilterPipeline, PolicyAction, PolicyFilter, PolicyRule,
    RedactionFilter, RequestFilter, ResponseFilter,
};
pub use inspection::{
    InspectionConfig, InspectionContext, InspectionEngine, InspectionEngineBuilder,
    InspectionMetrics, InspectionPolicy, InspectionResult,
};
pub use protocol::*;
pub use router::ToolRouter;
pub use session::{Session, SessionId, SessionManager};
pub use transport::Transport;
pub use validation::{InputValidator, ValidationConfig};
pub use workflow::{execution_order, StepResult, Workflow, WorkflowContext, WorkflowStep};

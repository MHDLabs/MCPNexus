//! Shared, headless MCPNexus runtime primitives.
pub mod accessibility;
pub mod config;
pub mod daemon;
pub mod engines;
pub mod firefox;
pub mod ipc;
pub mod logging;
pub mod mcp;
pub mod registry;
pub mod relay;
pub mod sway;

pub use config::{AppConfig, AppPaths, SecurityConfig, SecurityMode};
pub use daemon::{DaemonError, run_daemon};
pub use ipc::{IpcAction, IpcRequest, IpcResponse, request};
pub use registry::{ToolDefinition, ToolRegistry, ToolState};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

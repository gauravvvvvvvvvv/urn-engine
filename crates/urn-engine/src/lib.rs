// SPDX-License-Identifier: MPL-2.0
#![forbid(unsafe_code)]
//! Embedding API for Urn Engine. Engine sessions and native surfaces live on the
//! host event-loop thread. Host callbacks can wake that thread from other threads.

use std::fmt;

mod api;
#[cfg(feature = "local-debugger")]
mod debugger;
#[cfg(feature = "local-debugger")]
mod document_inspector;
#[cfg(feature = "local-debugger")]
pub use debugger::DebugAction;
pub use api::*;
#[cfg(any(test, all(windows, feature = "servo-backend")))]
mod dom_outline;

#[cfg(all(feature = "servo-backend", windows))]
mod servo_backend;
#[cfg(all(feature = "servo-backend", windows))]
mod profile;
#[cfg(all(feature = "servo-backend", windows))]
pub use servo_backend::{start_offscreen, start_windowed};

/// Dispatch Servo's own content-process IPC bootstrap before initializing the host.
#[cfg(all(windows, feature = "servo-multiprocess"))]
pub use servo::run_content_process;

/// The version of the experimental engine API.
pub const API_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineError {
    Unsupported,
    BackendUnavailable,
    BackendBusy,
    BackendFailed(&'static str),
    InvalidView(ViewId),
    InvalidViewport,
    InvalidInput,
    InvalidUrl,
    NavigationDenied,
    HistoryUnavailable,
    HiddenView,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("operation is not supported"),
            Self::BackendUnavailable => f.write_str("no engine backend is available"),
            Self::BackendBusy => {
                f.write_str("an engine session has already initialized in this process")
            }
            Self::BackendFailed(operation) => {
                write!(f, "browser backend failed during {operation}")
            }
            Self::InvalidView(id) => write!(f, "unknown WebView {}", id.get()),
            Self::InvalidViewport => f.write_str("viewport dimensions or scale are invalid"),
            Self::InvalidInput => f.write_str("input event coordinates are invalid"),
            Self::InvalidUrl => f.write_str("invalid URL"),
            Self::NavigationDenied => f.write_str("navigation denied by engine policy"),
            Self::HistoryUnavailable => f.write_str("no page in that history direction"),
            Self::HiddenView => f.write_str("the WebView is hidden"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Original single-navigation interface, retained for existing callers.
/// New embedders should use [Session].
pub trait Engine {
    fn navigate(&mut self, url: &str) -> Result<(), EngineError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_error_is_explicit() {
        assert_eq!(
            EngineError::BackendUnavailable.to_string(),
            "no engine backend is available"
        );
    }
}

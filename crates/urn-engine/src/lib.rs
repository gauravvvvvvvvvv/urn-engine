// SPDX-License-Identifier: MPL-2.0
#![forbid(unsafe_code)]
//! Provisional embedding boundary. No rendering backend is implemented.

use std::fmt;

/// The version of the experimental engine API.
pub const API_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineError {
    Unsupported,
    BackendUnavailable,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("operation is not supported"),
            Self::BackendUnavailable => f.write_str("no engine backend is available"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Initial navigation boundary; the eventual backend owns URL parsing,
/// origin validation, network policy, and navigation lifecycle.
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

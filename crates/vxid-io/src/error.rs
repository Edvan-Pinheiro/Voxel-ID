//! Error type of every import / export operation.

use thiserror::Error;

/// Result alias used throughout the crate.
pub type IoResult<T> = Result<T, IoError>;

/// Errors produced by importers and exporters.
///
/// Importers never panic on malformed input: every inconsistency is reported
/// through one of these variants.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IoError {
    /// The format does not support the requested direction
    /// (e.g. importing a `.glb`).
    #[error("{format}: {operation} is not supported")]
    Unsupported {
        /// Format name.
        format: &'static str,
        /// `"import"` or `"export"`.
        operation: &'static str,
    },
    /// The input ended before a complete structure could be read.
    #[error("{format}: unexpected end of data")]
    Truncated {
        /// Format name.
        format: &'static str,
    },
    /// The input is structurally invalid.
    #[error("{format}: invalid data: {message}")]
    Invalid {
        /// Format name.
        format: &'static str,
        /// Human readable description.
        message: String,
    },
    /// The file declares a version this build cannot read.
    #[error("{format}: unsupported version {version}")]
    UnsupportedVersion {
        /// Format name.
        format: &'static str,
        /// Version found in the file.
        version: u32,
    },
    /// Image decoding / encoding failure.
    #[error("image: {0}")]
    Image(String),
    /// (De)compression failure.
    #[error("compression: {0}")]
    Compression(String),
    /// (De)serialization failure.
    #[error("serialization: {0}")]
    Serialization(String),
    /// A referenced entity (clip, bone …) does not exist.
    #[error("{0} not found")]
    NotFound(String),
    /// The operation would exceed a safety limit (huge scenes, decompression bombs …).
    #[error("{format}: limit exceeded: {message}")]
    LimitExceeded {
        /// Format name.
        format: &'static str,
        /// What limit was hit.
        message: String,
    },
}

impl IoError {
    /// Shorthand for [`IoError::Invalid`].
    pub fn invalid(format: &'static str, message: impl Into<String>) -> Self {
        IoError::Invalid {
            format,
            message: message.into(),
        }
    }

    /// Shorthand for [`IoError::LimitExceeded`].
    pub fn limit(format: &'static str, message: impl Into<String>) -> Self {
        IoError::LimitExceeded {
            format,
            message: message.into(),
        }
    }
}

impl From<image::ImageError> for IoError {
    fn from(e: image::ImageError) -> Self {
        IoError::Image(e.to_string())
    }
}

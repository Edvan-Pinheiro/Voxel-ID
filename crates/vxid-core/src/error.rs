//! Error types shared by the core layer.

use thiserror::Error;

/// Result alias for core operations.
pub type CoreResult<T> = Result<T, CoreError>;

/// Errors produced by core domain operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// A requested volume size is zero or above [`crate::voxel::MAX_DIMENSION`].
    #[error("invalid model size {0}x{1}x{2}")]
    InvalidSize(u32, u32, u32),
    /// A coordinate is outside of the model bounds.
    #[error("coordinate out of bounds: ({0}, {1}, {2})")]
    OutOfBounds(i32, i32, i32),
    /// Generic "entity not found" error (bones, clips, groups ...).
    #[error("{0} not found")]
    NotFound(&'static str),
}

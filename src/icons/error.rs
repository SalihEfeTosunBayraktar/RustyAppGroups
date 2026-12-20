use thiserror::Error;

/// Icon pipeline failure; `Clone` so one result can be shared by several waiters.
#[derive(Debug, Clone, Error)]
pub enum IconError {
    #[error("icon source not found: {0}")]
    NotFound(String),

    #[error("icon extraction timed out: {0}")]
    Timeout(String),

    #[error("icon extraction produced no image: {0}")]
    Empty(String),

    #[error("windows error: {0}")]
    Windows(String),

    #[error("icon worker unavailable")]
    WorkerGone,

    #[error("cache error: {0}")]
    Cache(String),
}

impl From<windows::core::Error> for IconError {
    fn from(err: windows::core::Error) -> Self {
        Self::Windows(err.to_string())
    }
}

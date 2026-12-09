use thiserror::Error;

#[derive(Debug, Error)]
pub enum EsiError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("ESI error (status {status}): {message}")]
    Esi { status: u16, message: String },

    #[error("Rate limit exceeded: {remain} errors remain, reset in {reset}s")]
    RateLimit { remain: u32, reset: u32 },

    #[error("Deserialization error: {0}")]
    Deserialize(#[from] serde_json::Error),

    /// Retries of a 420 or a 5xx ran out. `status` is the last one, which says whether ESI was
    /// failing or limiting.
    #[error("Max retries exceeded (last status {status})")]
    Throttle { status: u16 },

    #[error("Invalid URL: {0}")]
    Url(#[from] url::ParseError),

    #[error("ESI answered 304 to a request without an ETag")]
    UnexpectedNotModified,

    #[error("a page task failed: {0}")]
    Task(String),

    /// The page said there are more pages than [`MOST_PAGES`](super::MOST_PAGES).
    #[error(
        "ESI said there are {pages} pages, more than the {} any listing is believed to have",
        super::MOST_PAGES
    )]
    TooManyPages { pages: u64 },
}

impl EsiError {
    /// Whether this is ESI's answer for something that does not exist.
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Esi { status: 404, .. })
    }

    /// Whether ESI did not answer: its retries ran out on server errors, or on connections that
    /// dropped or timed out. A 420 or any other answer, refusals included, is an answer.
    pub fn is_unanswered(&self) -> bool {
        match self {
            Self::Http(_) => true,
            Self::Throttle { status } => *status >= 500,
            _ => false,
        }
    }
}

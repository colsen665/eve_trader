use std::path::PathBuf;
use thiserror::Error;

/// Why the static data could not be downloaded, extracted, or read back from disk.
#[derive(Debug, Error)]
pub enum StaticDataError {
    #[error("downloading the static data archive failed: {}", with_sources(.0))]
    Download(#[from] reqwest::Error),

    /// The archive, a file in it, or a line of one is over the limit the download sets for it.
    #[error("{what} is over the limit of {limit} bytes")]
    TooLarge { what: String, limit: u64 },

    #[error("the static data archive could not be opened: {0}")]
    Archive(#[from] zip::result::ZipError),

    #[error("{file} in the static data archive: {source}")]
    ArchiveFile {
        file: &'static str,
        source: zip::result::ZipError,
    },

    #[error("{file} in the static data archive, line {line}: {source}")]
    Record {
        file: &'static str,
        line: usize,
        source: serde_json::Error,
    },

    #[error("the static data text is damaged: {0}")]
    Text(serde_json::Error),

    #[error("the static data text is version {found}, and this build reads version {expected}")]
    Version { found: u32, expected: u32 },

    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("{}: {source}", path.display())]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
}

/// The error's text followed by those of its sources. reqwest leaves the cause out of its own
/// text, such as a timeout or a refused `http://` address.
fn with_sources(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

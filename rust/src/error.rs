use thiserror::Error;

/// Errors returned by the Terract core.
#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("FTP server error: {0}")]
    Ftp(String),

    #[error("bridge (Android/Kotlin) error: {0}")]
    Bridge(String),

    #[error("servers are already running")]
    AlreadyRunning,

    #[error("port error: {0}")]
    Port(String),

    #[error("failed to generate token: {0}")]
    Token(#[from] getrandom::Error),

    #[error("failed to start the tokio runtime: {0}")]
    Runtime(#[source] std::io::Error),
}

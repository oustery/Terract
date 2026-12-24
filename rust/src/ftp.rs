use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use libunftp::options::Shutdown;
use libunftp::ServerBuilder;
use unftp_core::auth::{AuthenticationError, Authenticator, Credentials, Principal};
use unftp_sbe_fs::Filesystem;

/// Per-server state of the FTP side.
pub struct FtpState {
    pub root: PathBuf,
    pub token: String,
}

/// Accepts any non-empty username as long as the password equals the access
/// token (the token is the only secret). Using a strict username would just
/// trip up FTP clients that auto-fill one.
#[derive(Debug)]
struct TokenAuthenticator {
    token: String,
}

#[async_trait]
impl Authenticator for TokenAuthenticator {
    async fn authenticate(
        &self,
        username: &str,
        creds: &Credentials,
    ) -> Result<Principal, AuthenticationError> {
        if username.is_empty() {
            return Err(AuthenticationError::BadUser);
        }
        let authorized = creds
            .password
            .as_deref()
            .is_some_and(|p| crate::constant_time_eq(p, &self.token));
        if authorized {
            Ok(Principal {
                username: username.to_string(),
            })
        } else {
            Err(AuthenticationError::BadPassword)
        }
    }
}

/// Runs the FTP server on `addr` until the shutdown indicator fires.
///
/// Storage is `unftp_sbe_fs::Filesystem` chrooted to the app directory, so
/// no FTP operation can escape it. The user has no home (DefaultUser), which
/// means the whole root is the session base.
pub async fn serve(
    state: Arc<FtpState>,
    addr: String,
    shutdown_rx: tokio::sync::oneshot::Receiver<Shutdown>,
) {
    let root = state.root.clone();
    let token = state.token.clone();
    let builder = ServerBuilder::new(Box::new(move || {
        Filesystem::new(root.clone()).unwrap_or_else(|e| {
            panic!("terract: cannot open FTP root {}: {e}", root.display())
        })
    }))
    .authenticator(Arc::new(TokenAuthenticator { token }))
    .greeting("Terract FTP")
    .passive_ports(50_000..=65_535)
    .idle_session_timeout(600)
    .shutdown_indicator(async move {
        match shutdown_rx.await {
            Ok(shutdown) => shutdown,
            // The sender was dropped (Terract struct went away) — stop too.
            Err(_) => Shutdown::new(),
        }
    });

    let server = match builder.build() {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("FTP: failed to build server: {e}");
            return;
        }
    };

    match server.listen(addr).await {
        Ok(()) => tracing::info!("FTP server stopped"),
        Err(e) => tracing::error!("FTP server failed/stopped: {e}"),
    }
}

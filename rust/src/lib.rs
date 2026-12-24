//! Terract core: an Android NAS engine.
//!
//! One Tokio runtime hosts both servers:
//!   * an axum HTTP server (web UI + JSON API, token auth)
//!   * a libunftp FTP server (unftp-sbe-fs backend chrooted to the app dir)
//!
//! On Android the crate is a `cdylib` exposing JNI entry points
//! (`nativeStart` / `nativeStop` / `nativeIsRunning`); on desktop the
//! `terract` binary runs the same code with an in-memory system bridge.

pub mod bridge;
pub mod error;
pub mod files;
pub mod ftp;
pub mod http;
#[cfg(target_os = "android")]
mod jni;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub use error::Error;

/// Global server instance (at most one at a time).
pub(crate) static INSTANCE: Mutex<Option<Arc<Terract>>> = Mutex::new(None);

/// Configuration for [`start`].
#[derive(Clone)]
pub struct Config {
    /// Directory shared by both servers (must exist or be creatable).
    pub root: PathBuf,
    /// HTTP bind port (server listens on 0.0.0.0).
    pub http_port: u16,
    /// FTP bind port (server listens on 0.0.0.0).
    pub ftp_port: u16,
    /// Access token used by both the HTTP API and the FTP password.
    pub token: String,
    /// OS capabilities (clipboard, device info).
    pub bridge: Arc<dyn bridge::SystemBridge>,
}

/// A running Terract server.
pub struct Terract {
    pub running: Arc<AtomicBool>,
    /// Kept so callers can inspect config (token, root, ports).
    pub config: Config,
    runtime: Mutex<Option<tokio::runtime::Runtime>>,
    http_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    ftp_shutdown: Mutex<Option<tokio::sync::oneshot::Sender<libunftp::options::Shutdown>>>,
}

/// True while servers are running (checked from JNI and the web UI).
pub fn is_running() -> bool {
    let guard = match INSTANCE.lock().ok() {
        Some(g) => g,
        None => return false,
    };
    guard
        .as_ref()
        .map(|t| t.running.load(Ordering::SeqCst))
        .unwrap_or(false)
}

/// Generates a 64-char hex access token.
pub fn generate_token() -> Result<String, Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Verifies that `0.0.0.0:<port>` can be bound. The test listener is dropped
/// immediately, so the port is free again when this returns.
fn ensure_port_available(port: u16) -> Result<(), Error> {
    match std::net::TcpListener::bind(("0.0.0.0", port)) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Err(Error::Port(format!(
            "port {port} is already in use"
        ))),
        Err(e) => Err(Error::Port(format!("port {port} is not available: {e}"))),
    }
}

/// Constant-time string comparison for the access token.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Starts the HTTP + FTP servers. Fails with [`Error::AlreadyRunning`] when
/// an instance is active.
pub fn start(config: Config) -> Result<Arc<Terract>, Error> {
    let mut guard = INSTANCE
        .lock()
        .map_err(|_| Error::AlreadyRunning)?;
    if guard.is_some() {
        return Err(Error::AlreadyRunning);
    }

    if !config.root.is_dir() {
        std::fs::create_dir_all(&config.root)?;
    }

    // Preflight: fail fast (with a readable error) instead of spawning
    // servers that quietly die on a bind error — before this check a busy
    // or duplicated port produced a "running" state with a dead server.
    if config.http_port == config.ftp_port {
        return Err(Error::Port(format!(
            "HTTP and FTP ports must differ (both are {})",
            config.http_port
        )));
    }
    ensure_port_available(config.http_port)?;
    ensure_port_available(config.ftp_port)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("terract-worker")
        .build()?;

    let (ftp_shutdown_tx, ftp_shutdown_rx) = tokio::sync::oneshot::channel();

    // Keep a handle around for spawning tasks; the runtime itself is stored
    // (moved) inside `Terract` for shutdown.
    let handle = runtime.handle().clone();

    let terract = Arc::new(Terract {
        running: Arc::new(AtomicBool::new(true)),
        config: config.clone(),
        runtime: Mutex::new(Some(runtime)),
        http_task: Mutex::new(None),
        ftp_shutdown: Mutex::new(Some(ftp_shutdown_tx)),
    });

    let state = Arc::new(http::AppState {
        token: terract.config.token.clone(),
        root: terract.config.root.clone(),
        bridge: terract.config.bridge.clone(),
        http_port: terract.config.http_port,
        ftp_port: terract.config.ftp_port,
        started_at: SystemTime::now(),
        terract: Arc::downgrade(&terract),
    });

    let ftp_state = Arc::new(ftp::FtpState {
        root: terract.config.root.clone(),
        token: terract.config.token.clone(),
    });
    let http_addr = format!("0.0.0.0:{}", terract.config.http_port);
    let ftp_addr = format!("0.0.0.0:{}", terract.config.ftp_port);

    let http_task = handle.spawn(http::serve(state, http_addr));
    if let Ok(mut slot) = terract.http_task.lock() {
        *slot = Some(http_task);
    }
    handle.spawn(ftp::serve(ftp_state, ftp_addr, ftp_shutdown_rx));

    tracing::info!(
        "terract started: http=0.0.0.0:{} ftp=0.0.0.0:{} root={}",
        terract.config.http_port,
        terract.config.ftp_port,
        terract.config.root.display()
    );

    guard.replace(terract.clone());
    Ok(terract)
}

impl Terract {
    /// Gracefully stops both servers and drops the runtime. Idempotent.
    pub fn stop(&self) {
        if !self
            .running
            .compare_exchange(true, false, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            return; // already stopped
        }
        if let Some(tx) = self.ftp_shutdown.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(
                libunftp::options::Shutdown::new().grace_period(Duration::from_secs(3)),
            );
        }
        // Give the in-flight HTTP response (e.g. the web UI's "Stop server"
        // click) a moment to flush before the task is aborted.
        std::thread::sleep(Duration::from_millis(200));
        if let Some(handle) = self.http_task.lock().ok().and_then(|mut g| g.take()) {
            handle.abort();
        }
        if let Some(runtime) = self.runtime.lock().ok().and_then(|mut g| g.take()) {
            runtime.shutdown_timeout(Duration::from_secs(10));
        }
        self.config.bridge.on_server_stopped();
        tracing::info!("terract stopped");
    }
}

//! Desktop development binary: runs the exact same servers with the
//! in-memory system bridge, so the web UI and FTP can be tested without a
//! device.
//!
//!   cargo run -- --http 8080 --ftp 2121 --root /tmp/terract

#[cfg(target_os = "android")]
fn main() {}

#[cfg(not(target_os = "android"))]
fn main() {
    desktop::run();
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use terract_core::bridge::DesktopBridge;
    use terract_core::Config;

    static STOP: AtomicBool = AtomicBool::new(false);

    pub fn run() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "terract_core=info".into()),
            )
            .try_init();

        let args: Vec<String> = std::env::args().collect();
        let mut http_port: u16 = 8080;
        let mut ftp_port: u16 = 2121;
        let mut root = std::env::temp_dir().join("terract-root");

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--http" => {
                    i += 1;
                    if let Some(p) = args.get(i).and_then(|s| s.parse().ok()) {
                        http_port = p;
                    }
                }
                "--ftp" => {
                    i += 1;
                    if let Some(p) = args.get(i).and_then(|s| s.parse().ok()) {
                        ftp_port = p;
                    }
                }
                "--root" => {
                    i += 1;
                    if let Some(r) = args.get(i) {
                        root = std::path::PathBuf::from(r);
                    }
                }
                other => eprintln!("unknown argument: {other}"),
            }
            i += 1;
        }

        let token = terract_core::generate_token().expect("RNG failed");
        let config = Config {
            root,
            http_port,
            ftp_port,
            token,
            bridge: DesktopBridge::new(),
        };

        let terract = match terract_core::start(config) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("failed to start: {e}");
                std::process::exit(1);
            }
        };

        println!();
        println!("  Terract desktop dev server");
        println!("  Web UI:    http://127.0.0.1:{http_port}");
        println!("  FTP:       127.0.0.1:{ftp_port}   (any user, password = token)");
        println!("  Token:     {}", terract.config.token);
        println!("  Root:      {}", terract.config.root.display());
        println!();
        println!("  Press Ctrl+C to stop.");
        println!();

        let _ = ctrlc::set_handler(|| {
            STOP.store(true, Ordering::SeqCst);
        });
        while !STOP.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(200));
        }

        terract.stop();
        println!("Terract stopped. Bye!");
    }
}

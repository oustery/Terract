# Terract

**Turn your Android phone into a personal NAS.**

Terract runs an HTTP server (web UI + JSON API) and an FTP server on your
phone, both implemented in Rust on a single Tokio runtime, wrapped in a thin
Kotlin shell (foreground service + Material 3 UI). From your computer you can
browse, upload, download and delete files, and push/pull the phone's
clipboard.

```
┌────────────────────────── Android ──────────────────────────┐
│  Kotlin shell (thin)          Rust core (libterract_core.so)│
│  ┌─────────────────┐   JNI   ┌──────────────────────────┐  │
│  │ MainActivity    │◄───────►│ axum HTTP (web UI + API) │  │
│  │  (Compose, M3)  │         │ libunftp FTP (sbe-fs)    │  │
│  │ TerractService  │  ←──────│ SystemBridge (clipboard, │  │
│  │  (FGS + wakelock)│  token  │ device info, stop)       │  │
│  └─────────────────┘         └──────────────────────────┘  │
└───────────────────────────────┬─────────────────────────────┘
                                │ LAN / hotspot
                        ┌───────▼────────┐
                        │  Your computer │
                        │  browser /     │
                        │  FTP client    │
                        └────────────────┘
```

## Features

- **Rust core, one Tokio runtime** — `axum` HTTP server and `libunftp`
  (unftp-sbe-fs) FTP server run side by side, bound to `0.0.0.0` so they work
  over Wi-Fi *and* when your computer is connected to the phone's hotspot.
- **Web UI** (served by the phone): token login, file browser (navigate,
  upload, download, delete, new folder), clipboard sync, device info.
- **FTP access** on a non-privileged port (default **2121**, privileged ports
  are not available on Android).
- **Token auth everywhere** — one 256-bit token guards the HTTP API
  (`Authorization: Bearer <token>`) and is the FTP password (user: anything
  non-empty). Generated on every start, shown in the app.
- **Foreground service** with `connectedDevice` type, persistent notification
  (Open / Stop actions) and a partial wake lock, so the servers survive the
  screen turning off.
- **No storage permissions** — both servers share the app-specific external
  directory (`/storage/emulated/0/Android/data/com.oustery.terract/files`).
- **Desktop dev mode** — `cargo run` starts the identical servers on your
  machine with an in-memory bridge, for UI/API testing without a device.

## Repository layout

```
├── app/                      Android module (Kotlin, Jetpack Compose, Material 3)
│   └── src/main/java/com/oustery/terract/
│       ├── MainActivity.kt           Compose entry point
│       ├── TerractApp.kt             Application (notification channel)
│       ├── bridge/NativeBridge.kt    external JNI declarations
│       ├── bridge/SystemBridge.kt    Kotlin callbacks Rust invokes
│       ├── service/TerractService.kt foreground service + wake lock
│       ├── service/NotificationHelper.kt
│       ├── data/ServerConfig.kt      ports/token prefs, root dir
│       ├── util/NetworkUtil.kt       IPv4 discovery
│       └── ui/                       theme + main screen
└── rust/                     Rust core (single crate, cdylib + rlib + bin)
    └── src/
        ├── lib.rs                    start/stop, token, global instance
        ├── http.rs                   axum router + JSON API + embedded web UI
        ├── ftp.rs                    libunftp server + token authenticator
        ├── files.rs                  safe path handling for the API
        ├── bridge/                   SystemBridge trait + android/desktop impls
        ├── jni.rs                    JNI exports (Android only)
        ├── main.rs                   desktop dev binary (non-Android)
        └── web/index.html            the web UI (embedded via include_str!)
```

## Building

### Prerequisites

- **JDK 17+**
- **Android SDK** (platform 35, build-tools) + **NDK r26+**
- **Rust** (stable, 1.85+ — `libunftp 0.27` uses edition 2024; the Android
  targets are added automatically by `rust/rust-toolchain.toml`)
- **cargo-ndk**: `cargo install cargo-ndk`

No other Rust or Android build machinery is needed — the Gradle project
includes its own wrapper.

### One-shot

```sh
make app        # = make native && ./gradlew :app:assembleDebug
```

or manually:

```sh
# 1. Compile the Rust core into app/src/main/jniLibs/
./gradlew cargoNdk        # or: cd rust && cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 \
                           #    -o ../app/src/main/jniLibs build --release

# 2. Build the APK
./gradlew :app:assembleDebug
# → app/build/outputs/apk/debug/app-debug.apk
```

Install on a USB-connected device with `adb install app/build/outputs/apk/debug/app-debug.apk`
or `make install` (`./gradlew :app:installDebug`).

### Desktop dev mode

```sh
cd rust && cargo run -- --http 8080 --ftp 2121 --root /tmp/terract
```

Prints the token; open `http://127.0.0.1:8080` in a browser.

## Using the app

1. Launch Terract on the phone, grant the notification permission,
   **Start servers**.
2. The screen shows the **web interface URL**, the **device IP** and the
   **access token**.
3. On your computer:
   - open the URL and paste the token, or
   - connect an FTP client: host = phone IP, port = FTP port (default 2121),
     user = anything (e.g. `terract`), password = the token.
4. Stop the servers from the app, the notification, or the web UI
   ("Stop server").

## HTTP API

All `/api/*` routes require `Authorization: Bearer <token>`.

| Method & path                | Description                                          |
| ---------------------------- | ---------------------------------------------------- |
| `GET  /`                     | Web UI (single embedded page)                        |
| `GET  /api/health`           | `{status, uptime}`                                   |
| `GET  /api/device`           | Device info: name, model, IP(s), battery, ports, root |
| `GET  /api/files?path=`      | Directory listing ("" = root)                        |
| `POST /api/files/mkdir?path=`| Create directory (parents included)                  |
| `POST /api/files/rename?from=&to=` | Rename/move (destination must not exist)  |
| `DELETE /api/files?path=`    | Delete file or directory (recursively)     |
| `GET  /api/files/download?path=` | File download (streamed)                        |
| `POST /api/files?path=` / `POST /api/files/upload?path=` | Upload raw bytes to the target path |
| `GET  /api/clipboard`        | `{text}` — the phone's primary clip                  |
| `POST /api/clipboard`        | `{"text": "..."}` — set the phone's primary clip     |
| `POST /api/server/stop`      | Graceful stop (the service stops itself via JNI)     |

## CI & releases (GitHub Actions)

Two workflows live in `.github/workflows/`:

- **`ci.yml`** — on every push to `master`/`arena/**` and on PRs: sets up
  JDK 17, Android SDK 35 (NDK 27.3, preinstalled on the runner), Rust
  (targets from `rust/rust-toolchain.toml`), compiles the Rust core for
  `arm64-v8a`, `armeabi-v7a` and `x86_64` with `cargo-ndk`, then builds the
  debug APK. Cargo and Gradle caches keep reruns fast.
- **`release.yml`** — builds release APKs and publishes them to the
  repository's **Releases** section:
  - **automatically on tag push**: `git tag v0.2.0 && git push origin v0.2.0`;
  - **manually**: Actions → Release → *Run workflow* (optionally with a
    version input).

The release job produces a **universal APK** (all ABIs) plus **per-ABI APKs**
(`arm64_v8a`, `armeabi_v7a`, `x86_64`) and uploads them as release assets.

### APK signing

- If the repository secrets `TERRACT_KEYSTORE_BASE64` (+
  `TERRACT_KEYSTORE_PASSWORD`, `TERRACT_KEY_ALIAS`, `TERRACT_KEY_PASSWORD`)
  are set, releases are signed with that stable key.
- Otherwise a throwaway CI key is generated per run — APKs are installable,
  but updates across auto-releases require a reinstall.

```sh
# create a real store key once:
keytool -genkeypair -keystore terract-store.jks -alias terract \
  -keyalg RSA -keysize 2048 -validity 10950 -storepass <pw> -keypass <pw> \
  -dname "CN=Terract, O=Terract"
base64 -w0 terract-store.jks   # → TERRACT_KEYSTORE_BASE64 secret
```

## Security notes

- The token is the **only** secret — it is required for every API call and
  is the FTP password. It is regenerated on every server start; a stopped
  server's old token stops working.
- Traffic is **plaintext HTTP/FTP by design** (a trusted-LAN tool). Do not
  expose the ports outside your network. FTPS/HTTPS could be added later —
  the `libunftp` builder already supports TLS certificates, and axum is
  trivial to wrap with rustls.
- The service uses `foregroundServiceType="connectedDevice"`; user-initiated
  sharing is the intended use case. Keep this in mind for Play Store policy
  if you ever publish it.
- Clipboard reads from the background can be restricted by Android 10+
  policies; the UI degrades to an empty value in that case.

## Design risks & known trade-offs

- `libunftp 0.27` / `unftp-sbe-fs 0.4` / `unftp-core 0.1` are the versions
  released together (see `rust/Cargo.lock` once generated). If a future
  minor release changes the `Authenticator`/`StorageBackend` API, pin the
  versions.
- `cap-std` (pulled in by `unftp-sbe-fs`) explicitly supports Android
  (`target_os = "android"` cfg paths, no Linux capabilities needed —
  `open_ambient_dir` degrades to a plain `O_PATH` open), and CI compiles it
  for both ABIs as part of the build check.
- The app targets arm64-v8a + armeabi-v7a + x86_64 (emulators); the universal
  APK works everywhere, per-ABI APKs are smaller.
- A failed `nativeStart` (busy port, identical HTTP/FTP ports, missing
  library) is surfaced in the app UI as a "Start failed: …" toast.

## License

MIT — see [LICENSE](LICENSE).

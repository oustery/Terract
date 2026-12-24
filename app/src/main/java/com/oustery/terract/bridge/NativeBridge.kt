package com.oustery.terract.bridge

import android.util.Log

/**
 * JNI entry points into the Rust core (`libterract_core.so`).
 *
 * The Rust side lives in `rust/src/jni.rs`; symbol names follow the JNI
 * convention `Java_com_oustery_terract_bridge_NativeBridge_<method>`.
 */
object NativeBridge {
    private const val TAG = "NativeBridge"

    /** Reason of the last failed start ("" when the last start succeeded). */
    @Volatile
    var lastStartError: String = ""
        private set

    init {
        try {
            System.loadLibrary("terract_core")
        } catch (e: UnsatisfiedLinkError) {
            Log.e(TAG, "Failed to load libterract_core.so. Build the Rust core first: `make native` (or ./gradlew cargoNdk).", e)
            lastStartError = e.message ?: "libterract_core.so missing"
        }
    }

    /**
     * Starts the HTTP and FTP servers on the Rust side.
     *
     * @param rootDir absolute path of the directory to share (the app's external files dir).
     * @param httpPort port for the HTTP server (0.0.0.0).
     * @param ftpPort port for the FTP server (0.0.0.0).
     * @param systemBridge object whose methods Rust may call back into (clipboard, device info).
     * @return the freshly generated access token, or an empty string on failure.
     */
    external fun nativeStart(
        rootDir: String,
        httpPort: Int,
        ftpPort: Int,
        systemBridge: SystemBridge
    ): String

    /** Starts the servers like [nativeStart], but also records the failure
     *  reason (from the Rust side) in [lastStartError] when the start fails. */
    fun startServers(
        rootDir: String,
        httpPort: Int,
        ftpPort: Int,
        systemBridge: SystemBridge
    ): String {
        val token = nativeStart(rootDir, httpPort, ftpPort, systemBridge)
        lastStartError = if (token.isBlank()) nativeLastError() else ""
        return token
    }

    /** Human-readable reason of the last failed [nativeStart] ("" on success). */
    external fun nativeLastError(): String

    /** Stops the servers and shuts the Tokio runtime down. */
    external fun nativeStop(): Boolean

    /** True while the Rust servers are running. */
    external fun nativeIsRunning(): Boolean
}

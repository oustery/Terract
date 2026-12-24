package com.oustery.terract.service

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.util.Log
import com.oustery.terract.bridge.NativeBridge
import com.oustery.terract.bridge.SystemBridge
import com.oustery.terract.data.ServerConfig

/**
 * Foreground service hosting the Rust servers.
 *
 * It shows the persistent notification, holds a partial wake lock (so the
 * CPU keeps running with the screen off) and drives the Rust core through
 * [NativeBridge].
 */
class TerractService : Service() {

    companion object {
        const val ACTION_STOP = "com.oustery.terract.action.STOP"
        private const val TAG = "TerractService"
        private const val WAKELOCK_TAG = "terract:server"
        private const val MAX_WAKELOCK_MS = 10L * 24 * 60 * 60 * 1000 // 10 days safety cap

        @Volatile
        var isRunning: Boolean = false
            private set

        /**
         * Reason of the last failed start (shown in the UI as a toast).
         * Cleared by the UI after it has been displayed.
         */
        @Volatile
        var lastStartError: String = ""
    }

    private var wakeLock: PowerManager.WakeLock? = null

    override fun onCreate() {
        super.onCreate()
        val powerManager = getSystemService(POWER_SERVICE) as? PowerManager
        wakeLock = powerManager?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, WAKELOCK_TAG)
            ?.apply { setReferenceCounted(false) }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopServer()
            return START_NOT_STICKY
        }

        if (!isRunning) {
            val config = ServerConfig(this)
            val root = config.rootDir(this)
            if (!root.exists() && !root.mkdirs()) {
                Log.e(TAG, "Cannot create root directory ${root.absolutePath}")
                stopSelf()
                return START_NOT_STICKY
            }

            val startResult = runCatching {
                NativeBridge.startServers(
                    root.absolutePath,
                    config.httpPort,
                    config.ftpPort,
                    SystemBridge(this)
                )
            }
            val token = startResult.getOrNull().orEmpty()
            lastStartError = when {
                token.isNotBlank() -> ""
                startResult.isFailure ->
                    startResult.exceptionOrNull()?.message ?: "native start failed"
                else ->
                    NativeBridge.lastStartError
                        .ifEmpty { "nativeStart failed (library missing or ports busy?)" }
            }

            if (token.isBlank()) {
                Log.e(TAG, "nativeStart failed: $lastStartError")
                stopSelf()
                return START_NOT_STICKY
            }

            config.saveToken(token)
            isRunning = true
            Log.i(TAG, "Servers started: HTTP ${config.httpPort}, FTP ${config.ftpPort}")
        }

        val config = ServerConfig(this)
        wakeLock?.takeIf { !it.isHeld }?.acquire(MAX_WAKELOCK_MS)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NotificationHelper.NOTIFICATION_ID,
                NotificationHelper.running(this, config.httpUrl(), config.ftpPort),
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
            )
        } else {
            startForeground(
                NotificationHelper.NOTIFICATION_ID,
                NotificationHelper.running(this, config.httpUrl(), config.ftpPort)
            )
        }
        return START_STICKY
    }

    private fun stopServer() {
        // A deliberate stop is not a failed start — drop any stale error.
        lastStartError = ""
        val stopped = runCatching { NativeBridge.nativeStop() }.getOrDefault(false)
        isRunning = false
        wakeLock?.takeIf { it.isHeld }?.release()
        stopForeground(STOP_FOREGROUND_REMOVE)
        Log.i(TAG, "Servers stopped (native ack: $stopped)")
        stopSelf()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        if (isRunning) {
            stopServer()
        }
        super.onDestroy()
    }
}

package com.oustery.terract.bridge

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import com.oustery.terract.service.TerractService
import com.oustery.terract.util.NetworkUtil

/**
 * Callback object handed to the Rust core through JNI. Rust keeps a global
 * reference to this instance and invokes the public methods below from its
 * worker threads.
 *
 * Method names and signatures are part of the JNI contract — do not rename
 * without updating `rust/src/bridge/android.rs`.
 */
class SystemBridge(context: Context) {

    private val appContext: Context = context.applicationContext

    // ------------------------------------------------------------------
    // Called from Rust via JNI
    // ------------------------------------------------------------------

    /** Returns the current primary-clip text ("" when empty/unavailable). */
    fun getClipboardText(): String {
        val manager = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            ?: return ""
        return try {
            manager.primaryClip?.getItemAt(0)?.text?.toString().orEmpty()
        } catch (e: SecurityException) {
            // Android 10+: clipboard reads are restricted outside the foreground.
            ""
        } catch (e: Exception) {
            ""
        }
    }

    /** Replaces the primary clip with [text]. Returns false when not possible. */
    fun setClipboardText(text: String): Boolean {
        val manager = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            ?: return false
        return try {
            manager.setPrimaryClip(ClipData.newPlainText("Terract", text))
            true
        } catch (e: Exception) {
            false
        }
    }

    /** Returns device/network info as a JSON object (see terract_core::bridge::DeviceInfo). */
    fun getDeviceInfoJson(): String {
        val json = org.json.JSONObject()
        json.put("name", Build.MODEL)
        json.put("manufacturer", Build.MANUFACTURER)
        json.put("os", "Android ${Build.VERSION.RELEASE}")
        json.put("apiLevel", Build.VERSION.SDK_INT)
        json.put("ip", NetworkUtil.primaryIpv4() ?: "unknown")
        val ips = org.json.JSONArray()
        NetworkUtil.allIpv4().forEach { ips.put(it) }
        json.put("ips", ips)

        val battery = appContext.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
        if (battery != null) {
            val pct = battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
            json.put("batteryPct", if (pct in 0..100) pct else -1)
        }
        val sticky = try {
            appContext.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (e: Exception) {
            null
        }
        if (sticky != null) {
            json.put("charging", sticky.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)
        }
        return json.toString()
    }

    /** Rust invokes this when the server was stopped from the web UI. */
    fun onServerStopped() {
        val intent = Intent(appContext, TerractService::class.java)
            .setAction(TerractService.ACTION_STOP)
        appContext.startService(intent)
    }
}

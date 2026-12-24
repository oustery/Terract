package com.oustery.terract.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import com.oustery.terract.R

/** Builds the persistent foreground-service notification. */
object NotificationHelper {

    const val CHANNEL_ID = "terract_server"
    const val NOTIFICATION_ID = 1001

    fun createChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            context.getString(R.string.notification_channel_name),
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = "Status of the Terract HTTP/FTP servers"
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    fun running(context: Context, url: String, ftpPort: Int): Notification {
        val openIntent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val openPending = PendingIntent.getActivity(
            context, 0, openIntent, PendingIntent.FLAG_IMMUTABLE
        )
        val stopIntent = Intent(context, TerractService::class.java)
            .setAction(TerractService.ACTION_STOP)
        val stopPending = PendingIntent.getService(
            context, 1, stopIntent, PendingIntent.FLAG_IMMUTABLE
        )

        return NotificationCompat.Builder(context, CHANNEL_ID)
            .setContentTitle(context.getString(R.string.notification_running_title))
            .setContentText("HTTP $url  ·  FTP port $ftpPort")
            .setSmallIcon(R.drawable.ic_stat_server)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(
                NotificationCompat.Action.Builder(
                    0,
                    context.getString(R.string.notification_open),
                    openPending
                ).build()
            )
            .addAction(
                NotificationCompat.Action.Builder(
                    0,
                    context.getString(R.string.notification_stop),
                    stopPending
                ).build()
            )
            .build()
    }
}

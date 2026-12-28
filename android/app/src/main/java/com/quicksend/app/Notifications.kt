package com.quicksend.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.util.Size
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.quicksend.app.ui.MainActivity

object Notifications {
    const val CHANNEL_SERVICE = "service"
    const val CHANNEL_RECEIVED = "received"
    const val SERVICE_ID = 1
    private const val GROUP = "com.quicksend.RECEIVED"
    private const val SUMMARY_ID = 2
    private const val FAILED_ID = 3

    fun createChannels(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java)
        nm.deleteNotificationChannel("service_hidden") // leftover from a test build
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_SERVICE, "Background connection", NotificationManager.IMPORTANCE_MIN).apply {
                description = "Keeps QuickSend ready to receive. You can hide this channel."
                setShowBadge(false)
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_RECEIVED, "Transfers", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "Files that arrived, and files that could not be sent"
            }
        )
    }

    private fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0, Intent(context, MainActivity::class.java),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    fun service(context: Context, text: String, progress: Int? = null): Notification =
        NotificationCompat.Builder(context, CHANNEL_SERVICE)
            .setSmallIcon(R.drawable.ic_stat_quicksend)
            .setContentTitle("QuickSend")
            .setContentText(text)
            .setColor(context.getColor(R.color.brand))
            .setOngoing(true)
            .setSilent(true)
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .setContentIntent(openApp(context))
            .apply { if (progress != null) setProgress(100, progress, false) }
            .build()

    fun received(context: Context, file: Transfer) {
        val uri = file.uri ?: return
        val view = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, file.mime ?: "*/*")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val open = PendingIntent.getActivity(
            context, file.id.toInt(), view, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val thumb: Bitmap? = if (file.mime?.startsWith("image/") == true || file.mime?.startsWith("video/") == true) {
            runCatching { context.contentResolver.loadThumbnail(uri, Size(512, 512), null) }.getOrNull()
        } else null

        val builder = NotificationCompat.Builder(context, CHANNEL_RECEIVED)
            .setSmallIcon(R.drawable.ic_stat_quicksend)
            .setContentTitle(file.name)
            .setContentText("From ${file.pcName} · ${formatBytes(file.size)}")
            .setColor(context.getColor(R.color.brand))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setGroup(GROUP)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
        if (thumb != null) {
            builder.setLargeIcon(thumb)
                .setStyle(NotificationCompat.BigPictureStyle().bigPicture(thumb).bigLargeIcon(null as Bitmap?))
        }
        val summary = NotificationCompat.Builder(context, CHANNEL_RECEIVED)
            .setSmallIcon(R.drawable.ic_stat_quicksend)
            .setContentTitle("Files received")
            .setGroup(GROUP)
            .setColor(context.getColor(R.color.brand))
            .setGroupSummary(true)
            .setAutoCancel(true)
            .setSilent(true)
            .setContentIntent(openApp(context))
            .build()
        val nm = NotificationManagerCompat.from(context)
        if (!nm.areNotificationsEnabled()) return
        try {
            nm.notify(1000 + file.id.toInt(), builder.build())
            nm.notify(SUMMARY_ID, summary)
        } catch (_: SecurityException) {
        }
    }

    /** One notification for all failures; the app lists each file and can retry it. */
    fun sendFailed(context: Context, file: Transfer) {
        val notification = NotificationCompat.Builder(context, CHANNEL_RECEIVED)
            .setSmallIcon(R.drawable.ic_stat_quicksend)
            .setColor(context.getColor(R.color.brand))
            .setContentTitle("Couldn't send ${file.name}")
            .setContentText(file.error)
            .setContentIntent(openApp(context))
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .build()
        val nm = NotificationManagerCompat.from(context)
        if (!nm.areNotificationsEnabled()) return
        try {
            nm.notify(FAILED_ID, notification)
        } catch (_: SecurityException) {
        }
    }
}

fun formatBytes(n: Long): String {
    if (n < 1024) return "$n B"
    val units = listOf("KB", "MB", "GB", "TB")
    var v = n / 1024.0
    var i = 0
    while (v >= 1024 && i < units.lastIndex) { v /= 1024; i++ }
    return if (v >= 100) "%.0f %s".format(v, units[i]) else "%.1f %s".format(v, units[i])
}

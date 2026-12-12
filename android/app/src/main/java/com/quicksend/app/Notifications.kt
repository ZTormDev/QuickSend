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
    // Android requires a notification for a foreground service and won't let an app create
    // its channel blocked. The user can switch the channel off (the home screen links there);
    // on Android 13+ the service keeps running with nothing shown.
    const val CHANNEL_SERVICE = "service_hidden"
    private const val OLD_CHANNEL_SERVICE = "service"
    const val CHANNEL_RECEIVED = "received"
    const val SERVICE_ID = 1
    private const val GROUP = "com.quicksend.RECEIVED"
    private const val SUMMARY_ID = 2

    fun createChannels(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java)
        nm.deleteNotificationChannel(OLD_CHANNEL_SERVICE)
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_SERVICE, "Background receiver", NotificationManager.IMPORTANCE_MIN).apply {
                description = "Turn this off to hide the notification. QuickSend keeps working."
                setShowBadge(false)
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_RECEIVED, "Received files", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "A file arrived from your PC"
            }
        )
    }

    private fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0, Intent(context, MainActivity::class.java),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    fun service(context: Context): Notification =
        NotificationCompat.Builder(context, CHANNEL_SERVICE)
            .setSmallIcon(R.drawable.ic_stat_quicksend)
            .setContentTitle("QuickSend")
            .setContentText("Ready to receive")
            .setOngoing(true)
            .setSilent(true)
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setContentIntent(openApp(context))
            .build()

    fun received(context: Context, file: ReceivedFile) {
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
            .setContentText("Received from ${file.fromName} · ${formatBytes(file.size)}")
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
}

fun formatBytes(n: Long): String {
    if (n < 1024) return "$n B"
    val units = listOf("KB", "MB", "GB", "TB")
    var v = n / 1024.0
    var i = 0
    while (v >= 1024 && i < units.lastIndex) { v /= 1024; i++ }
    return if (v >= 100) "%.0f %s".format(v, units[i]) else "%.1f %s".format(v, units[i])
}

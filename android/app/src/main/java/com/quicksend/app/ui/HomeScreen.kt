package com.quicksend.app.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.BatteryAlert
import androidx.compose.material.icons.rounded.NotificationsOff
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.LaptopWindows
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.quicksend.app.EngineState
import com.quicksend.app.ReceivedFile
import com.quicksend.app.TransferStatus
import com.quicksend.app.engine
import com.quicksend.app.formatBytes
import uniffi.quicksend_ffi.PeerInfo

@Composable
fun HomeScreen(state: EngineState, onPair: () -> Unit) {
    var removing by remember { mutableStateOf<PeerInfo?>(null) }
    val context = LocalContext.current

    Scaffold(
        containerColor = MaterialTheme.colorScheme.surface,
        floatingActionButton = {
            if (state.pcs.isNotEmpty()) {
                ExtendedFloatingActionButton(
                    onClick = onPair,
                    icon = { Icon(Icons.Rounded.QrCodeScanner, null) },
                    text = { Text("Pair a PC") },
                    modifier = Modifier.navigationBarsPadding(),
                )
            }
        },
    ) { _ ->
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 120.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                Spacer(Modifier.statusBarsPadding().height(16.dp))
                Text("QuickSend", style = MaterialTheme.typography.headlineMedium)
                Spacer(Modifier.height(16.dp))
                StatusHero(state)
            }
            item { BatteryCard() }
            item { HideServiceNotificationCard() }

            if (state.pcs.isEmpty()) {
                item { EmptyPairing(onPair) }
            } else {
                item { SectionTitle("Paired computers") }
                items(state.pcs, key = { it.fingerprint }) { pc -> PcRow(pc, onRemove = { removing = pc }) }
            }

            if (state.files.isNotEmpty()) {
                item {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SectionTitle("Received", Modifier.weight(1f))
                        if (state.files.any { it.status != TransferStatus.Receiving }) {
                            TextButton(onClick = { context.engine.clearFinished() }) { Text("Clear") }
                        }
                    }
                }
                items(state.files, key = { it.id }) { file -> FileRow(file) }
            }
        }
    }

    removing?.let { pc ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text("Unpair ${pc.name}?") },
            text = { Text("This PC will no longer be able to send files to this phone.") },
            confirmButton = {
                TextButton(onClick = { context.engine.unpair(pc.fingerprint); removing = null }) { Text("Unpair") }
            },
            dismissButton = { TextButton(onClick = { removing = null }) { Text("Cancel") } },
        )
    }
}

@Composable
private fun StatusHero(state: EngineState) {
    val pulse = rememberInfiniteTransition(label = "pulse")
    val ring by pulse.animateFloat(1f, 1.9f, infiniteRepeatable(tween(1600), RepeatMode.Restart), label = "ring")
    val ringAlpha by pulse.animateFloat(0.55f, 0f, infiniteRepeatable(tween(1600), RepeatMode.Restart), label = "alpha")
    val ready = state.running && state.pcs.isNotEmpty()

    Box(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(28.dp))
            .background(BrandGradient)
            .padding(22.dp)
    ) {
        Column {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(contentAlignment = Alignment.Center) {
                    if (ready) {
                        Box(Modifier.size(14.dp).scale(ring).alpha(ringAlpha).clip(CircleShape).background(Color.White))
                    }
                    Box(Modifier.size(14.dp).clip(CircleShape).background(if (ready) Color(0xFF4ADE80) else Color.White.copy(alpha = 0.6f)))
                }
                Spacer(Modifier.width(10.dp))
                Text(
                    when {
                        state.receiving -> "Receiving…"
                        ready -> "Ready to receive"
                        state.running -> "Waiting for pairing"
                        else -> "Starting…"
                    },
                    color = Color.White,
                    style = MaterialTheme.typography.titleMedium,
                )
            }
            Spacer(Modifier.height(18.dp))
            Text(state.deviceName, color = Color.White, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.height(4.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.Wifi, null, tint = Color.White.copy(alpha = 0.8f), modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    "Code ${state.code}",
                    color = Color.White.copy(alpha = 0.85f),
                    style = MonoStyle.copy(fontSize = MaterialTheme.typography.bodyMedium.fontSize),
                )
            }
        }
    }
}

@Composable
private fun EmptyPairing(onPair: () -> Unit) {
    Surface(shape = RoundedCornerShape(24.dp), color = MaterialTheme.colorScheme.surfaceContainer) {
        Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(
                Modifier.size(64.dp).clip(RoundedCornerShape(20.dp)).background(MaterialTheme.colorScheme.primaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Rounded.LaptopWindows, null, tint = MaterialTheme.colorScheme.onPrimaryContainer, modifier = Modifier.size(32.dp))
            }
            Spacer(Modifier.height(16.dp))
            Text("Connect your PC", style = MaterialTheme.typography.titleLarge)
            Spacer(Modifier.height(6.dp))
            Text(
                "Open QuickSend on Windows, click \"Pair your phone\" and scan the QR code. Both devices must be on the same Wi-Fi.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(20.dp))
            Surface(
                onClick = onPair,
                shape = RoundedCornerShape(16.dp),
                color = Color.Transparent,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    Modifier.background(BrandGradient).padding(vertical = 14.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.QrCodeScanner, null, tint = Color.White)
                    Spacer(Modifier.width(10.dp))
                    Text("Scan QR code", color = Color.White, style = MaterialTheme.typography.labelLarge)
                }
            }
        }
    }
}

@Composable
private fun SectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text.uppercase(),
        modifier = modifier.padding(top = 12.dp, start = 4.dp),
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun PcRow(pc: PeerInfo, onRemove: () -> Unit) {
    Surface(shape = RoundedCornerShape(20.dp), color = MaterialTheme.colorScheme.surfaceContainer) {
        Row(Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(44.dp).clip(RoundedCornerShape(14.dp)).background(MaterialTheme.colorScheme.secondaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Rounded.LaptopWindows, null, tint = MaterialTheme.colorScheme.onSecondaryContainer)
            }
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f)) {
                Text(pc.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(pc.code, style = MonoStyle, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            IconButton(onClick = onRemove) { Icon(Icons.Rounded.Close, "Unpair") }
        }
    }
}

private fun iconFor(mime: String?): ImageVector = when {
    mime == null -> Icons.Rounded.Description
    mime.startsWith("image/") -> Icons.Rounded.Image
    mime.startsWith("video/") -> Icons.Rounded.Movie
    mime.startsWith("audio/") -> Icons.Rounded.AudioFile
    mime.contains("zip") || mime.contains("compressed") || mime.contains("x-7z") || mime.contains("x-rar") -> Icons.Rounded.FolderZip
    mime == "application/vnd.android.package-archive" -> Icons.Rounded.Android
    else -> Icons.Rounded.Description
}

@Composable
private fun FileRow(file: ReceivedFile) {
    val context = LocalContext.current
    Surface(
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.animateContentSize(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .clickable(enabled = file.status == TransferStatus.Done && file.uri != null) {
                    openFile(context, file.uri!!, file.mime)
                }
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val failed = file.status == TransferStatus.Failed
            Box(
                Modifier.size(44.dp).clip(RoundedCornerShape(14.dp)).background(
                    if (failed) MaterialTheme.colorScheme.errorContainer else MaterialTheme.colorScheme.primaryContainer
                ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (failed) Icons.Rounded.ErrorOutline else iconFor(file.mime), null,
                    tint = if (failed) MaterialTheme.colorScheme.onErrorContainer else MaterialTheme.colorScheme.onPrimaryContainer,
                )
            }
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f)) {
                Text(file.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                val sub = when (file.status) {
                    TransferStatus.Receiving ->
                        "${formatBytes(file.received)} of ${formatBytes(file.size)}" +
                            if (file.speed > 0) " · ${formatBytes(file.speed.toLong())}/s" else ""
                    TransferStatus.Done -> "${formatBytes(file.size)} · from ${file.fromName}"
                    TransferStatus.Failed -> file.error ?: "Failed"
                }
                Text(
                    sub, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    color = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (file.status == TransferStatus.Receiving) {
                    Spacer(Modifier.height(8.dp))
                    LinearProgressIndicator(
                        progress = { if (file.size > 0) file.received.toFloat() / file.size else 0f },
                        modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape),
                        drawStopIndicator = {},
                        gapSize = 0.dp,
                    )
                }
            }
            if (file.status == TransferStatus.Done) {
                Spacer(Modifier.width(8.dp))
                Icon(Icons.Rounded.CheckCircle, null, tint = Color(0xFF22C55E))
            }
        }
    }
}

/** Some OEMs kill background services aggressively; ask to be exempt from battery optimization. */
@Composable
private fun BatteryCard() {
    val context = LocalContext.current
    val pm = context.getSystemService(PowerManager::class.java)
    var exempt by remember { mutableStateOf(pm.isIgnoringBatteryOptimizations(context.packageName)) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            exempt = pm.isIgnoringBatteryOptimizations(context.packageName)
        }
    }
    if (exempt) return

    Surface(
        onClick = {
            val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}"))
            runCatching { context.startActivity(intent) }
        },
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.tertiaryContainer,
    ) {
        Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.BatteryAlert, null, tint = MaterialTheme.colorScheme.onTertiaryContainer)
            Spacer(Modifier.width(14.dp))
            Column {
                Text("Allow background receiving", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onTertiaryContainer)
                Text(
                    "Tap so Android doesn't stop QuickSend while your screen is off.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onTertiaryContainer.copy(alpha = 0.8f),
                )
            }
        }
    }
}

/** Android forces a notification for the background service; the user can switch its channel off. */
@Composable
private fun HideServiceNotificationCard() {
    val context = LocalContext.current
    val nm = context.getSystemService(android.app.NotificationManager::class.java)
    fun hidden() = !nm.areNotificationsEnabled() ||
        nm.getNotificationChannel(com.quicksend.app.Notifications.CHANNEL_SERVICE)?.importance == android.app.NotificationManager.IMPORTANCE_NONE
    var isHidden by remember { mutableStateOf(hidden()) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { isHidden = hidden() }
    }
    if (isHidden) return

    Surface(
        onClick = {
            val intent = Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                .putExtra(Settings.EXTRA_CHANNEL_ID, com.quicksend.app.Notifications.CHANNEL_SERVICE)
            runCatching { context.startActivity(intent) }
        },
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.secondaryContainer,
    ) {
        Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.NotificationsOff, null, tint = MaterialTheme.colorScheme.onSecondaryContainer)
            Spacer(Modifier.width(14.dp))
            Column {
                Text("Hide the \"Ready to receive\" notification", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSecondaryContainer)
                Text(
                    "Tap and turn off \"Background receiver\". QuickSend keeps working; you'll still get \"file received\" alerts.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.8f),
                )
            }
        }
    }
}

private fun openFile(context: android.content.Context, uri: Uri, mime: String?) {
    val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, mime ?: "*/*")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    try {
        context.startActivity(Intent.createChooser(intent, null))
    } catch (_: ActivityNotFoundException) {
    }
}

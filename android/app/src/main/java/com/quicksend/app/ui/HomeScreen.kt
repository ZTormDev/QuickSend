package com.quicksend.app.ui

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import android.util.Size
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.LinkOff
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.quicksend.app.EngineState
import com.quicksend.app.ReceiverService
import com.quicksend.app.Transfer
import com.quicksend.app.TransferStatus
import com.quicksend.app.engine
import com.quicksend.app.formatBytes
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.quicksend_ffi.PeerInfo

private enum class Filter(val label: String) { All("All"), Sent("Sent"), Received("Received") }

@Composable
fun HomeScreen(state: EngineState, onPair: () -> Unit) {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        val pc = state.pc
        if (pc == null) Welcome(onPair) else Home(state, pc, onPair)
    }
}

@Composable
private fun Welcome(onPair: () -> Unit) {
    Column(
        Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(horizontal = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Spacer(Modifier.weight(1f))
        Logo(96.dp)
        Spacer(Modifier.height(36.dp))
        Text(
            "Move files between your phone and computer",
            style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(12.dp))
        Text(
            "Directly over your Wi-Fi and encrypted. Nothing is uploaded to the internet.",
            style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.weight(1f))
        Text(
            "Open QuickSend on your computer and choose \"Pair your phone\" to see the code.",
            style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(16.dp))
        Button(onClick = onPair, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth().height(56.dp)) {
            Icon(Icons.Rounded.QrCodeScanner, null)
            Spacer(Modifier.width(10.dp))
            Text("Scan QR code", style = MaterialTheme.typography.titleMedium)
        }
        Spacer(Modifier.height(20.dp))
    }
}

@Composable
private fun Home(state: EngineState, pc: PeerInfo, onPair: () -> Unit) {
    val context = LocalContext.current
    var removing by remember { mutableStateOf<PeerInfo?>(null) }
    var filter by rememberSaveable { mutableStateOf(Filter.All) }
    val shown = state.transfers.filter { filter == Filter.All || it.incoming == (filter == Filter.Received) }

    LazyColumn(
        Modifier.fillMaxSize().statusBarsPadding(),
        contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 48.dp),
    ) {
        item {
            Row(Modifier.fillMaxWidth().height(64.dp), verticalAlignment = Alignment.CenterVertically) {
                Logo(26.dp)
                Spacer(Modifier.width(10.dp))
                Text("QuickSend", style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                IconButton(onClick = onPair) { Icon(Icons.Rounded.QrCodeScanner, "Pair another computer") }
            }
        }
        if (state.pcs.size > 1) {
            item {
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    state.pcs.forEach {
                        FilterChip(
                            selected = it.fingerprint == pc.fingerprint,
                            onClick = { context.engine.selectPc(it.fingerprint) },
                            label = { Text(it.name) },
                        )
                    }
                }
            }
        }
        item { SendPanel(state, pc, onUnpair = { removing = pc }) }
        item { BatteryCard() }
        item {
            Row(Modifier.fillMaxWidth().padding(top = 24.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Filter.entries.forEach { f ->
                    val on = f == filter
                    Text(
                        f.label,
                        style = MaterialTheme.typography.labelLarge,
                        color = if (on) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier
                            .clip(RoundedCornerShape(10.dp))
                            .background(if (on) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.background)
                            .clickable { filter = f }
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                    )
                }
                Spacer(Modifier.weight(1f))
                if (state.transfers.any { it.status == TransferStatus.Done || it.status == TransferStatus.Failed }) {
                    TextButton(onClick = { context.engine.clearFinished() }) {
                        Text("Clear", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
        if (shown.isEmpty()) {
            item {
                Text(
                    when (filter) {
                        Filter.All -> "Files you send and receive will show up here."
                        Filter.Sent -> "Files you send will show up here. You can also use Share in any app."
                        Filter.Received -> "Files from your computer will show up here."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 40.dp),
                )
            }
        } else {
            items(shown, key = { it.id }) { t ->
                TransferRow(t)
                HorizontalDivider(Modifier.padding(start = 62.dp), color = MaterialTheme.colorScheme.outlineVariant)
            }
        }
    }

    removing?.let { target ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text("Unpair ${target.name}?") },
            text = { Text("You won't be able to exchange files with it until you scan its code again.") },
            confirmButton = {
                TextButton(onClick = { context.engine.unpair(target.fingerprint); removing = null }) {
                    Text("Unpair", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { removing = null }) { Text("Cancel") } },
        )
    }
}

/** The selected computer and the ways to send to it. */
@Composable
private fun SendPanel(state: EngineState, pc: PeerInfo, onUnpair: () -> Unit) {
    val context = LocalContext.current
    val photos = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(100)) {
        ReceiverService.send(context, it)
    }
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) {
        ReceiverService.send(context, it)
    }
    val connected = pc.fingerprint in state.connected

    Column(
        Modifier
            .fillMaxWidth()
            .padding(top = 8.dp)
            .clip(RoundedCornerShape(20.dp))
            .background(MaterialTheme.colorScheme.surfaceContainer)
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(20.dp))
            .padding(20.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text(pc.name, style = MaterialTheme.typography.headlineSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Spacer(Modifier.height(6.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val dot = Modifier.size(9.dp)
                    Box(
                        if (connected) dot.background(MaterialTheme.colorScheme.primary, CircleShape)
                        else dot.border(1.5.dp, MaterialTheme.colorScheme.outline, CircleShape)
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        when {
                            connected -> "Connected"
                            state.connecting -> "Connecting…"
                            else -> "Open QuickSend on this computer"
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            IconButton(onClick = onUnpair, modifier = Modifier.offset(x = 10.dp, y = (-6).dp)) {
                Icon(Icons.Rounded.LinkOff, "Unpair", tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            val shape = RoundedCornerShape(14.dp)
            Button(
                onClick = { photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)) },
                shape = shape, contentPadding = PaddingValues(horizontal = 12.dp), modifier = Modifier.weight(1f).height(54.dp),
            ) {
                Icon(Icons.Rounded.PhotoLibrary, null, Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text("Send photos", maxLines = 1)
            }
            FilledTonalButton(
                onClick = { files.launch(arrayOf("*/*")) },
                shape = shape, contentPadding = PaddingValues(horizontal = 12.dp), modifier = Modifier.weight(1f).height(54.dp),
            ) {
                Icon(Icons.Rounded.Description, null, Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text("Send files", maxLines = 1)
            }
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
private fun TransferRow(t: Transfer) {
    val context = LocalContext.current
    val failed = t.status == TransferStatus.Failed
    val retry = failed && !t.incoming && t.uri != null
    val open = t.status == TransferStatus.Done && t.uri != null
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .clickable(enabled = open || retry) {
                if (retry) context.engine.retry(t.id) else openFile(context, t.uri!!, t.mime)
            }
            .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Thumbnail(t, failed)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(t.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.height(2.dp))
            Text(
                when (t.status) {
                    TransferStatus.Waiting -> "Waiting for ${t.pcName}"
                    TransferStatus.Active ->
                        "${formatBytes(t.moved)} of ${formatBytes(t.size)}" +
                            if (t.speed > 0) " · ${formatBytes(t.speed.toLong())}/s" else ""
                    TransferStatus.Done -> "${if (t.incoming) "From" else "To"} ${t.pcName} · ${formatBytes(t.size)}"
                    TransferStatus.Failed -> t.error ?: "Failed"
                },
                style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis,
                color = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (t.status == TransferStatus.Active) {
                Spacer(Modifier.height(8.dp))
                LinearProgressIndicator(
                    progress = { if (t.size > 0) t.moved.toFloat() / t.size else 0f },
                    modifier = Modifier.fillMaxWidth().height(4.dp).clip(CircleShape),
                    trackColor = MaterialTheme.colorScheme.surfaceVariant,
                    drawStopIndicator = {},
                    gapSize = 0.dp,
                )
            }
        }
        if (retry) {
            Spacer(Modifier.width(12.dp))
            Text("Retry", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
        }
    }
}

/** Preview of the file (or its type), with an arrow for the direction. */
@Composable
private fun Thumbnail(t: Transfer, failed: Boolean) {
    val context = LocalContext.current
    // A received file can only be read once it is complete.
    val ready = t.uri != null && (!t.incoming || t.status == TransferStatus.Done)
    val image by produceState<ImageBitmap?>(null, t.uri, t.mime, ready) {
        val visual = t.mime?.startsWith("image/") == true || t.mime?.startsWith("video/") == true
        if (visual && ready) {
            value = withContext(Dispatchers.IO) {
                runCatching { context.contentResolver.loadThumbnail(t.uri!!, Size(160, 160), null).asImageBitmap() }.getOrNull()
            }
        }
    }
    Box(Modifier.size(46.dp)) {
        Box(
            Modifier.fillMaxSize().clip(RoundedCornerShape(12.dp)).background(
                if (failed) MaterialTheme.colorScheme.errorContainer else MaterialTheme.colorScheme.surfaceVariant
            ),
            contentAlignment = Alignment.Center,
        ) {
            val bitmap = image
            if (bitmap != null && !failed) {
                Image(bitmap, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else {
                Icon(
                    if (failed) Icons.Rounded.ErrorOutline else iconFor(t.mime), null,
                    tint = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(22.dp),
                )
            }
        }
        if (!failed) {
            Box(
                Modifier.align(Alignment.BottomEnd).offset(5.dp, 5.dp).size(20.dp)
                    .background(MaterialTheme.colorScheme.background, CircleShape).padding(2.dp)
                    .background(MaterialTheme.colorScheme.primary, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (t.incoming) Icons.Rounded.ArrowDownward else Icons.Rounded.ArrowUpward,
                    if (t.incoming) "Received" else "Sent",
                    tint = MaterialTheme.colorScheme.onPrimary, modifier = Modifier.size(12.dp),
                )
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

    Row(
        Modifier
            .fillMaxWidth()
            .padding(top = 12.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(MaterialTheme.colorScheme.tertiaryContainer)
            .clickable {
                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}"))
                runCatching { context.startActivity(intent) }
            }
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text("Receive with the screen off", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onTertiaryContainer)
            Text(
                "Android may stop QuickSend to save battery.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onTertiaryContainer.copy(alpha = 0.8f),
            )
        }
        Spacer(Modifier.width(12.dp))
        Text("Allow", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onTertiaryContainer)
    }
}

private fun openFile(context: Context, uri: Uri, mime: String?) {
    val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, mime ?: "*/*")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    try {
        context.startActivity(Intent.createChooser(intent, null))
    } catch (_: ActivityNotFoundException) {
    } catch (_: SecurityException) {
        // Our permission to read a file we sent has expired.
    }
}

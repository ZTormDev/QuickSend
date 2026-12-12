package com.quicksend.app

import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import uniffi.quicksend_ffi.IncomingFileInfo
import uniffi.quicksend_ffi.PeerInfo
import uniffi.quicksend_ffi.QuickSendNode
import uniffi.quicksend_ffi.ReceiveListener
import java.util.concurrent.ConcurrentHashMap

enum class TransferStatus { Receiving, Done, Failed }

data class ReceivedFile(
    val id: Long,
    val name: String,
    val fromName: String,
    val size: Long,
    val received: Long = 0,
    val status: TransferStatus = TransferStatus.Receiving,
    val uri: Uri? = null,
    val mime: String? = null,
    val error: String? = null,
    val startedMs: Long = System.currentTimeMillis(),
    val speed: Double = 0.0,
)

data class EngineState(
    val running: Boolean = false,
    val port: Int = 0,
    val deviceName: String = "",
    val code: String = "",
    val pcs: List<PeerInfo> = emptyList(),
    val files: List<ReceivedFile> = emptyList(),
) {
    val receiving get() = files.any { it.status == TransferStatus.Receiving }
}

/**
 * Owns the Rust receiver node. Rust calls back into [ReceiveListener] from its own
 * threads; state is published as a [StateFlow] for the UI and the service.
 */
class Engine(private val context: Context) : ReceiveListener {
    private val storage = Storage(context)
    private val open = ConcurrentHashMap<Long, Uri>()
    private val _state = MutableStateFlow(EngineState(deviceName = deviceName()))
    val state: StateFlow<EngineState> = _state.asStateFlow()

    private val node: QuickSendNode by lazy {
        QuickSendNode(context.filesDir.absolutePath, deviceName(), this)
    }

    fun deviceName(): String =
        Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)
            ?.takeIf { it.isNotBlank() } ?: "${Build.MANUFACTURER} ${Build.MODEL}"

    @Synchronized
    fun start(): Int {
        state.value.takeIf { it.running }?.let { return it.port }
        val port = node.start(DEFAULT_PORT.toUShort()).toInt()
        _state.update { it.copy(running = true, port = port, code = node.code(), pcs = node.pairedPcs()) }
        return port
    }

    @Synchronized
    fun stop() {
        node.stop()
        _state.update { it.copy(running = false) }
    }

    fun fingerprint(): String = node.fingerprint()

    /** Blocks (off the main thread) until the PC whose QR was scanned connects. */
    suspend fun pair(qr: String): PeerInfo = withContext(Dispatchers.IO) {
        start()
        node.pair(qr, 120u)
    }

    fun unpair(fingerprint: String) {
        node.unpair(fingerprint)
        _state.update { it.copy(pcs = node.pairedPcs()) }
    }

    fun clearFinished() {
        _state.update { s -> s.copy(files = s.files.filter { it.status == TransferStatus.Receiving }) }
    }

    // ------------------------------------------------------------- ReceiveListener

    override fun openFile(file: IncomingFileInfo): Int = try {
        val (uri, pfd) = storage.create(file.name, file.mime)
        val id = file.id.toLong()
        open[id] = uri
        val item = ReceivedFile(id, file.name, file.fromName, file.size.toLong(), uri = uri, mime = file.mime)
        _state.update { s -> s.copy(files = (listOf(item) + s.files).take(MAX_HISTORY)) }
        pfd.detachFd()
    } catch (e: Exception) {
        Log.e(TAG, "cannot create ${file.name}", e)
        -1
    }

    override fun onProgress(id: ULong, received: ULong, total: ULong) {
        updateFile(id.toLong()) {
            val secs = (System.currentTimeMillis() - it.startedMs) / 1000.0
            it.copy(received = received.toLong(), speed = if (secs > 0.05) received.toDouble() / secs else 0.0)
        }
    }

    override fun onFinished(id: ULong, success: Boolean, error: String?) {
        val key = id.toLong()
        val uri = open.remove(key) ?: return
        if (success) storage.publish(uri) else storage.delete(uri)
        updateFile(key) {
            if (success) it.copy(status = TransferStatus.Done, received = it.size)
            else it.copy(status = TransferStatus.Failed, error = error, uri = null)
        }
        val file = state.value.files.firstOrNull { it.id == key } ?: return
        if (success) Notifications.received(context, file)
    }

    override fun onPaired(pc: PeerInfo) {
        _state.update { it.copy(pcs = node.pairedPcs()) }
    }

    private fun updateFile(id: Long, f: (ReceivedFile) -> ReceivedFile) {
        _state.update { s -> s.copy(files = s.files.map { if (it.id == id) f(it) else it }) }
    }

    companion object {
        const val DEFAULT_PORT = 47820
        private const val MAX_HISTORY = 100
        private const val TAG = "QuickSend"

        init {
            // JNA resolves "quicksend_ffi" to libquicksend_ffi.so from jniLibs.
            System.setProperty("jna.nosys", "true")
        }
    }
}

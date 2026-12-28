package com.quicksend.app

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import uniffi.quicksend_ffi.IncomingFileInfo
import uniffi.quicksend_ffi.OutgoingFileInfo
import uniffi.quicksend_ffi.PeerInfo
import uniffi.quicksend_ffi.QsException
import uniffi.quicksend_ffi.QuickSendNode
import uniffi.quicksend_ffi.ReceiveListener
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

enum class TransferStatus { Waiting, Active, Done, Failed }

data class Transfer(
    val id: Long,
    /** Sent by the PC (as opposed to sent to it). */
    val incoming: Boolean,
    val name: String,
    val pcName: String,
    val size: Long,
    val moved: Long = 0,
    val status: TransferStatus = TransferStatus.Active,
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
    /** Fingerprints of the PCs connected right now. */
    val connected: Set<String> = emptySet(),
    /** Asking the PC to connect. */
    val connecting: Boolean = false,
    val target: String? = null,
    val transfers: List<Transfer> = emptyList(),
) {
    /** The PC that files are sent to. */
    val pc: PeerInfo? get() = pcs.firstOrNull { it.fingerprint == target } ?: pcs.firstOrNull()
}

/**
 * Owns the Rust node, which receives files and sends them back to the PC. Rust calls back into [ReceiveListener] from its own
 * threads; state is published as a [StateFlow] for the UI and the service.
 */
class Engine(private val context: Context) : ReceiveListener {
    private val storage = Storage(context)
    private val nsd = NsdAdvertiser(context)
    private val open = ConcurrentHashMap<Long, Uri>()
    private val prefs = context.getSharedPreferences("quicksend", Context.MODE_PRIVATE)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val connecting = Mutex()
    private val sendSlots = Semaphore(PARALLEL_SENDS)
    /** Far from the ids Rust gives to incoming files, which count from 1. */
    private val nextSendId = AtomicLong(1L shl 32)
    private val _state = MutableStateFlow(EngineState(deviceName = deviceName(), target = prefs.getString("target", null)))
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

    fun selectPc(fingerprint: String) {
        prefs.edit().putString("target", fingerprint).apply()
        _state.update { it.copy(target = fingerprint) }
    }

    fun clearFinished() {
        _state.update { s ->
            s.copy(transfers = s.transfers.filter { it.status == TransferStatus.Active || it.status == TransferStatus.Waiting })
        }
    }

    // ------------------------------------------------------------- sending

    /** Sends files to the selected PC. Needs read access to [uris] until they are sent. */
    fun send(uris: List<Uri>) {
        val pc = state.value.pc ?: return
        // Only other apps' content: a file:// link could point at our own private key.
        val items = uris.filter { it.scheme == ContentResolver.SCHEME_CONTENT }.distinct().map { uri ->
            Transfer(
                nextSendId.getAndIncrement(), incoming = false, name = uri.lastPathSegment ?: "file",
                pcName = pc.name, size = 0, status = TransferStatus.Waiting, uri = uri,
            )
        }
        _state.update { s -> s.copy(transfers = (items.reversed() + s.transfers).take(MAX_HISTORY)) }
        for (item in items) scope.launch { sendOne(item.id, pc, item.uri!!) }
    }

    fun retry(id: Long) {
        val item = state.value.transfers.firstOrNull { it.id == id && it.status == TransferStatus.Failed } ?: return
        val uri = item.uri ?: return
        _state.update { s -> s.copy(transfers = s.transfers.filter { it.id != id }) }
        send(listOf(uri))
    }

    private suspend fun sendOne(id: Long, pc: PeerInfo, uri: Uri) = sendSlots.withPermit {
        try {
            val info = storage.describe(uri)
            updateTransfer(id) { it.copy(name = info.name, size = info.size, mime = info.mime) }
            if (!connect(pc)) error("${pc.name} did not answer. Open QuickSend on it and use the same Wi-Fi.")
            storage.openForSending(uri).use { source ->
                val size = source.pfd.statSize
                updateTransfer(id) {
                    it.copy(size = size, status = TransferStatus.Active, startedMs = System.currentTimeMillis())
                }
                node.sendFile(
                    pc.fingerprint,
                    OutgoingFileInfo(id.toULong(), info.name, size.toULong(), info.mime, info.modifiedMs),
                    source.pfd.detachFd(),
                )
            }
            updateTransfer(id) { it.copy(status = TransferStatus.Done, moved = it.size) }
        } catch (e: Exception) {
            Log.w(TAG, "sending failed", e)
            val message = (e as? QsException.Failed)?.msg ?: e.message ?: "Could not send"
            updateTransfer(id) { it.copy(status = TransferStatus.Failed, error = message) }
            state.value.transfers.firstOrNull { it.id == id }?.let { Notifications.sendFailed(context, it) }
        }
    }

    /**
     * Makes sure the PC is connected. PCs never listen on the network, so when there is no
     * connection we ring: a short mDNS announcement that makes the PC connect to us.
     */
    private suspend fun connect(pc: PeerInfo, attempts: Int = 4): Boolean = connecting.withLock {
        val port = start()
        if (node.ping(pc.fingerprint)) return@withLock true
        _state.update { it.copy(connecting = true) }
        try {
            repeat(attempts) {
                nsd.ring(port, node.fingerprint(), deviceName()).use {
                    if (node.waitConnected(pc.fingerprint, RING_MS.toUInt())) return@withLock true
                }
            }
            false
        } finally {
            _state.update { it.copy(connecting = false) }
        }
    }

    /** Runs while the app is on screen: stays connected, so sends start at once. */
    suspend fun stayConnected() = withContext(Dispatchers.IO) {
        while (true) {
            state.value.pc?.let { pc -> runCatching { connect(pc, attempts = 1) } }
            delay(10_000)
        }
    }

    // ------------------------------------------------------------- ReceiveListener

    override fun openFile(file: IncomingFileInfo): Int = try {
        val (uri, pfd) = storage.create(file.name, file.mime)
        val id = file.id.toLong()
        open[id] = uri
        val item = Transfer(
            id, incoming = true, name = file.name, pcName = file.fromName, size = file.size.toLong(), uri = uri, mime = file.mime,
        )
        _state.update { s -> s.copy(transfers = (listOf(item) + s.transfers).take(MAX_HISTORY)) }
        pfd.detachFd()
    } catch (e: Exception) {
        Log.e(TAG, "cannot create ${file.name}", e)
        -1
    }

    override fun onProgress(id: ULong, received: ULong, total: ULong) = moved(id, received)

    override fun onSendProgress(id: ULong, sent: ULong) = moved(id, sent)

    private fun moved(id: ULong, bytes: ULong) = updateTransfer(id.toLong()) {
        val secs = (System.currentTimeMillis() - it.startedMs) / 1000.0
        it.copy(moved = bytes.toLong(), speed = if (secs > 0.05) bytes.toDouble() / secs else 0.0)
    }

    override fun onConnectionChanged(fingerprint: String, connected: Boolean) {
        _state.update { it.copy(connected = if (connected) it.connected + fingerprint else it.connected - fingerprint) }
    }

    override fun onFinished(id: ULong, success: Boolean, error: String?) {
        val key = id.toLong()
        val uri = open.remove(key) ?: return
        if (success) storage.publish(uri) else storage.delete(uri)
        updateTransfer(key) {
            if (success) it.copy(status = TransferStatus.Done, moved = it.size)
            else it.copy(status = TransferStatus.Failed, error = error, uri = null)
        }
        val file = state.value.transfers.firstOrNull { it.id == key } ?: return
        if (success) Notifications.received(context, file)
    }

    override fun onPaired(pc: PeerInfo) {
        _state.update { it.copy(pcs = node.pairedPcs()) }
    }

    private fun updateTransfer(id: Long, f: (Transfer) -> Transfer) {
        _state.update { s -> s.copy(transfers = s.transfers.map { if (it.id == id) f(it) else it }) }
    }

    companion object {
        const val DEFAULT_PORT = 47820
        private const val MAX_HISTORY = 200
        private const val PARALLEL_SENDS = 3
        private const val RING_MS = 5_000
        private const val TAG = "QuickSend"

        init {
            // JNA resolves "quicksend_ffi" to libquicksend_ffi.so from jniLibs.
            System.setProperty("jna.nosys", "true")
        }
    }
}

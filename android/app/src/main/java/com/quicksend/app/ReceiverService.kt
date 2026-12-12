package com.quicksend.app

import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiManager
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleService
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * Keeps the receiver alive in the background. While a transfer is running it holds a
 * high-performance Wi-Fi lock (prevents power-save throttling) and a CPU wake lock.
 */
class ReceiverService : LifecycleService() {
    private lateinit var nsd: NsdAdvertiser
    private var wifiLock: WifiManager.WifiLock? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    override fun onCreate() {
        super.onCreate()
        ServiceCompat.startForeground(
            this, Notifications.SERVICE_ID, Notifications.service(this, "Ready to receive"),
            ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE,
        )
        nsd = NsdAdvertiser(this)
        val port = engine.start()
        advertise(port)
        watchWifi(port)

        lifecycleScope.launch {
            engine.state
                .map { s -> s.files.firstOrNull { it.status == TransferStatus.Receiving } }
                .distinctUntilChanged()
                .conflate()
                .collect { active ->
                    onActivity(active)
                    // Android drops notification updates posted faster than ~5/s, which could
                    // lose the final "Ready" update. Pace updates; conflate keeps only the latest.
                    delay(400)
                }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        return START_STICKY
    }

    private fun advertise(port: Int) = nsd.register(port, engine.fingerprint(), engine.deviceName())

    /** Re-advertise whenever Wi-Fi (re)connects, so the PC finds us on the new network. */
    private fun watchWifi(port: Int) {
        val cm = getSystemService(ConnectivityManager::class.java)
        val request = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { advertise(port) }
        }
        cm.registerNetworkCallback(request, cb)
        networkCallback = cb
    }

    private fun onActivity(active: ReceivedFile?) {
        val nm = getSystemService(android.app.NotificationManager::class.java)
        if (active != null) {
            acquireLocks()
            val pct = if (active.size > 0) (active.received * 100 / active.size).toInt() else 0
            nm.notify(Notifications.SERVICE_ID, Notifications.service(this, "Receiving ${active.name}", pct))
        } else {
            releaseLocks()
            nm.notify(Notifications.SERVICE_ID, Notifications.service(this, "Ready to receive"))
        }
    }

    @Suppress("DEPRECATION")
    private fun acquireLocks() {
        if (wifiLock == null) {
            val wm = applicationContext.getSystemService(WifiManager::class.java)
            wifiLock = wm.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "QuickSend:transfer").apply {
                setReferenceCounted(false); acquire()
            }
        }
        if (wakeLock == null) {
            val pm = getSystemService(PowerManager::class.java)
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "QuickSend:transfer").apply {
                setReferenceCounted(false); acquire(30 * 60 * 1000L)
            }
        }
    }

    private fun releaseLocks() {
        wifiLock?.takeIf { it.isHeld }?.release(); wifiLock = null
        wakeLock?.takeIf { it.isHeld }?.release(); wakeLock = null
    }

    override fun onDestroy() {
        networkCallback?.let { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(it) }
        nsd.unregister()
        releaseLocks()
        super.onDestroy()
    }

    companion object {
        fun start(context: Context) {
            ContextCompat.startForegroundService(context, Intent(context, ReceiverService::class.java))
        }
    }
}

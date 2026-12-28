package com.quicksend.app

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.util.Log

/**
 * Advertises `_quicksend._udp` with our certificate fingerprint so the PC can find us, and
 * `_quicksend-tx._udp` for a moment when we need the PC to connect.
 */
class NsdAdvertiser(context: Context) {
    private val nsd = context.getSystemService(NsdManager::class.java)
    private var listener: NsdManager.RegistrationListener? = null

    @Synchronized
    fun register(port: Int, fingerprint: String, name: String) {
        unregister()
        val info = NsdServiceInfo().apply {
            serviceName = "QuickSend-${fingerprint.take(12)}"
            serviceType = "_quicksend._udp"
            setPort(port)
            setAttribute("fp", fingerprint)
            setAttribute("name", name)
        }
        val l = newListener()
        listener = l
        nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, l)
    }

    @Synchronized
    fun unregister() {
        listener?.let { runCatching { nsd.unregisterService(it) } }
        listener = null
    }

    /** Asks our PC to connect until closed. Every ring has a new name, so the PC notices each one. */
    fun ring(port: Int, fingerprint: String, name: String): AutoCloseable {
        val info = NsdServiceInfo().apply {
            serviceName = "${fingerprint.take(12)}-${System.currentTimeMillis().toString(16)}"
            serviceType = "_quicksend-tx._udp"
            setPort(port)
            setAttribute("fp", fingerprint)
            setAttribute("name", name)
        }
        val l = newListener()
        nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, l)
        return AutoCloseable { runCatching { nsd.unregisterService(l) } }
    }

    private fun newListener() = object : NsdManager.RegistrationListener {
        override fun onServiceRegistered(info: NsdServiceInfo) { Log.i(TAG, "advertising ${info.serviceName}") }
        override fun onRegistrationFailed(info: NsdServiceInfo, code: Int) { Log.w(TAG, "register failed: $code") }
        override fun onServiceUnregistered(info: NsdServiceInfo) {}
        override fun onUnregistrationFailed(info: NsdServiceInfo, code: Int) {}
    }

    private companion object {
        const val TAG = "QuickSendNsd"
    }
}

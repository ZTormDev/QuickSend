package com.quicksend.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Restarts the receiver after a reboot or app update, if a PC is paired. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        runCatching {
            context.engine.start()
            if (context.engine.state.value.pcs.isNotEmpty()) ReceiverService.start(context)
        }
    }
}

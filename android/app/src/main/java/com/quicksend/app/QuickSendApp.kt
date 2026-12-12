package com.quicksend.app

import android.app.Application
import android.content.Context

class QuickSendApp : Application() {
    lateinit var engine: Engine
        private set

    override fun onCreate() {
        super.onCreate()
        Notifications.createChannels(this)
        engine = Engine(this)
    }
}

val Context.engine: Engine
    get() = (applicationContext as QuickSendApp).engine

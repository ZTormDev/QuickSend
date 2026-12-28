package com.quicksend.app.ui

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.core.content.IntentCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.quicksend.app.ReceiverService
import com.quicksend.app.engine
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        ReceiverService.start(this)
        // Not again after a rotation, or when reopened from the recent apps list.
        val replayed = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !replayed) sendShared(intent)
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.RESUMED) { engine.stayConnected() }
        }

        setContent {
            QuickSendTheme {
                val state by engine.state.collectAsStateWithLifecycle()
                var scanning by rememberSaveable { mutableStateOf(false) }

                val notifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
                LaunchedEffect(Unit) {
                    if (Build.VERSION.SDK_INT >= 33) notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
                }

                BackHandler(enabled = scanning) { scanning = false }
                AnimatedContent(
                    targetState = scanning,
                    transitionSpec = { fadeIn() togetherWith fadeOut() },
                    label = "screen",
                ) { isScanning ->
                    if (isScanning) {
                        ScanScreen(onClose = { scanning = false })
                    } else {
                        HomeScreen(state = state, onPair = { scanning = true })
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        sendShared(intent)
    }

    /** Files shared from another app go straight to the PC. */
    private fun sendShared(intent: Intent) {
        val uris = when (intent.action) {
            Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
            Intent.ACTION_SEND_MULTIPLE ->
                IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            else -> return
        }
        engine.start() // loads the paired PCs if the app was not running
        when {
            uris.isEmpty() -> Toast.makeText(this, "QuickSend can only send files", Toast.LENGTH_LONG).show()
            engine.state.value.pc == null -> Toast.makeText(this, "Pair your computer first, then share again", Toast.LENGTH_LONG).show()
            else -> ReceiverService.send(this, uris)
        }
    }
}

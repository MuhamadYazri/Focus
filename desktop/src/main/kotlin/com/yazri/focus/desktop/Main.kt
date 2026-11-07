package com.yazri.focus.desktop

import androidx.compose.runtime.*
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Notification
import androidx.compose.ui.window.Tray
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberTrayState
import androidx.compose.ui.window.rememberWindowState
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.sync.DesktopSyncServer
import com.yazri.focus.service.DesktopSoundEngine
import com.yazri.focus.service.DesktopTimerEngine
import com.yazri.focus.ui.FocusDesktopApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

object FocusTrayIcon : Painter() {
    override val intrinsicSize = Size(32f, 32f)
    override fun DrawScope.onDraw() {
        drawCircle(color = Color(0xFF111111), radius = size.minDimension / 2f)
        drawCircle(color = Color(0xFF1F5E3B), radius = size.minDimension / 4f)
    }
}

fun main() = application {
    val storage = remember { DesktopStorage() }
    val soundEngine = remember { DesktopSoundEngine() }
    val timerEngine = remember { DesktopTimerEngine(storage, soundEngine) }
    val syncServer = remember { DesktopSyncServer(storage) }

    DisposableEffect(Unit) {
        syncServer.start()
        onDispose {
            syncServer.stop()
        }
    }

    // Auto-sync event: when data changes on Desktop, silently trigger mobile sync with 150ms debounce
    LaunchedEffect(Unit) {
        var debounceJob: kotlinx.coroutines.Job? = null
        val syncScope = CoroutineScope(Dispatchers.IO)
        storage.onDataChanged = {
            if (syncServer.connectedDeviceName.value != null) {
                debounceJob?.cancel()
                debounceJob = syncScope.launch {
                    kotlinx.coroutines.delay(150)
                    syncServer.broadcastChange()
                }
            }
        }
    }

    val trayState = rememberTrayState()
    var isWindowVisible by remember { mutableStateOf(true) }
    var windowTitle by remember { mutableStateOf("Focus") }

    // Desktop system notification on session/break completion
    LaunchedEffect(Unit) {
        timerEngine.onSessionCompletedNotification = { title, message ->
            trayState.sendNotification(
                Notification(
                    title = title,
                    message = message,
                    type = Notification.Type.Info
                )
            )
        }
    }

    val isRunning by timerEngine.isRunning.collectAsState()

    // System Tray integration
    Tray(
        icon = FocusTrayIcon,
        state = trayState,
        tooltip = "Focus: $windowTitle",
        onAction = { isWindowVisible = true },
        menu = {
            Item("Open Focus", onClick = { isWindowVisible = true })
            Separator()
            Item(
                text = if (isRunning) "Pause Timer" else "Start Timer",
                onClick = {
                    if (timerEngine.isRunning.value) timerEngine.pause() else timerEngine.start()
                }
            )
            Item("Reset Timer", onClick = { timerEngine.restart() })
            Item("Skip Mode", onClick = { timerEngine.skip() })
            Separator()
            Item("Exit Focus", onClick = {
                syncServer.stop()
                soundEngine.stop()
                timerEngine.pause()
                exitApplication()
            })
        }
    )

    val windowState = rememberWindowState(
        width = 460.dp,
        height = 760.dp
    )

    if (isWindowVisible) {
        Window(
            onCloseRequest = {
                // Minimize to system tray
                isWindowVisible = false
            },
            title = windowTitle,
            state = windowState
        ) {
            FocusDesktopApp(
                storage = storage,
                soundEngine = soundEngine,
                timerEngine = timerEngine,
                syncServer = syncServer,
                onTitleChange = { newTitle ->
                    windowTitle = newTitle
                }
            )
        }
    }
}

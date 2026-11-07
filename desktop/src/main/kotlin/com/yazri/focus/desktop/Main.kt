package com.yazri.focus.desktop

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.service.DesktopSoundEngine
import com.yazri.focus.service.DesktopTimerEngine
import com.yazri.focus.ui.FocusDesktopApp

fun main() = application {
    val storage = remember { DesktopStorage() }
    val soundEngine = remember { DesktopSoundEngine() }
    val timerEngine = remember { DesktopTimerEngine(storage, soundEngine) }

    var windowTitle by remember { mutableStateOf("Focus") }

    val windowState = rememberWindowState(
        width = 460.dp,
        height = 760.dp
    )

    Window(
        onCloseRequest = {
            soundEngine.stop()
            timerEngine.pause()
            exitApplication()
        },
        title = windowTitle,
        state = windowState
    ) {
        FocusDesktopApp(
            storage = storage,
            soundEngine = soundEngine,
            timerEngine = timerEngine,
            onTitleChange = { newTitle ->
                windowTitle = newTitle
            }
        )
    }
}

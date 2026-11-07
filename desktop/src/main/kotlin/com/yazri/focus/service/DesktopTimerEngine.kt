package com.yazri.focus.service

import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.data.model.TaskItem
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.time.LocalDate
import java.time.format.DateTimeFormatter

class DesktopTimerEngine(
    private val storage: DesktopStorage,
    private val soundEngine: DesktopSoundEngine
) {
    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())
    private var tickerJob: Job? = null

    private val _timerMode = MutableStateFlow("work")
    val timerMode: StateFlow<String> = _timerMode.asStateFlow()

    private val _timeLeft = MutableStateFlow(25 * 60)
    val timeLeft: StateFlow<Int> = _timeLeft.asStateFlow()

    private val _isRunning = MutableStateFlow(false)
    val isRunning: StateFlow<Boolean> = _isRunning.asStateFlow()

    private val _cycleCount = MutableStateFlow(1)
    val cycleCount: StateFlow<Int> = _cycleCount.asStateFlow()

    private val _activeTask = MutableStateFlow<TaskItem?>(null)
    val activeTask: StateFlow<TaskItem?> = _activeTask.asStateFlow()

    private var targetEndWallMs: Long = 0L

    var onSessionCompletedNotification: ((title: String, message: String) -> Unit)? = null

    init {
        val settings = storage.settingsFlow.value
        _timeLeft.value = getTotalSecondsForMode("work")
    }

    fun setActiveTask(task: TaskItem?) {
        _activeTask.value = task
        if (!_isRunning.value && _timerMode.value == "work") {
            _timeLeft.value = getTotalSecondsForMode("work")
        }
    }

    fun getTotalSecondsForMode(mode: String): Int {
        val settings = storage.settingsFlow.value
        return when (mode) {
            "work" -> {
                val customMinutes = _activeTask.value?.durationMinutes
                ((customMinutes ?: settings.workDuration) * 60)
            }
            "short_break" -> settings.shortBreakDuration * 60
            "long_break" -> settings.longBreakDuration * 60
            else -> 25 * 60
        }
    }

    fun setMode(newMode: String) {
        if (_timerMode.value == newMode) return
        pause()
        _timerMode.value = newMode
        _timeLeft.value = getTotalSecondsForMode(newMode)
    }

    fun togglePlay() {
        if (_isRunning.value) {
            pause()
        } else {
            start()
        }
    }

    fun start() {
        if (_isRunning.value) return
        _isRunning.value = true
        targetEndWallMs = System.currentTimeMillis() + (_timeLeft.value * 1000L)

        // Start ambient soundscape if configured
        val soundscape = storage.settingsFlow.value.soundscape
        val volume = storage.settingsFlow.value.soundVolume
        if (soundscape != "none" && _timerMode.value == "work") {
            soundEngine.play(soundscape, volume)
        }

        tickerJob = scope.launch {
            while (isActive && _isRunning.value) {
                delay(250)
                val remainingMs = targetEndWallMs - System.currentTimeMillis()
                val remainingSecs = (remainingMs / 1000L).coerceAtLeast(0L).toInt()
                _timeLeft.value = remainingSecs

                if (remainingSecs <= 0) {
                    onTimerFinished()
                    break
                }
            }
        }
    }

    fun pause() {
        _isRunning.value = false
        tickerJob?.cancel()
        tickerJob = null
        soundEngine.stop()
    }

    fun restart() {
        pause()
        _timeLeft.value = getTotalSecondsForMode(_timerMode.value)
    }

    fun skip() {
        pause()
        advanceToNextMode()
    }

    private fun onTimerFinished() {
        _isRunning.value = false
        tickerJob?.cancel()
        soundEngine.stop()
        soundEngine.playChime()

        val finishedMode = _timerMode.value
        if (finishedMode == "work") {
            recordCompletedSession()
            onSessionCompletedNotification?.invoke("Focus Complete!", "Great job! Time for a well-earned break.")
        } else {
            onSessionCompletedNotification?.invoke("Break Finished!", "Ready to dive back into deep focus?")
        }
        advanceToNextMode()
    }

    private fun recordCompletedSession() {
        val durationMins = getTotalSecondsForMode("work") / 60
        val todayStr = LocalDate.now().format(DateTimeFormatter.ISO_LOCAL_DATE)
        val activeTaskVal = _activeTask.value

        val newSession = SessionItem(
            duration = durationMins,
            dateStr = todayStr,
            completedAt = System.currentTimeMillis(),
            projectId = activeTaskVal?.projectId
        )
        val currentSessions = storage.sessionsFlow.value.toMutableList()
        currentSessions.add(newSession)
        storage.saveSessions(currentSessions)

        // Increment completed pomodoro on active task
        activeTaskVal?.let { task ->
            val updatedTask = task.copy(
                completedPomos = task.completedPomos + 1,
                updatedAt = System.currentTimeMillis()
            )
            _activeTask.value = updatedTask
            val tasks = storage.tasksFlow.value.map {
                if (it.id == updatedTask.id) updatedTask else it
            }
            storage.saveTasks(tasks)
        }
    }

    private fun advanceToNextMode() {
        val settings = storage.settingsFlow.value
        if (_timerMode.value == "work") {
            val nextCycle = _cycleCount.value + 1
            if (nextCycle > settings.longBreakInterval) {
                _timerMode.value = "long_break"
                _cycleCount.value = 1
            } else {
                _timerMode.value = "short_break"
                _cycleCount.value = nextCycle
            }
            _timeLeft.value = getTotalSecondsForMode(_timerMode.value)
            if (settings.autoStartBreaks) {
                start()
            }
        } else {
            _timerMode.value = "work"
            _timeLeft.value = getTotalSecondsForMode("work")
            if (settings.autoStartPomodoros) {
                start()
            }
        }
    }
}

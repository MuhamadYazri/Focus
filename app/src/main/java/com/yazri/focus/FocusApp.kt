package com.yazri.focus

import android.app.Application
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import com.yazri.focus.data.local.FocusDatabase
import com.yazri.focus.data.preferences.SettingsDataStore
import com.yazri.focus.data.repository.FocusRepository
import com.yazri.focus.data.sync.CloudSyncStatus
import com.yazri.focus.service.HapticManager
import com.yazri.focus.service.SoundEngine
import com.yazri.focus.service.TimerEngine

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class FocusApp : Application() {
    val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    lateinit var database: FocusDatabase
        private set
    lateinit var settingsDataStore: SettingsDataStore
        private set
    lateinit var repository: FocusRepository
        private set
    lateinit var soundEngine: SoundEngine
        private set
    lateinit var hapticManager: HapticManager
        private set
    lateinit var timerEngine: TimerEngine
        private set
    lateinit var syncClient: com.yazri.focus.data.sync.MobileSyncClient
        private set

    override fun onCreate() {
        super.onCreate()
        database = FocusDatabase.getInstance(this)
        settingsDataStore = SettingsDataStore(this)
        repository = FocusRepository(database, settingsDataStore)
        soundEngine = SoundEngine(this)
        hapticManager = HapticManager(this)
        timerEngine = TimerEngine(this, repository, soundEngine, hapticManager)
        syncClient = com.yazri.focus.data.sync.MobileSyncClient(this, database, settingsDataStore)
        syncClient.attachAppScope(appScope)

        // Start SSE event listener stream: Cloud takes priority; LAN P2P only auto-runs when Cloud is disabled
        if (syncClient.cloudSyncEnabled.value) {
            syncClient.startCloudEventListener(appScope)
        } else if (syncClient.pairedHost.value != null) {
            syncClient.startEventListener(appScope)
        }

        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        try {
            cm?.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    if (syncClient.cloudSyncEnabled.value) {
                        syncClient.startCloudEventListener(appScope)
                        if (syncClient.cloudDirty.value ||
                            syncClient.cloudSyncState.value == CloudSyncStatus.OFFLINE_QUEUED
                        ) {
                            appScope.launch {
                                syncClient.syncWithCloud()
                            }
                        }
                    }
                }
            })
        } catch (_: Exception) {
        }

        var debounceJob: Job? = null
        repository.onDataChanged = {
            if (!syncClient.isApplyingRemoteState) {
                if (syncClient.cloudSyncEnabled.value) {
                    syncClient.markCloudDirtyAndSchedule(appScope)
                } else if (syncClient.pairedHost.value != null) {
                    debounceJob?.cancel()
                    debounceJob = appScope.launch {
                        delay(150)
                        syncClient.syncWithPairedDesktop()
                    }
                }
            }
        }

        // Trigger cloud sync when synced timer/goal settings change locally on Android
        appScope.launch {
            var lastSyncedKey: String? = null
            var lastRemindersEnabled: Boolean? = null
            settingsDataStore.settingsFlow.collect { s ->
                val key = "${s.workDuration}|${s.shortBreakDuration}|${s.longBreakDuration}|" +
                    "${s.autoStartBreaks}|${s.autoStartPomodoros}|${s.longBreakInterval}|" +
                    "${s.strictMode}|${s.soundscape}|${s.soundVolume}|${s.dailyGoalHours}"
                if (lastSyncedKey != null && lastSyncedKey != key && !syncClient.isApplyingRemoteState) {
                    syncClient.markCloudDirtyAndSchedule(appScope)
                }
                lastSyncedKey = key

                if (lastRemindersEnabled != s.taskRemindersEnabled) {
                    lastRemindersEnabled = s.taskRemindersEnabled
                    com.yazri.focus.service.TaskReminderScheduler.syncAll(
                        this@FocusApp,
                        database,
                        settingsDataStore
                    )
                }
            }
        }

        // Keep AlarmManager task reminders synced whenever Room tasks change (local edit, rollover, or Cloud Sync)
        appScope.launch {
            database.taskDao().getAllTasks().collect { tasks ->
                val enabled = settingsDataStore.getSettingsOnce().taskRemindersEnabled
                com.yazri.focus.service.TaskReminderScheduler.scheduleAll(
                    this@FocusApp,
                    tasks,
                    enabled
                )
            }
        }
    }
}

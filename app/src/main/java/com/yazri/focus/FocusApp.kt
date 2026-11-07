package com.yazri.focus

import android.app.Application
import com.yazri.focus.data.local.FocusDatabase
import com.yazri.focus.data.preferences.SettingsDataStore
import com.yazri.focus.data.repository.FocusRepository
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

        // Start SSE event listener stream if already paired with desktop
        if (syncClient.pairedHost.value != null) {
            syncClient.startEventListener(appScope)
        }

        var debounceJob: Job? = null
        repository.onDataChanged = {
            if (syncClient.pairedHost.value != null) {
                debounceJob?.cancel()
                debounceJob = appScope.launch {
                    delay(150)
                    syncClient.syncWithPairedDesktop()
                }
            }
        }
    }
}

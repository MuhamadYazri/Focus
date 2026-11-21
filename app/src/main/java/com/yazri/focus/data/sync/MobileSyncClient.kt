package com.yazri.focus.data.sync

import android.content.Context
import android.net.Uri
import androidx.room.withTransaction
import com.yazri.focus.data.local.FocusDatabase
import com.yazri.focus.data.local.entities.ProjectEntity
import com.yazri.focus.data.local.entities.SessionEntity
import com.yazri.focus.data.local.entities.TaskEntity
import com.yazri.focus.data.preferences.AppSettings
import com.yazri.focus.data.preferences.SettingsDataStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID

sealed class SyncState {
    object Idle : SyncState()
    object Syncing : SyncState()
    data class ReviewRequired(
        val diffCount: Int,
        val autoAddCount: Int,
        val timestamp: Long = System.currentTimeMillis()
    ) : SyncState()
    data class Success(val message: String, val timestamp: Long = System.currentTimeMillis()) : SyncState()
    data class Error(val error: String) : SyncState()
}

class MobileSyncClient(
    private val context: Context,
    private val database: FocusDatabase,
    private val settingsDataStore: SettingsDataStore
) {
    private val taskDao = database.taskDao()
    private val projectDao = database.projectDao()
    private val sessionDao = database.sessionDao()

    private val prefs = context.getSharedPreferences("focus_sync_prefs", Context.MODE_PRIVATE)

    private val syncMutex = Mutex()
    private var sseJob: Job? = null
    private var eventScope: CoroutineScope? = null

    private val _syncState = MutableStateFlow<SyncState>(SyncState.Idle)
    val syncState: StateFlow<SyncState> = _syncState.asStateFlow()

    private val _pairedHost = MutableStateFlow(prefs.getString("paired_host", null))
    val pairedHost: StateFlow<String?> = _pairedHost.asStateFlow()

    private val _pairedPort = MutableStateFlow(prefs.getInt("paired_port", 54321))
    val pairedPort: StateFlow<Int> = _pairedPort.asStateFlow()

    private val _pairedDeviceName = MutableStateFlow(prefs.getString("paired_device_name", null))
    val pairedDeviceName: StateFlow<String?> = _pairedDeviceName.asStateFlow()

    private val _lastSyncTime = MutableStateFlow(prefs.getLong("last_sync_time", 0L).takeIf { it > 0 })
    val lastSyncTime: StateFlow<Long?> = _lastSyncTime.asStateFlow()

    private val _pendingReview = MutableStateFlow<PendingSyncReview?>(null)
    val pendingReview: StateFlow<PendingSyncReview?> = _pendingReview.asStateFlow()

    private val _reviewPromptSeq = MutableStateFlow(0L)
    val reviewPromptSeq: StateFlow<Long> = _reviewPromptSeq.asStateFlow()

    val myDeviceId: String by lazy {
        var id = prefs.getString("my_device_id", null)
        if (id == null) {
            id = UUID.randomUUID().toString()
            prefs.edit().putString("my_device_id", id).apply()
        }
        id
    }

    fun startEventListener(scope: CoroutineScope) {
        eventScope = scope
        stopEventListener()

        sseJob = scope.launch(Dispatchers.IO) {
            var retryDelay = 1500L
            while (isActive) {
                val host = _pairedHost.value ?: break
                val port = _pairedPort.value
                var conn: HttpURLConnection? = null
                try {
                    val url = URL("http://$host:$port/api/sync/events")
                    conn = url.openConnection() as HttpURLConnection
                    conn.connectTimeout = 3000
                    conn.readTimeout = 0 // Keep stream open
                    conn.requestMethod = "GET"
                    conn.setRequestProperty("Accept", "text/event-stream")

                    if (conn.responseCode == 200) {
                        retryDelay = 1500L
                        val reader = BufferedReader(InputStreamReader(conn.inputStream, Charsets.UTF_8))
                        var line: String? = reader.readLine()
                        while (isActive && line != null) {
                            when {
                                line.startsWith("event: ready") -> {
                                    scope.launch(Dispatchers.IO) {
                                        fetchAndApplyResolutionIfAny(host, port)
                                    }
                                }
                                line.startsWith("event: change") || line.startsWith("event: request_snapshot") -> {
                                    scope.launch(Dispatchers.IO) {
                                        syncWithPairedDesktop(interactive = false)
                                    }
                                }
                                line.startsWith("event: resolved") -> {
                                    scope.launch(Dispatchers.IO) {
                                        _pendingReview.value = null
                                        fetchAndApplyResolutionIfAny(host, port)
                                    }
                                }
                            }
                            line = reader.readLine()
                        }
                    }
                } catch (_: Exception) {
                    // Disconnected or socket error; will retry
                } finally {
                    try { conn?.disconnect() } catch (_: Exception) {}
                }
                delay(retryDelay)
                retryDelay = (retryDelay * 1.5).toLong().coerceAtMost(10000L)
            }
        }
    }

    fun stopEventListener() {
        sseJob?.cancel()
        sseJob = null
    }

    suspend fun pairWithQrUri(uriString: String): Boolean = withContext(Dispatchers.IO) {
        try {
            val uri = Uri.parse(uriString)
            val ip = uri.getQueryParameter("ip") ?: return@withContext false
            val port = uri.getQueryParameter("port")?.toIntOrNull() ?: 54321
            val token = uri.getQueryParameter("token") ?: ""
            val name = uri.getQueryParameter("name") ?: "Desktop"

            pairAndSync(ip, port, token, name)
        } catch (_: Exception) {
            _syncState.value = SyncState.Error("Invalid QR code format")
            false
        }
    }

    suspend fun pairAndSync(
        ip: String,
        port: Int = 54321,
        token: String,
        name: String = "Desktop"
    ): Boolean = withContext(Dispatchers.IO) {
        _syncState.value = SyncState.Syncing
        try {
            val pairUrl = URL("http://$ip:$port/api/sync/pair")
            val conn = pairUrl.openConnection() as HttpURLConnection
            conn.connectTimeout = 4000
            conn.readTimeout = 4000
            conn.requestMethod = "POST"
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")

            val pairReq = JSONObject()
            pairReq.put("token", token)
            pairReq.put("deviceId", myDeviceId)
            pairReq.put("deviceName", android.os.Build.MODEL)

            OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use { it.write(pairReq.toString()) }

            if (conn.responseCode != 200) {
                _syncState.value = SyncState.Error("Pairing failed (Code ${conn.responseCode})")
                return@withContext false
            }

            prefs.edit()
                .putString("paired_host", ip)
                .putInt("paired_port", port)
                .putString("paired_device_name", name)
                .apply()

            if (ip != "127.0.0.1") {
                prefs.edit().putString("cached_lan_ip", ip).apply()
            }

            _pairedHost.value = ip
            _pairedPort.value = port
            _pairedDeviceName.value = name

            val connected = performDiffSync(ip, port, interactive = true)
            if (connected) {
                eventScope?.let { startEventListener(it) }
            }
            connected
        } catch (e: Exception) {
            _syncState.value = SyncState.Error(e.message ?: "Connection failed")
            false
        }
    }

    private suspend fun withPairedHostFallback(
        block: suspend (host: String, port: Int) -> Boolean
    ): Boolean {
        val host = _pairedHost.value ?: return false
        val port = _pairedPort.value

        if (block(host, port)) {
            return true
        }

        val candidates = mutableListOf<String>()
        val cachedLan = prefs.getString("cached_lan_ip", null)
        if (cachedLan != null && cachedLan != host) {
            candidates.add(cachedLan)
        }
        if (host != "127.0.0.1") {
            candidates.add("127.0.0.1")
        }

        for (alt in candidates) {
            if (block(alt, port)) {
                _pairedHost.value = alt
                prefs.edit().putString("paired_host", alt).apply()
                eventScope?.let { startEventListener(it) }
                return true
            }
        }

        return false
    }

    suspend fun syncWithPairedDesktop(interactive: Boolean = false): Boolean = withContext(Dispatchers.IO) {
        withPairedHostFallback { host, port ->
            performDiffSync(host, port, timeoutMs = 800, interactive = interactive)
        }
    }

    suspend fun submitReviewResolution(
        reviewId: String,
        choices: Map<String, SyncChoice>
    ): Boolean = withContext(Dispatchers.IO) {
        withPairedHostFallback { host, port ->
            performCommitResolution(host, port, reviewId, choices)
        }
    }

    fun dismissPendingPromptOnly() {
        // Keeps _pendingReview accessible from Profile card badge while allowing user to close dialog
    }

    suspend fun buildLocalPacketJson(): JSONObject {
        val localTasks = taskDao.getAllTasksIncludingDeleted()
        val localProjects = projectDao.getAllProjectsIncludingDeleted()
        val localSessions = sessionDao.getAllSessionsOnce()
        val localSettings = settingsDataStore.getSettingsOnce()

        val packetJson = JSONObject()
        packetJson.put("deviceId", myDeviceId)
        packetJson.put("deviceName", android.os.Build.MODEL)
        packetJson.put("timestamp", System.currentTimeMillis())

        val tasksArr = JSONArray()
        for (t in localTasks) {
            val obj = JSONObject()
            obj.put("id", t.id)
            obj.put("title", t.title)
            obj.put("projectId", t.projectId)
            obj.put("completed", t.completed)
            obj.put("estimatedPomos", t.estimatedPomos)
            obj.put("completedPomos", t.completedPomos)
            obj.put("priority", t.priority)
            obj.put("scheduleType", t.scheduleType)
            obj.put("scheduledDate", t.scheduledDate)
            obj.put("weeklyDaysCsv", t.weeklyDaysCsv)
            obj.put("subtasksJson", t.subtasksJson)
            obj.put("createdAt", t.createdAt)
            obj.put("durationMinutes", t.durationMinutes)
            obj.put("updatedAt", t.updatedAt)
            obj.put("isDeleted", t.isDeleted)
            tasksArr.put(obj)
        }
        packetJson.put("tasks", tasksArr)

        val projectsArr = JSONArray()
        for (p in localProjects) {
            val obj = JSONObject()
            obj.put("id", p.id)
            obj.put("name", p.name)
            obj.put("color", p.color)
            obj.put("icon", p.icon)
            obj.put("pomodoros", p.pomodoros)
            obj.put("updatedAt", p.updatedAt)
            obj.put("isDeleted", p.isDeleted)
            projectsArr.put(obj)
        }
        packetJson.put("projects", projectsArr)

        val sessionsArr = JSONArray()
        for (s in localSessions) {
            val obj = JSONObject()
            obj.put("id", s.id)
            obj.put("duration", s.duration)
            obj.put("dateStr", s.dateStr)
            obj.put("completedAt", SyncReviewStateHelper.parseCompletedAtMs(s.completedAt, System.currentTimeMillis()))
            obj.put("projectId", s.projectId)
            sessionsArr.put(obj)
        }
        packetJson.put("sessions", sessionsArr)

        val settingsObj = JSONObject()
        settingsObj.put("workDuration", localSettings.workDuration)
        settingsObj.put("shortBreakDuration", localSettings.shortBreakDuration)
        settingsObj.put("longBreakDuration", localSettings.longBreakDuration)
        settingsObj.put("autoStartBreaks", localSettings.autoStartBreaks)
        settingsObj.put("autoStartPomodoros", localSettings.autoStartPomodoros)
        settingsObj.put("longBreakInterval", localSettings.longBreakInterval)
        settingsObj.put("strictMode", localSettings.strictMode)
        settingsObj.put("soundscape", localSettings.soundscape)
        settingsObj.put("soundVolume", localSettings.soundVolume.toDouble())
        settingsObj.put("dailyGoalHours", localSettings.dailyGoalHours.toDouble())
        settingsObj.put("updatedAt", stableSettingsUpdatedAt(localSettings))
        packetJson.put("settings", settingsObj)

        return packetJson
    }

    suspend fun mergeRemotePacket(respJson: JSONObject) {
        applyResolvedPacket(respJson)
    }

    suspend fun applyResolvedPacket(respJson: JSONObject) {
        val now = System.currentTimeMillis()

        val tasksToUpsert = mutableListOf<TaskEntity>()
        val resolvedTaskIds = HashSet<String>()
        if (respJson.has("tasks") && !respJson.isNull("tasks")) {
            val arr = respJson.getJSONArray("tasks")
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val id = obj.getString("id")
                resolvedTaskIds.add(id)
                val remoteUpdatedAt = obj.optLong("updatedAt", now)
                val createdAtMs = SyncReviewStateHelper.parseCompletedAtMs(obj.opt("createdAt"), now)
                tasksToUpsert.add(
                    TaskEntity(
                        id = id,
                        title = obj.optString("title", ""),
                        projectId = if (obj.has("projectId") && !obj.isNull("projectId")) {
                            obj.optString("projectId", "proj-1").ifBlank { "proj-1" }
                        } else {
                            "proj-1"
                        },
                        completed = obj.optBoolean("completed", false),
                        estimatedPomos = obj.optInt("estimatedPomos", 1).coerceAtLeast(1),
                        completedPomos = obj.optInt("completedPomos", 0).coerceAtLeast(0),
                        priority = normalizeAndroidPriority(obj.optString("priority", "NONE")),
                        scheduleType = obj.optString("scheduleType", "today").lowercase().ifBlank { "today" },
                        scheduledDate = if (obj.has("scheduledDate") && !obj.isNull("scheduledDate")) {
                            obj.optString("scheduledDate", "").ifBlank { null }
                        } else {
                            null
                        },
                        weeklyDaysCsv = obj.optString("weeklyDaysCsv", ""),
                        subtasksJson = obj.optString("subtasksJson", "[]").ifBlank { "[]" },
                        createdAt = SyncReviewStateHelper.formatEpochMsToIso(createdAtMs),
                        durationMinutes = if (obj.has("durationMinutes") && !obj.isNull("durationMinutes")) {
                            obj.getInt("durationMinutes")
                        } else {
                            null
                        },
                        updatedAt = remoteUpdatedAt,
                        isDeleted = obj.optBoolean("isDeleted", false)
                    )
                )
            }
        }

        val projectsToUpsert = mutableListOf<ProjectEntity>()
        val resolvedProjectIds = HashSet<String>()
        if (respJson.has("projects") && !respJson.isNull("projects")) {
            val arr = respJson.getJSONArray("projects")
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val id = obj.getString("id")
                resolvedProjectIds.add(id)
                projectsToUpsert.add(
                    ProjectEntity(
                        id = id,
                        name = obj.optString("name", "Project"),
                        color = obj.optString("color", "#41493F"),
                        icon = obj.optString("icon", "folder"),
                        pomodoros = obj.optInt("pomodoros", 0),
                        updatedAt = obj.optLong("updatedAt", now),
                        isDeleted = obj.optBoolean("isDeleted", false)
                    )
                )
            }
        }

        val hasSessions = respJson.has("sessions") && !respJson.isNull("sessions")
        val resolvedSessions = mutableListOf<SessionEntity>()
        if (hasSessions) {
            val arr = respJson.getJSONArray("sessions")
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val completedMs = SyncReviewStateHelper.parseCompletedAtMs(obj.opt("completedAt"), now)
                val dateStr = obj.optString("dateStr", "").ifBlank {
                    SyncReviewStateHelper.parseEpochMsToDateStr(completedMs)
                }
                val projectId = if (obj.has("projectId") && !obj.isNull("projectId")) {
                    obj.optString("projectId", "proj-1").ifBlank { "proj-1" }
                } else {
                    "proj-1"
                }
                resolvedSessions.add(
                    SessionEntity(
                        id = obj.getString("id"),
                        projectId = projectId,
                        duration = obj.optInt("duration", 25),
                        completedAt = SyncReviewStateHelper.formatEpochMsToIso(completedMs),
                        dateStr = dateStr
                    )
                )
            }
        }

        val localTasks = taskDao.getAllTasksIncludingDeleted()
        val localProjects = projectDao.getAllProjectsIncludingDeleted()

        val hasTasks = respJson.has("tasks") && !respJson.isNull("tasks")
        val hasProjects = respJson.has("projects") && !respJson.isNull("projects")

        database.withTransaction {
            if (hasTasks) {
                if (tasksToUpsert.isNotEmpty()) {
                    taskDao.insertAll(tasksToUpsert)
                }
                for (local in localTasks) {
                    if (!local.isDeleted && local.id !in resolvedTaskIds) {
                        taskDao.markTaskDeleted(local.id, now)
                    }
                }
            }
            if (hasProjects) {
                if (projectsToUpsert.isNotEmpty()) {
                    projectDao.insertAll(projectsToUpsert)
                }
                for (local in localProjects) {
                    if (!local.isDeleted && local.id !in resolvedProjectIds) {
                        projectDao.markProjectDeleted(local.id, now)
                    }
                }
            }
            if (hasSessions) {
                sessionDao.deleteAllSessions()
                if (resolvedSessions.isNotEmpty()) {
                    sessionDao.insertAll(resolvedSessions)
                }
            }
        }

        if (respJson.has("settings") && !respJson.isNull("settings")) {
            val obj = respJson.getJSONObject("settings")
            var appliedSettings: AppSettings? = null
            settingsDataStore.updateSettings { local ->
                val updated = local.copy(
                    workDuration = obj.optInt("workDuration", local.workDuration),
                    shortBreakDuration = obj.optInt("shortBreakDuration", local.shortBreakDuration),
                    longBreakDuration = obj.optInt("longBreakDuration", local.longBreakDuration),
                    autoStartBreaks = obj.optBoolean("autoStartBreaks", local.autoStartBreaks),
                    autoStartPomodoros = obj.optBoolean("autoStartPomodoros", local.autoStartPomodoros),
                    longBreakInterval = obj.optInt("longBreakInterval", local.longBreakInterval),
                    strictMode = obj.optBoolean("strictMode", local.strictMode),
                    soundscape = obj.optString("soundscape", local.soundscape),
                    soundVolume = obj.optDouble("soundVolume", local.soundVolume.toDouble()).toFloat(),
                    dailyGoalHours = if (obj.has("dailyGoalHours") && !obj.isNull("dailyGoalHours")) {
                        obj.optDouble("dailyGoalHours", local.dailyGoalHours.toDouble()).toFloat()
                    } else {
                        local.dailyGoalHours
                    }
                )
                appliedSettings = updated
                updated
            }
            appliedSettings?.let { saved ->
                prefs.edit()
                    .putString("last_settings_fingerprint", settingsFingerprint(saved))
                    .putLong("last_settings_updated_at", obj.optLong("updatedAt", now))
                    .apply()
            }
        }

        prefs.edit().putLong("last_sync_time", now).apply()
        _lastSyncTime.value = now
    }

    fun unpair() {
        stopEventListener()
        prefs.edit()
            .remove("paired_host")
            .remove("paired_port")
            .remove("paired_device_name")
            .remove("last_sync_time")
            .remove("cached_lan_ip")
            .remove("last_settings_fingerprint")
            .remove("last_settings_updated_at")
            .apply()
        _pairedHost.value = null
        _pairedDeviceName.value = null
        _lastSyncTime.value = null
        _pendingReview.value = null
        _syncState.value = SyncState.Idle
    }

    private suspend fun fetchAndApplyResolutionIfAny(host: String, port: Int): Boolean {
        return syncMutex.withLock {
            tryFetchResolutionLocked(host, port, timeoutMs = 1500)
        }
    }

    private suspend fun tryFetchResolutionLocked(ip: String, port: Int, timeoutMs: Int): Boolean {
        return try {
            val url = URL("http://$ip:$port/api/sync/resolution")
            val conn = url.openConnection() as HttpURLConnection
            conn.connectTimeout = timeoutMs
            conn.readTimeout = 3000
            conn.requestMethod = "GET"
            if (conn.responseCode != 200) {
                return false
            }
            val body = InputStreamReader(conn.inputStream, Charsets.UTF_8).use { it.readText() }
            val json = JSONObject(body)
            if (!json.optBoolean("hasResolution", false)) {
                return false
            }
            val packet = json.optJSONObject("packet") ?: return false
            applyResolvedPacket(packet)
            _pendingReview.value = null
            _syncState.value = SyncState.Success("Synced with Desktop!")
            true
        } catch (_: Exception) {
            false
        }
    }

    private suspend fun performDiffSync(
        ip: String,
        port: Int,
        timeoutMs: Int = 1200,
        interactive: Boolean = false
    ): Boolean = withContext(Dispatchers.IO) {
        syncMutex.withLock {
            _syncState.value = SyncState.Syncing
            try {
                // Apply any resolution committed on Desktop while Android was disconnected first
                tryFetchResolutionLocked(ip, port, timeoutMs)

                val diffUrl = URL("http://$ip:$port/api/sync/diff")
                val conn = diffUrl.openConnection() as HttpURLConnection
                conn.connectTimeout = timeoutMs
                conn.readTimeout = 5000
                conn.requestMethod = "POST"
                conn.doOutput = true
                conn.setRequestProperty("Content-Type", "application/json")

                val packetJson = buildLocalPacketJson()
                OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use { it.write(packetJson.toString()) }

                if (conn.responseCode != 200) {
                    _syncState.value = SyncState.Error("Sync failed (HTTP ${conn.responseCode})")
                    return@withContext false
                }

                val respBody = InputStreamReader(conn.inputStream, Charsets.UTF_8).use { it.readText() }
                val respJson = JSONObject(respBody)
                val status = respJson.optString("status", "applied")

                if (status == "needs_review") {
                    val review = parsePendingReview(respJson)
                    _pendingReview.value = review
                    _syncState.value = SyncState.ReviewRequired(review.diffs.size, review.autoAddCount)
                    if (interactive) {
                        _reviewPromptSeq.value += 1L
                    }
                    true
                } else {
                    val packet = respJson.optJSONObject("packet") ?: respJson
                    applyResolvedPacket(packet)
                    _pendingReview.value = null
                    val autoSynced = respJson.optInt("autoSyncedCount", 0)
                    _syncState.value = SyncState.Success(
                        if (autoSynced > 0) "Synced $autoSynced new item(s)!" else "Synced with Desktop!"
                    )
                    true
                }
            } catch (e: Exception) {
                _syncState.value = SyncState.Error(e.message ?: "Sync connection failed")
                false
            }
        }
    }

    private suspend fun performCommitResolution(
        ip: String,
        port: Int,
        reviewId: String,
        choices: Map<String, SyncChoice>
    ): Boolean = withContext(Dispatchers.IO) {
        syncMutex.withLock {
            _syncState.value = SyncState.Syncing
            try {
                val commitUrl = URL("http://$ip:$port/api/sync/commit")
                val conn = commitUrl.openConnection() as HttpURLConnection
                conn.connectTimeout = 1500
                conn.readTimeout = 5000
                conn.requestMethod = "POST"
                conn.doOutput = true
                conn.setRequestProperty("Content-Type", "application/json")

                val choicesObj = JSONObject()
                for ((key, choice) in choices) {
                    choicesObj.put(key, choice.wireValue)
                }
                val reqObj = JSONObject().apply {
                    put("reviewId", reviewId)
                    put("choices", choicesObj)
                }
                OutputStreamWriter(conn.outputStream, Charsets.UTF_8).use { it.write(reqObj.toString()) }

                val code = conn.responseCode
                if (code == 404 || code == 409) {
                    // Desktop may have already committed in parallel
                    if (tryFetchResolutionLocked(ip, port, timeoutMs = 1500)) {
                        return@withContext true
                    }
                    val errText = conn.errorStream?.let { InputStreamReader(it, Charsets.UTF_8).readText() }.orEmpty()
                    val msg = runCatching { JSONObject(errText).optString("error") }.getOrNull()
                        ?.takeIf { it.isNotBlank() } ?: "Sync review expired — tap Sync Now"
                    _pendingReview.value = null
                    _syncState.value = SyncState.Error(msg)
                    return@withContext true
                }
                if (code != 200) {
                    val errText = conn.errorStream?.let { InputStreamReader(it, Charsets.UTF_8).readText() }.orEmpty()
                    val msg = runCatching { JSONObject(errText).optString("error") }.getOrNull()
                        ?.takeIf { it.isNotBlank() } ?: "Commit failed (HTTP $code)"
                    _syncState.value = SyncState.Error(msg)
                    return@withContext false
                }

                val respBody = InputStreamReader(conn.inputStream, Charsets.UTF_8).use { it.readText() }
                val respJson = JSONObject(respBody)
                val packet = respJson.getJSONObject("packet")
                applyResolvedPacket(packet)
                _pendingReview.value = null
                _syncState.value = SyncState.Success("Synced selected changes!")
                true
            } catch (e: Exception) {
                _syncState.value = SyncState.Error(e.message ?: "Failed to apply sync")
                false
            }
        }
    }

    private fun parsePendingReview(json: JSONObject): PendingSyncReview {
        val diffsArr = json.optJSONArray("diffs") ?: JSONArray()
        val diffs = ArrayList<SyncDiffItem>(diffsArr.length())
        for (i in 0 until diffsArr.length()) {
            val d = diffsArr.getJSONObject(i)
            val dSide = d.getJSONObject("desktop")
            val aSide = d.getJSONObject("android")
            diffs.add(
                SyncDiffItem(
                    key = d.getString("key"),
                    section = SyncReviewSection.fromWire(d.optString("section", "tasks")),
                    title = d.optString("title", ""),
                    desktop = SyncSideSummary(
                        exists = dSide.optBoolean("exists", false),
                        isDeleted = dSide.optBoolean("isDeleted", false),
                        label = dSide.optString("label", ""),
                        detail = dSide.optString("detail", "")
                    ),
                    android = SyncSideSummary(
                        exists = aSide.optBoolean("exists", false),
                        isDeleted = aSide.optBoolean("isDeleted", false),
                        label = aSide.optString("label", ""),
                        detail = aSide.optString("detail", "")
                    )
                )
            )
        }
        return PendingSyncReview(
            reviewId = json.optString("reviewId", ""),
            desktopName = json.optString("desktopName", _pairedDeviceName.value ?: "Desktop")
                .ifBlank { "Desktop" },
            androidName = json.optString("androidName", android.os.Build.MODEL)
                .ifBlank { "This Phone" },
            autoAddCount = json.optInt("autoAddCount", 0),
            diffs = diffs
        )
    }

    private fun normalizeAndroidPriority(raw: String): String {
        return when (raw.trim().uppercase()) {
            "P1", "HIGH" -> "HIGH"
            "P2", "MEDIUM" -> "MEDIUM"
            "P3", "LOW" -> "LOW"
            else -> "NONE"
        }
    }

    private fun settingsFingerprint(s: AppSettings): String {
        return listOf(
            s.workDuration,
            s.shortBreakDuration,
            s.longBreakDuration,
            s.autoStartBreaks,
            s.autoStartPomodoros,
            s.longBreakInterval,
            s.strictMode,
            s.soundscape,
            s.soundVolume,
            s.dailyGoalHours
        ).joinToString("|")
    }

    private fun stableSettingsUpdatedAt(s: AppSettings): Long {
        val fp = settingsFingerprint(s)
        val savedFp = prefs.getString("last_settings_fingerprint", null)
        val savedTs = prefs.getLong("last_settings_updated_at", 0L)
        if (savedFp == fp && savedTs > 0L) {
            return savedTs
        }
        val now = System.currentTimeMillis()
        prefs.edit()
            .putString("last_settings_fingerprint", fp)
            .putLong("last_settings_updated_at", now)
            .apply()
        return now
    }
}

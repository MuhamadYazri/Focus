package com.yazri.focus.data.sync

import android.content.Context
import android.net.Uri
import com.yazri.focus.data.local.FocusDatabase
import com.yazri.focus.data.local.entities.ProjectEntity
import com.yazri.focus.data.local.entities.SessionEntity
import com.yazri.focus.data.local.entities.TaskEntity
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
import java.time.Instant
import java.util.UUID

sealed class SyncState {
    object Idle : SyncState()
    object Syncing : SyncState()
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
                            if (line.startsWith("event: change")) {
                                syncWithPairedDesktop()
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
            // 1. Handshake /pair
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

            // Save paired desktop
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

            // 2. Perform initial exchange
            val success = performExchange(ip, port)
            if (success) {
                eventScope?.let { startEventListener(it) }
            }
            success
        } catch (e: Exception) {
            _syncState.value = SyncState.Error(e.message ?: "Connection failed")
            false
        }
    }

    suspend fun syncWithPairedDesktop(): Boolean = withContext(Dispatchers.IO) {
        val host = _pairedHost.value ?: return@withContext false
        val port = _pairedPort.value

        // 1. Try saved primary host with fast timeout
        if (performExchange(host, port, timeoutMs = 800)) {
            return@withContext true
        }

        // 2. Try alternative connection routes (e.g. Wi-Fi <-> USB 127.0.0.1)
        val candidates = mutableListOf<String>()
        val cachedLan = prefs.getString("cached_lan_ip", null)
        if (cachedLan != null && cachedLan != host) {
            candidates.add(cachedLan)
        }
        if (host != "127.0.0.1") {
            candidates.add("127.0.0.1")
        }

        for (alt in candidates) {
            if (performExchange(alt, port, timeoutMs = 800)) {
                _pairedHost.value = alt
                prefs.edit().putString("paired_host", alt).apply()
                // Reconnect SSE listener to the active candidate host
                eventScope?.let { startEventListener(it) }
                return@withContext true
            }
        }

        false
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
            obj.put("completedAt", System.currentTimeMillis())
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
        settingsObj.put("updatedAt", System.currentTimeMillis())
        packetJson.put("settings", settingsObj)

        return packetJson
    }

    suspend fun mergeRemotePacket(respJson: JSONObject) {
        if (respJson.has("tasks")) {
            val arr = respJson.getJSONArray("tasks")
            val localTasksMap = taskDao.getAllTasksIncludingDeleted().associateBy { it.id }
            val tasksToUpsert = mutableListOf<TaskEntity>()
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val id = obj.getString("id")
                val remoteUpdatedAt = obj.optLong("updatedAt", 0L)
                val local = localTasksMap[id]

                // True LWW: only apply remote if local does not exist or remote is newer/equal
                if (local == null || remoteUpdatedAt >= local.updatedAt) {
                    tasksToUpsert.add(
                        TaskEntity(
                            id = id,
                            title = obj.getString("title"),
                            projectId = if (obj.has("projectId") && !obj.isNull("projectId")) obj.getString("projectId") else "proj-1",
                            completed = obj.optBoolean("completed", false),
                            estimatedPomos = obj.optInt("estimatedPomos", 1),
                            completedPomos = obj.optInt("completedPomos", 0),
                            priority = obj.optString("priority", "medium"),
                            scheduleType = obj.optString("scheduleType", "today"),
                            scheduledDate = if (obj.has("scheduledDate") && !obj.isNull("scheduledDate")) obj.getString("scheduledDate") else null,
                            weeklyDaysCsv = obj.optString("weeklyDaysCsv", ""),
                            subtasksJson = obj.optString("subtasksJson", "[]"),
                            createdAt = obj.optString("createdAt", Instant.now().toString()),
                            durationMinutes = if (obj.has("durationMinutes") && !obj.isNull("durationMinutes")) obj.getInt("durationMinutes") else null,
                            updatedAt = remoteUpdatedAt,
                            isDeleted = obj.optBoolean("isDeleted", false)
                        )
                    )
                }
            }
            if (tasksToUpsert.isNotEmpty()) {
                taskDao.insertAll(tasksToUpsert)
            }
        }

        if (respJson.has("projects")) {
            val arr = respJson.getJSONArray("projects")
            val localProjectsMap = projectDao.getAllProjectsIncludingDeleted().associateBy { it.id }
            val projectsToUpsert = mutableListOf<ProjectEntity>()
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val id = obj.getString("id")
                val remoteUpdatedAt = obj.optLong("updatedAt", 0L)
                val local = localProjectsMap[id]

                // True LWW: only apply remote if local does not exist or remote is newer/equal
                if (local == null || remoteUpdatedAt >= local.updatedAt) {
                    projectsToUpsert.add(
                        ProjectEntity(
                            id = id,
                            name = obj.getString("name"),
                            color = obj.optString("color", "#111111"),
                            icon = obj.optString("icon", "folder"),
                            pomodoros = obj.optInt("pomodoros", 0),
                            updatedAt = remoteUpdatedAt,
                            isDeleted = obj.optBoolean("isDeleted", false)
                        )
                    )
                }
            }
            if (projectsToUpsert.isNotEmpty()) {
                projectDao.insertAll(projectsToUpsert)
            }
        }

        if (respJson.has("sessions")) {
            val arr = respJson.getJSONArray("sessions")
            val localSessionIds = sessionDao.getAllSessionsOnce().map { it.id }.toSet()
            val newSessions = mutableListOf<SessionEntity>()
            for (i in 0 until arr.length()) {
                val obj = arr.getJSONObject(i)
                val id = obj.getString("id")
                if (!localSessionIds.contains(id)) {
                    val date = obj.optString("dateStr", "2026-11-07")
                    newSessions.add(
                        SessionEntity(
                            id = id,
                            projectId = if (obj.has("projectId") && !obj.isNull("projectId")) obj.getString("projectId") else "proj-1",
                            duration = obj.getInt("duration"),
                            completedAt = Instant.now().toString(),
                            dateStr = date
                        )
                    )
                }
            }
            if (newSessions.isNotEmpty()) {
                sessionDao.insertAll(newSessions)
            }
        }

        if (respJson.has("settings")) {
            val obj = respJson.getJSONObject("settings")
            val localSettings = settingsDataStore.getSettingsOnce()
            settingsDataStore.saveSettings(
                localSettings.copy(
                    workDuration = obj.optInt("workDuration", localSettings.workDuration),
                    shortBreakDuration = obj.optInt("shortBreakDuration", localSettings.shortBreakDuration),
                    longBreakDuration = obj.optInt("longBreakDuration", localSettings.longBreakDuration),
                    autoStartBreaks = obj.optBoolean("autoStartBreaks", localSettings.autoStartBreaks),
                    autoStartPomodoros = obj.optBoolean("autoStartPomodoros", localSettings.autoStartPomodoros),
                    longBreakInterval = obj.optInt("longBreakInterval", localSettings.longBreakInterval),
                    strictMode = obj.optBoolean("strictMode", localSettings.strictMode),
                    soundscape = obj.optString("soundscape", localSettings.soundscape),
                    soundVolume = obj.optDouble("soundVolume", localSettings.soundVolume.toDouble()).toFloat()
                )
            )
        }

        val now = System.currentTimeMillis()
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
            .apply()
        _pairedHost.value = null
        _pairedDeviceName.value = null
        _lastSyncTime.value = null
        _syncState.value = SyncState.Idle
    }

    private suspend fun performExchange(ip: String, port: Int, timeoutMs: Int = 1200): Boolean = withContext(Dispatchers.IO) {
        syncMutex.withLock {
            _syncState.value = SyncState.Syncing
            try {
                val exchangeUrl = URL("http://$ip:$port/api/sync/exchange")
                val conn = exchangeUrl.openConnection() as HttpURLConnection
                conn.connectTimeout = timeoutMs
                conn.readTimeout = 4000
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

                mergeRemotePacket(respJson)

                _syncState.value = SyncState.Success("Synced with Desktop!")
                true
            } catch (e: Exception) {
                _syncState.value = SyncState.Error(e.message ?: "Sync connection failed")
                false
            }
        }
    }
}

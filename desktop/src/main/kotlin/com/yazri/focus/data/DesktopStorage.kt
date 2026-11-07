package com.yazri.focus.data

import com.yazri.focus.data.model.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

class DesktopStorage {
    private val dataDir: File by lazy {
        val os = System.getProperty("os.name", "").lowercase(Locale.ENGLISH)
        val userHome = System.getProperty("user.home", ".")
        val dir = when {
            os.contains("win") -> {
                val appData = System.getenv("APPDATA") ?: "$userHome/AppData/Roaming"
                File(appData, "Focus")
            }
            os.contains("mac") -> {
                File(userHome, "Library/Application Support/Focus")
            }
            else -> {
                // Linux / Unix
                val xdgData = System.getenv("XDG_DATA_HOME") ?: "$userHome/.local/share"
                File(xdgData, "focus")
            }
        }
        if (!dir.exists()) dir.mkdirs()
        dir
    }

    private val tasksFile by lazy { File(dataDir, "tasks.json") }
    private val projectsFile by lazy { File(dataDir, "projects.json") }
    private val sessionsFile by lazy { File(dataDir, "sessions.json") }
    private val settingsFile by lazy { File(dataDir, "settings.json") }
    private val syncStateFile by lazy { File(dataDir, "sync_state.json") }

    private val _tasksFlow = MutableStateFlow<List<TaskItem>>(emptyList())
    val tasksFlow: StateFlow<List<TaskItem>> = _tasksFlow.asStateFlow()

    private val _projectsFlow = MutableStateFlow<List<ProjectItem>>(emptyList())
    val projectsFlow: StateFlow<List<ProjectItem>> = _projectsFlow.asStateFlow()

    private val _sessionsFlow = MutableStateFlow<List<SessionItem>>(emptyList())
    val sessionsFlow: StateFlow<List<SessionItem>> = _sessionsFlow.asStateFlow()

    private val _settingsFlow = MutableStateFlow(DesktopSettings())
    val settingsFlow: StateFlow<DesktopSettings> = _settingsFlow.asStateFlow()

    private val _syncStateFlow = MutableStateFlow(SyncStateItem())
    val syncStateFlow: StateFlow<SyncStateItem> = _syncStateFlow.asStateFlow()

    var onDataChanged: (() -> Unit)? = null

    init {
        loadAll()
    }

    @Synchronized
    fun loadAll() {
        _tasksFlow.value = loadTasks()
        _projectsFlow.value = loadProjects()
        _sessionsFlow.value = loadSessions()
        _settingsFlow.value = loadSettings()
        _syncStateFlow.value = loadSyncState()
    }

    private fun loadTasks(): List<TaskItem> {
        if (!tasksFile.exists()) return emptyList()
        return try {
            val content = tasksFile.readText()
            val array = JSONArray(content)
            val list = mutableListOf<TaskItem>()
            for (i in 0 until array.length()) {
                val obj = array.getJSONObject(i)
                list.add(
                    TaskItem(
                        id = obj.optString("id"),
                        title = obj.getString("title"),
                        projectId = if (obj.has("projectId") && !obj.isNull("projectId")) obj.getString("projectId") else null,
                        completed = obj.optBoolean("completed", false),
                        estimatedPomos = obj.optInt("estimatedPomos", 1),
                        completedPomos = obj.optInt("completedPomos", 0),
                        priority = obj.optString("priority", "medium"),
                        scheduleType = obj.optString("scheduleType", "today"),
                        scheduledDate = if (obj.has("scheduledDate") && !obj.isNull("scheduledDate")) obj.getString("scheduledDate") else null,
                        weeklyDaysCsv = if (obj.has("weeklyDaysCsv") && !obj.isNull("weeklyDaysCsv")) obj.getString("weeklyDaysCsv") else null,
                        subtasksJson = obj.optString("subtasksJson", "[]"),
                        createdAt = obj.optLong("createdAt", System.currentTimeMillis()),
                        durationMinutes = if (obj.has("durationMinutes") && !obj.isNull("durationMinutes")) obj.getInt("durationMinutes") else null,
                        updatedAt = obj.optLong("updatedAt", System.currentTimeMillis()),
                        isDeleted = obj.optBoolean("isDeleted", false)
                    )
                )
            }
            list
        } catch (_: Exception) {
            emptyList()
        }
    }

    @Synchronized
    fun saveTasks(tasks: List<TaskItem>, notifyChange: Boolean = true) {
        _tasksFlow.value = tasks
        val array = JSONArray()
        for (t in tasks) {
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
            array.put(obj)
        }
        atomicWrite(tasksFile, array.toString(2))
        if (notifyChange) {
            onDataChanged?.invoke()
        }
    }

    private fun loadProjects(): List<ProjectItem> {
        if (!projectsFile.exists()) {
            val defaults = listOf(
                ProjectItem(id = "work", name = "Work", color = "#D93829"),
                ProjectItem(id = "study", name = "Study", color = "#1F5E3B"),
                ProjectItem(id = "code", name = "Code", color = "#C86D14")
            )
            saveProjects(defaults)
            return defaults
        }
        return try {
            val content = projectsFile.readText()
            val array = JSONArray(content)
            val list = mutableListOf<ProjectItem>()
            for (i in 0 until array.length()) {
                val obj = array.getJSONObject(i)
                list.add(
                    ProjectItem(
                        id = obj.getString("id"),
                        name = obj.getString("name"),
                        color = obj.optString("color", "#111111"),
                        icon = obj.optString("icon", "folder"),
                        pomodoros = obj.optInt("pomodoros", 0),
                        updatedAt = obj.optLong("updatedAt", System.currentTimeMillis()),
                        isDeleted = obj.optBoolean("isDeleted", false)
                    )
                )
            }
            list
        } catch (_: Exception) {
            emptyList()
        }
    }

    @Synchronized
    fun saveProjects(projects: List<ProjectItem>, notifyChange: Boolean = true) {
        _projectsFlow.value = projects
        val array = JSONArray()
        for (p in projects) {
            val obj = JSONObject()
            obj.put("id", p.id)
            obj.put("name", p.name)
            obj.put("color", p.color)
            obj.put("icon", p.icon)
            obj.put("pomodoros", p.pomodoros)
            obj.put("updatedAt", p.updatedAt)
            obj.put("isDeleted", p.isDeleted)
            array.put(obj)
        }
        atomicWrite(projectsFile, array.toString(2))
        if (notifyChange) {
            onDataChanged?.invoke()
        }
    }

    private fun loadSessions(): List<SessionItem> {
        if (!sessionsFile.exists()) return emptyList()
        return try {
            val content = sessionsFile.readText()
            val array = JSONArray(content)
            val list = mutableListOf<SessionItem>()
            for (i in 0 until array.length()) {
                val obj = array.getJSONObject(i)
                list.add(
                    SessionItem(
                        id = obj.getString("id"),
                        duration = obj.getInt("duration"),
                        dateStr = obj.getString("dateStr"),
                        completedAt = obj.optLong("completedAt", System.currentTimeMillis()),
                        projectId = if (obj.has("projectId") && !obj.isNull("projectId")) obj.getString("projectId") else null
                    )
                )
            }
            list
        } catch (_: Exception) {
            emptyList()
        }
    }

    @Synchronized
    fun saveSessions(sessions: List<SessionItem>, notifyChange: Boolean = true) {
        _sessionsFlow.value = sessions
        val array = JSONArray()
        for (s in sessions) {
            val obj = JSONObject()
            obj.put("id", s.id)
            obj.put("duration", s.duration)
            obj.put("dateStr", s.dateStr)
            obj.put("completedAt", s.completedAt)
            obj.put("projectId", s.projectId)
            array.put(obj)
        }
        atomicWrite(sessionsFile, array.toString(2))
        if (notifyChange) {
            onDataChanged?.invoke()
        }
    }

    private fun loadSettings(): DesktopSettings {
        if (!settingsFile.exists()) return DesktopSettings()
        return try {
            val content = settingsFile.readText()
            val obj = JSONObject(content)
            DesktopSettings(
                workDuration = obj.optInt("workDuration", 25),
                shortBreakDuration = obj.optInt("shortBreakDuration", 5),
                longBreakDuration = obj.optInt("longBreakDuration", 15),
                autoStartBreaks = obj.optBoolean("autoStartBreaks", false),
                autoStartPomodoros = obj.optBoolean("autoStartPomodoros", false),
                longBreakInterval = obj.optInt("longBreakInterval", 4),
                strictMode = obj.optBoolean("strictMode", false),
                soundscape = obj.optString("soundscape", "none"),
                soundVolume = obj.optDouble("soundVolume", 0.6).toFloat(),
                isDarkTheme = obj.optBoolean("isDarkTheme", false),
                updatedAt = obj.optLong("updatedAt", System.currentTimeMillis())
            )
        } catch (_: Exception) {
            DesktopSettings()
        }
    }

    @Synchronized
    fun saveSettings(settings: DesktopSettings, notifyChange: Boolean = true) {
        _settingsFlow.value = settings
        val obj = JSONObject()
        obj.put("workDuration", settings.workDuration)
        obj.put("shortBreakDuration", settings.shortBreakDuration)
        obj.put("longBreakDuration", settings.longBreakDuration)
        obj.put("autoStartBreaks", settings.autoStartBreaks)
        obj.put("autoStartPomodoros", settings.autoStartPomodoros)
        obj.put("longBreakInterval", settings.longBreakInterval)
        obj.put("strictMode", settings.strictMode)
        obj.put("soundscape", settings.soundscape)
        obj.put("soundVolume", settings.soundVolume.toDouble())
        obj.put("isDarkTheme", settings.isDarkTheme)
        obj.put("updatedAt", settings.updatedAt)
        atomicWrite(settingsFile, obj.toString(2))
        if (notifyChange) {
            onDataChanged?.invoke()
        }
    }

    /**
     * Atomically saves incoming sync merge without triggering outgoing auto-sync notifications.
     */
    @Synchronized
    fun saveMergedState(
        tasks: List<TaskItem>,
        projects: List<ProjectItem>,
        sessions: List<SessionItem>,
        settings: DesktopSettings
    ) {
        saveTasks(tasks, notifyChange = false)
        saveProjects(projects, notifyChange = false)
        saveSessions(sessions, notifyChange = false)
        saveSettings(settings, notifyChange = false)
    }

    private fun loadSyncState(): SyncStateItem {
        if (!syncStateFile.exists()) return SyncStateItem()
        return try {
            val content = syncStateFile.readText()
            val obj = JSONObject(content)
            SyncStateItem(
                pairedDeviceName = if (obj.has("pairedDeviceName") && !obj.isNull("pairedDeviceName")) obj.getString("pairedDeviceName") else null,
                pairedDeviceId = if (obj.has("pairedDeviceId") && !obj.isNull("pairedDeviceId")) obj.getString("pairedDeviceId") else null,
                pairedClientIp = if (obj.has("pairedClientIp") && !obj.isNull("pairedClientIp")) obj.getString("pairedClientIp") else null,
                lastSyncTime = if (obj.has("lastSyncTime") && !obj.isNull("lastSyncTime")) obj.getLong("lastSyncTime").takeIf { it > 0 } else null
            )
        } catch (_: Exception) {
            SyncStateItem()
        }
    }

    @Synchronized
    fun saveSyncState(state: SyncStateItem) {
        _syncStateFlow.value = state
        val obj = JSONObject()
        obj.put("pairedDeviceName", state.pairedDeviceName)
        obj.put("pairedDeviceId", state.pairedDeviceId)
        obj.put("pairedClientIp", state.pairedClientIp)
        obj.put("lastSyncTime", state.lastSyncTime ?: 0L)
        atomicWrite(syncStateFile, obj.toString(2))
    }

    @Synchronized
    fun clearSyncState() {
        saveSyncState(SyncStateItem())
    }

    private fun atomicWrite(target: File, text: String) {
        val temp = File(target.parentFile, target.name + ".tmp")
        temp.writeText(text)
        if (target.exists()) target.delete()
        temp.renameTo(target)
    }
}

package com.yazri.focus.data.sync

import com.yazri.focus.data.model.DesktopSettings
import com.yazri.focus.data.model.ProjectItem
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.data.model.TaskItem
import org.json.JSONArray
import org.json.JSONObject

data class SyncPacket(
    val deviceId: String,
    val deviceName: String,
    val timestamp: Long = System.currentTimeMillis(),
    val tasks: List<TaskItem> = emptyList(),
    val projects: List<ProjectItem> = emptyList(),
    val sessions: List<SessionItem> = emptyList(),
    val settings: DesktopSettings? = null
) {
    fun toJson(): JSONObject {
        val root = JSONObject()
        root.put("deviceId", deviceId)
        root.put("deviceName", deviceName)
        root.put("timestamp", timestamp)

        val tasksArr = JSONArray()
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
            tasksArr.put(obj)
        }
        root.put("tasks", tasksArr)

        val projectsArr = JSONArray()
        for (p in projects) {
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
        root.put("projects", projectsArr)

        val sessionsArr = JSONArray()
        for (s in sessions) {
            val obj = JSONObject()
            obj.put("id", s.id)
            obj.put("duration", s.duration)
            obj.put("dateStr", s.dateStr)
            obj.put("completedAt", s.completedAt)
            obj.put("projectId", s.projectId)
            sessionsArr.put(obj)
        }
        root.put("sessions", sessionsArr)

        settings?.let { s ->
            val setObj = JSONObject()
            setObj.put("workDuration", s.workDuration)
            setObj.put("shortBreakDuration", s.shortBreakDuration)
            setObj.put("longBreakDuration", s.longBreakDuration)
            setObj.put("autoStartBreaks", s.autoStartBreaks)
            setObj.put("autoStartPomodoros", s.autoStartPomodoros)
            setObj.put("longBreakInterval", s.longBreakInterval)
            setObj.put("strictMode", s.strictMode)
            setObj.put("soundscape", s.soundscape)
            setObj.put("soundVolume", s.soundVolume.toDouble())
            setObj.put("isDarkTheme", s.isDarkTheme)
            setObj.put("updatedAt", s.updatedAt)
            root.put("settings", setObj)
        }

        return root
    }

    companion object {
        fun fromJson(json: JSONObject): SyncPacket {
            val deviceId = json.optString("deviceId", "unknown")
            val deviceName = json.optString("deviceName", "Device")
            val timestamp = json.optLong("timestamp", System.currentTimeMillis())

            val tasksList = mutableListOf<TaskItem>()
            if (json.has("tasks")) {
                val arr = json.getJSONArray("tasks")
                for (i in 0 until arr.length()) {
                    val obj = arr.getJSONObject(i)
                    tasksList.add(
                        TaskItem(
                            id = obj.getString("id"),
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
            }

            val projectsList = mutableListOf<ProjectItem>()
            if (json.has("projects")) {
                val arr = json.getJSONArray("projects")
                for (i in 0 until arr.length()) {
                    val obj = arr.getJSONObject(i)
                    projectsList.add(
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
            }

            val sessionsList = mutableListOf<SessionItem>()
            if (json.has("sessions")) {
                val arr = json.getJSONArray("sessions")
                for (i in 0 until arr.length()) {
                    val obj = arr.getJSONObject(i)
                    sessionsList.add(
                        SessionItem(
                            id = obj.getString("id"),
                            duration = obj.getInt("duration"),
                            dateStr = obj.getString("dateStr"),
                            completedAt = obj.optLong("completedAt", System.currentTimeMillis()),
                            projectId = if (obj.has("projectId") && !obj.isNull("projectId")) obj.getString("projectId") else null
                        )
                    )
                }
            }

            val settingsObj = if (json.has("settings")) json.getJSONObject("settings") else null
            val parsedSettings = settingsObj?.let { obj ->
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
            }

            return SyncPacket(
                deviceId = deviceId,
                deviceName = deviceName,
                timestamp = timestamp,
                tasks = tasksList,
                projects = projectsList,
                sessions = sessionsList,
                settings = parsedSettings
            )
        }
    }
}

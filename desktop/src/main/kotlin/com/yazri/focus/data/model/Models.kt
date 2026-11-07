package com.yazri.focus.data.model

import java.util.UUID

data class TaskItem(
    val id: String = UUID.randomUUID().toString(),
    val title: String,
    val projectId: String? = null,
    val completed: Boolean = false,
    val estimatedPomos: Int = 1,
    val completedPomos: Int = 0,
    val priority: String = "medium",
    val scheduleType: String = "today",
    val scheduledDate: String? = null,
    val weeklyDaysCsv: String? = null,
    val subtasksJson: String = "[]",
    val createdAt: Long = System.currentTimeMillis(),
    val durationMinutes: Int? = null,
    val updatedAt: Long = System.currentTimeMillis(),
    val isDeleted: Boolean = false
)

data class ProjectItem(
    val id: String = UUID.randomUUID().toString(),
    val name: String,
    val color: String = "#111111",
    val icon: String = "folder",
    val pomodoros: Int = 0,
    val updatedAt: Long = System.currentTimeMillis(),
    val isDeleted: Boolean = false
)

data class SessionItem(
    val id: String = UUID.randomUUID().toString(),
    val duration: Int,
    val dateStr: String,
    val completedAt: Long = System.currentTimeMillis(),
    val projectId: String? = null
)

data class DesktopSettings(
    val workDuration: Int = 25,
    val shortBreakDuration: Int = 5,
    val longBreakDuration: Int = 15,
    val autoStartBreaks: Boolean = false,
    val autoStartPomodoros: Boolean = false,
    val longBreakInterval: Int = 4,
    val strictMode: Boolean = false,
    val soundscape: String = "none",
    val soundVolume: Float = 0.6f,
    val isDarkTheme: Boolean = false,
    val updatedAt: Long = System.currentTimeMillis()
)

data class SyncStateItem(
    val pairedDeviceName: String? = null,
    val pairedDeviceId: String? = null,
    val pairedClientIp: String? = null,
    val lastSyncTime: Long? = null
)


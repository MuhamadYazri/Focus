package com.yazri.focus.service

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import com.yazri.focus.data.local.FocusDatabase
import com.yazri.focus.data.local.entities.TaskEntity
import com.yazri.focus.data.preferences.SettingsDataStore
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

object TaskReminderScheduler {
    const val CHANNEL_ID = "focus_task_reminders"
    const val ACTION_FIRE_REMINDER = "com.yazri.focus.ACTION_FIRE_TASK_REMINDER"
    const val ACTION_SNOOZE = "com.yazri.focus.ACTION_SNOOZE_TASK_REMINDER"
    const val ACTION_OKAY = "com.yazri.focus.ACTION_OKAY_TASK_REMINDER"
    const val EXTRA_TASK_ID = "extra_task_id"
    const val EXTRA_IS_SNOOZED = "extra_is_snoozed"
    const val EXTRA_RUN_TASK_ID = "extra_run_task_id"

    private const val PREFS_NAME = "focus_reminder_alarms"
    private const val KEY_SCHEDULED_IDS = "scheduled_ids"

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                val channel = NotificationChannel(
                    CHANNEL_ID,
                    "Task Reminders",
                    NotificationManager.IMPORTANCE_HIGH
                ).apply {
                    description = "Scheduled reminders for Focus and Quick tasks"
                    enableVibration(true)
                }
                nm.createNotificationChannel(channel)
            }
        }
    }

    fun notificationIdFor(taskId: String): Int = 30_000 + (taskId.hashCode() and 0x7FFF)

    private fun requestCodeFor(taskId: String, snooze: Boolean): Int {
        val base = (taskId.hashCode() and 0x3FFF)
        return if (snooze) 50_000 + base else 40_000 + base
    }

    suspend fun syncAll(
        context: Context,
        database: FocusDatabase,
        settingsDataStore: SettingsDataStore
    ) {
        val enabled = settingsDataStore.getSettingsOnce().taskRemindersEnabled
        val tasks = database.taskDao().getAllTasksOnce()
        scheduleAll(context, tasks, enabled)
    }

    fun scheduleAll(context: Context, tasks: List<TaskEntity>, enabled: Boolean) {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val prevIds = prefs.getStringSet(KEY_SCHEDULED_IDS, emptySet())?.toSet() ?: emptySet()
        val activeIds = HashSet<String>()

        if (enabled) {
            val now = ZonedDateTime.now()
            for (task in tasks) {
                if (task.isDeleted || task.completed || task.reminderTime.isNullOrBlank()) continue
                val triggerMs = computeNextTriggerMillis(task, now) ?: continue
                scheduleExactOrFallback(context, task.id, triggerMs, snooze = false)
                activeIds.add(task.id)
            }
        }

        // Cancel any previously scheduled alarms that are no longer active
        for (oldId in prevIds) {
            if (oldId !in activeIds) {
                cancelReminder(context, oldId, cancelSnooze = false)
            }
        }

        prefs.edit().putStringSet(KEY_SCHEDULED_IDS, activeIds).apply()
    }

    fun scheduleSnooze(context: Context, taskId: String, minutes: Int = 10) {
        val triggerMs = System.currentTimeMillis() + minutes.coerceAtLeast(1) * 60_000L
        scheduleExactOrFallback(context, taskId, triggerMs, snooze = true)
    }

    fun cancelReminder(context: Context, taskId: String, cancelSnooze: Boolean = true) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        am.cancel(buildAlarmPendingIntent(context, taskId, snooze = false))
        if (cancelSnooze) {
            am.cancel(buildAlarmPendingIntent(context, taskId, snooze = true))
        }
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.cancel(notificationIdFor(taskId))
    }

    private fun scheduleExactOrFallback(
        context: Context,
        taskId: String,
        triggerAtMillis: Long,
        snooze: Boolean
    ) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val pi = buildAlarmPendingIntent(context, taskId, snooze)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                if (am.canScheduleExactAlarms()) {
                    am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMillis, pi)
                } else {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMillis, pi)
                }
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMillis, pi)
            } else {
                am.setExact(AlarmManager.RTC_WAKEUP, triggerAtMillis, pi)
            }
        } catch (_: SecurityException) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMillis, pi)
        }
    }

    private fun buildAlarmPendingIntent(
        context: Context,
        taskId: String,
        snooze: Boolean
    ): PendingIntent {
        val intent = Intent(context, TaskReminderReceiver::class.java).apply {
            action = ACTION_FIRE_REMINDER
            putExtra(EXTRA_TASK_ID, taskId)
            putExtra(EXTRA_IS_SNOOZED, snooze)
        }
        return PendingIntent.getBroadcast(
            context,
            requestCodeFor(taskId, snooze),
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    fun parseReminderTime(raw: String?): LocalTime? {
        if (raw.isNullOrBlank()) return null
        val parts = raw.trim().split(":")
        if (parts.size != 2) return null
        val hh = parts[0].toIntOrNull() ?: return null
        val mm = parts[1].toIntOrNull() ?: return null
        if (hh !in 0..23 || mm !in 0..59) return null
        return LocalTime.of(hh, mm)
    }

    fun computeNextTriggerMillis(task: TaskEntity, now: ZonedDateTime = ZonedDateTime.now()): Long? {
        val time = parseReminderTime(task.reminderTime) ?: return null
        val zone = now.zone ?: ZoneId.systemDefault()
        val today = now.toLocalDate()
        val sched = task.scheduleType.lowercase()

        return when (sched) {
            "today" -> {
                val target = ZonedDateTime.of(today, time, zone)
                if (target.isAfter(now)) target.toInstant().toEpochMilli() else null
            }
            "date", "specific_date", "planned" -> {
                val date = runCatching { LocalDate.parse(task.scheduledDate) }.getOrNull() ?: return null
                val target = ZonedDateTime.of(date, time, zone)
                if (target.isAfter(now)) target.toInstant().toEpochMilli() else null
            }
            "daily" -> {
                var target = ZonedDateTime.of(today, time, zone)
                if (!target.isAfter(now)) {
                    target = target.plusDays(1)
                }
                target.toInstant().toEpochMilli()
            }
            "weekly" -> {
                val days = task.weeklyDays
                if (days.isEmpty()) return null
                for (offset in 0L..7L) {
                    val candidateDate = today.plusDays(offset)
                    val dow = candidateDate.dayOfWeek.value % 7 // 0=Sun, 1=Mon..6=Sat
                    val matches = if (dow == 0) (0 in days || 7 in days) else (dow in days)
                    if (matches) {
                        val candidate = ZonedDateTime.of(candidateDate, time, zone)
                        if (candidate.isAfter(now)) {
                            return candidate.toInstant().toEpochMilli()
                        }
                    }
                }
                null
            }
            else -> null
        }
    }
}

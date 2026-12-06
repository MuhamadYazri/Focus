package com.yazri.focus.service

import android.Manifest
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.yazri.focus.FocusApp
import com.yazri.focus.MainActivity
import com.yazri.focus.R
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.LocalDate

class TaskReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as? FocusApp ?: return
        val action = intent.action ?: return

        when (action) {
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_TIME_CHANGED,
            Intent.ACTION_TIMEZONE_CHANGED -> {
                val pending = goAsync()
                app.appScope.launch {
                    try {
                        TaskReminderScheduler.syncAll(context, app.database, app.settingsDataStore)
                    } finally {
                        pending.finish()
                    }
                }
            }

            TaskReminderScheduler.ACTION_FIRE_REMINDER -> {
                val taskId = intent.getStringExtra(TaskReminderScheduler.EXTRA_TASK_ID) ?: return
                val isSnoozed = intent.getBooleanExtra(TaskReminderScheduler.EXTRA_IS_SNOOZED, false)
                val pending = goAsync()
                app.appScope.launch {
                    try {
                        val settings = app.settingsDataStore.getSettingsOnce()
                        if (!settings.taskRemindersEnabled) return@launch
                        val task = app.database.taskDao().getAllTasksOnce().firstOrNull { it.id == taskId }
                        if (task != null && !task.isDeleted && !task.completed) {
                            val projectName = app.database.projectDao().getAllProjectsOnce()
                                .firstOrNull { it.id == task.projectId }?.name
                            showReminderNotification(context, task.id, task.title, projectName, task.estimatedPomos > 0, task.reminderTime, isSnoozed)
                        }
                        // Reschedule next recurring occurrence (daily/weekly)
                        TaskReminderScheduler.syncAll(context, app.database, app.settingsDataStore)
                    } finally {
                        pending.finish()
                    }
                }
            }

            TaskReminderScheduler.ACTION_SNOOZE -> {
                val taskId = intent.getStringExtra(TaskReminderScheduler.EXTRA_TASK_ID) ?: return
                val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                nm.cancel(TaskReminderScheduler.notificationIdFor(taskId))
                TaskReminderScheduler.scheduleSnooze(context, taskId, minutes = 10)
            }

            TaskReminderScheduler.ACTION_OKAY -> {
                val taskId = intent.getStringExtra(TaskReminderScheduler.EXTRA_TASK_ID) ?: return
                val pending = goAsync()
                app.appScope.launch {
                    try {
                        TaskReminderScheduler.cancelReminder(context, taskId, cancelSnooze = true)
                        val task = app.database.taskDao().getAllTasksOnce().firstOrNull { it.id == taskId }
                        if (task != null && !task.isDeleted) {
                            val sched = task.scheduleType.lowercase()
                            val clearReminder = sched == "today" || sched == "date" || sched == "specific_date"
                            val updated = task.copy(
                                completed = true,
                                completedDateStr = LocalDate.now().toString(),
                                completedAt = Instant.now().toString(),
                                reminderTime = if (clearReminder) null else task.reminderTime,
                                updatedAt = System.currentTimeMillis()
                            )
                            app.repository.saveTask(updated)
                        }
                    } finally {
                        pending.finish()
                    }
                }
            }
        }
    }

    private fun showReminderNotification(
        context: Context,
        taskId: String,
        title: String,
        projectName: String?,
        isFocusTask: Boolean,
        reminderTime: String?,
        isSnoozed: Boolean
    ) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return
        }

        TaskReminderScheduler.ensureChannel(context)

        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            if (isFocusTask) {
                putExtra(TaskReminderScheduler.EXTRA_RUN_TASK_ID, taskId)
            }
        }
        val contentPi = PendingIntent.getActivity(
            context,
            60_000 + (taskId.hashCode() and 0x3FFF),
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val snoozeIntent = Intent(context, TaskReminderReceiver::class.java).apply {
            action = TaskReminderScheduler.ACTION_SNOOZE
            putExtra(TaskReminderScheduler.EXTRA_TASK_ID, taskId)
        }
        val snoozePi = PendingIntent.getBroadcast(
            context,
            70_000 + (taskId.hashCode() and 0x3FFF),
            snoozeIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val okayIntent = Intent(context, TaskReminderReceiver::class.java).apply {
            action = TaskReminderScheduler.ACTION_OKAY
            putExtra(TaskReminderScheduler.EXTRA_TASK_ID, taskId)
        }
        val okayPi = PendingIntent.getBroadcast(
            context,
            80_000 + (taskId.hashCode() and 0x3FFF),
            okayIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val subtitleParts = buildList {
            add(if (isSnoozed) "Snoozed reminder" else if (isFocusTask) "Focus reminder" else "Task reminder")
            if (!reminderTime.isNullOrBlank()) add(reminderTime)
            if (!projectName.isNullOrBlank()) add(projectName)
        }

        val builder = NotificationCompat.Builder(context, TaskReminderScheduler.CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_status_island_icon)
            .setContentTitle(title)
            .setContentText(subtitleParts.joinToString(" · "))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setAutoCancel(true)
            .setContentIntent(contentPi)

        if (isFocusTask) {
            builder.addAction(0, "Run", contentPi)
        }
        builder.addAction(0, "Snooze 10m", snoozePi)
        builder.addAction(0, "Okay", okayPi)

        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.notify(TaskReminderScheduler.notificationIdFor(taskId), builder.build())
    }
}

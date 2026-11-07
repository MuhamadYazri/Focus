package com.yazri.focus.data.sync

import com.yazri.focus.data.model.DesktopSettings
import com.yazri.focus.data.model.ProjectItem
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.data.model.TaskItem

data class MergeResult(
    val mergedTasks: List<TaskItem>,
    val mergedProjects: List<ProjectItem>,
    val mergedSessions: List<SessionItem>,
    val mergedSettings: DesktopSettings
)

object SyncMergeEngine {

    fun merge(
        localTasks: List<TaskItem>,
        localProjects: List<ProjectItem>,
        localSessions: List<SessionItem>,
        localSettings: DesktopSettings,
        incoming: SyncPacket
    ): MergeResult {
        // 1. Merge Tasks (Last-Write-Wins on updatedAt)
        val taskMap = localTasks.associateBy { it.id }.toMutableMap()
        for (remoteTask in incoming.tasks) {
            val local = taskMap[remoteTask.id]
            if (local == null) {
                taskMap[remoteTask.id] = remoteTask
            } else {
                // If remote is newer, remote wins
                if (remoteTask.updatedAt > local.updatedAt) {
                    taskMap[remoteTask.id] = remoteTask
                }
            }
        }
        val mergedTasks = taskMap.values.toList()

        // 2. Merge Projects (Last-Write-Wins on updatedAt)
        val projectMap = localProjects.associateBy { it.id }.toMutableMap()
        for (remoteProject in incoming.projects) {
            val local = projectMap[remoteProject.id]
            if (local == null) {
                projectMap[remoteProject.id] = remoteProject
            } else {
                if (remoteProject.updatedAt > local.updatedAt) {
                    projectMap[remoteProject.id] = remoteProject
                }
            }
        }
        val mergedProjects = projectMap.values.toList()

        // 3. Merge Sessions (Set Union by id)
        val sessionMap = localSessions.associateBy { it.id }.toMutableMap()
        for (remoteSession in incoming.sessions) {
            if (!sessionMap.containsKey(remoteSession.id)) {
                sessionMap[remoteSession.id] = remoteSession
            }
        }
        val mergedSessions = sessionMap.values.toList().sortedBy { it.completedAt }

        // 4. Merge Settings (Newer updatedAt wins)
        val mergedSettings = if (incoming.settings != null && incoming.settings.updatedAt > localSettings.updatedAt) {
            incoming.settings
        } else {
            localSettings
        }

        return MergeResult(
            mergedTasks = mergedTasks,
            mergedProjects = mergedProjects,
            mergedSessions = mergedSessions,
            mergedSettings = mergedSettings
        )
    }
}

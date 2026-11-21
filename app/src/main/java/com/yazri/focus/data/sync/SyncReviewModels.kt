package com.yazri.focus.data.sync

import java.time.Instant
import java.time.ZoneId

enum class SyncChoice(val wireValue: String) {
    DESKTOP("desktop"),
    ANDROID("android")
}

enum class SyncReviewSection(
    val wireValue: String,
    val headerTitle: String
) {
    TASKS("tasks", "TASKS"),
    PROJECTS("projects", "PROJECTS"),
    SESSIONS("sessions", "SESSIONS"),
    SETTINGS("settings", "SETTINGS");

    companion object {
        fun fromWire(value: String): SyncReviewSection {
            return entries.firstOrNull { it.wireValue.equals(value.trim(), ignoreCase = true) }
                ?: TASKS
        }
    }
}

data class SyncSideSummary(
    val exists: Boolean,
    val isDeleted: Boolean,
    val label: String,
    val detail: String
)

data class SyncDiffItem(
    val key: String,
    val section: SyncReviewSection,
    val title: String,
    val desktop: SyncSideSummary,
    val android: SyncSideSummary
)

data class PendingSyncReview(
    val reviewId: String,
    val desktopName: String,
    val androidName: String,
    val autoAddCount: Int,
    val diffs: List<SyncDiffItem>
)

object SyncReviewStateHelper {
    fun selectItemSide(
        current: Map<String, SyncChoice>,
        key: String,
        side: SyncChoice
    ): Map<String, SyncChoice> {
        val next = current.toMutableMap()
        next[key] = side
        return next
    }

    fun allSelected(
        diffs: List<SyncDiffItem>,
        current: Map<String, SyncChoice>,
        side: SyncChoice
    ): Boolean {
        return diffs.isNotEmpty() && diffs.all { current[it.key] == side }
    }

    fun toggleAllForSide(
        diffs: List<SyncDiffItem>,
        current: Map<String, SyncChoice>,
        side: SyncChoice
    ): Map<String, SyncChoice> {
        val next = current.toMutableMap()
        if (allSelected(diffs, current, side)) {
            for (item in diffs) {
                if (next[item.key] == side) {
                    next.remove(item.key)
                }
            }
        } else {
            for (item in diffs) {
                next[item.key] = side
            }
        }
        return next
    }

    fun isComplete(
        diffs: List<SyncDiffItem>,
        current: Map<String, SyncChoice>
    ): Boolean {
        return diffs.isNotEmpty() && diffs.all { current.containsKey(it.key) }
    }

    fun groupedDiffs(
        diffs: List<SyncDiffItem>
    ): List<Pair<SyncReviewSection, List<SyncDiffItem>>> {
        return SyncReviewSection.entries.mapNotNull { section ->
            val items = diffs.filter { it.section == section }
            if (items.isEmpty()) null else section to items
        }
    }

    fun parseCompletedAtMs(raw: Any?, fallbackMs: Long = 0L): Long {
        return when (raw) {
            is Number -> raw.toLong()
            is String -> {
                val trimmed = raw.trim()
                if (trimmed.isEmpty()) return fallbackMs
                trimmed.toLongOrNull() ?: try {
                    Instant.parse(trimmed).toEpochMilli()
                } catch (_: Exception) {
                    fallbackMs
                }
            }
            else -> fallbackMs
        }
    }

    fun formatEpochMsToIso(epochMs: Long): String {
        return Instant.ofEpochMilli(epochMs).toString()
    }

    fun parseEpochMsToDateStr(
        epochMs: Long,
        zoneId: ZoneId = ZoneId.systemDefault()
    ): String {
        return Instant.ofEpochMilli(epochMs).atZone(zoneId).toLocalDate().toString()
    }
}

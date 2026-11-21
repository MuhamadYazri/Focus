package com.yazri.focus.data.sync

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneOffset

class SyncReviewModelsTest {

    private fun sampleDiff(
        key: String,
        section: SyncReviewSection,
        title: String
    ): SyncDiffItem {
        return SyncDiffItem(
            key = key,
            section = section,
            title = title,
            desktop = SyncSideSummary(exists = true, isDeleted = false, label = "Desktop: $title", detail = "Detail D"),
            android = SyncSideSummary(exists = true, isDeleted = false, label = "Phone: $title", detail = "Detail A")
        )
    }

    @Test
    fun selectAndToggleAllRespectsTwoColumnExclusionAndCompleteness() {
        val diffs = listOf(
            sampleDiff("task:t1", SyncReviewSection.TASKS, "Task One"),
            sampleDiff("proj:p1", SyncReviewSection.PROJECTS, "Work"),
            sampleDiff("set:workDuration", SyncReviewSection.SETTINGS, "Focus Duration")
        )

        var choices = emptyMap<String, SyncChoice>()
        assertFalse(SyncReviewStateHelper.isComplete(diffs, choices))

        // Choosing one item leaves others incomplete
        choices = SyncReviewStateHelper.selectItemSide(choices, "task:t1", SyncChoice.ANDROID)
        assertEquals(SyncChoice.ANDROID, choices["task:t1"])
        assertFalse(SyncReviewStateHelper.isComplete(diffs, choices))

        // Switching item to Desktop replaces Android choice cleanly
        choices = SyncReviewStateHelper.selectItemSide(choices, "task:t1", SyncChoice.DESKTOP)
        assertEquals(SyncChoice.DESKTOP, choices["task:t1"])

        // Select All on Android flips all rows to ANDROID and becomes complete
        choices = SyncReviewStateHelper.toggleAllForSide(diffs, choices, SyncChoice.ANDROID)
        assertTrue(SyncReviewStateHelper.allSelected(diffs, choices, SyncChoice.ANDROID))
        assertFalse(SyncReviewStateHelper.allSelected(diffs, choices, SyncChoice.DESKTOP))
        assertTrue(SyncReviewStateHelper.isComplete(diffs, choices))

        // Toggling Android Select All again clears all ANDROID selections
        choices = SyncReviewStateHelper.toggleAllForSide(diffs, choices, SyncChoice.ANDROID)
        assertTrue(choices.isEmpty())
        assertFalse(SyncReviewStateHelper.isComplete(diffs, choices))
    }

    @Test
    fun groupedDiffsOrdersSectionsAndSkipsEmpty() {
        val diffs = listOf(
            sampleDiff("set:dailyGoalHours", SyncReviewSection.SETTINGS, "Daily Goal"),
            sampleDiff("task:t1", SyncReviewSection.TASKS, "Draft report"),
            sampleDiff("sess:s1", SyncReviewSection.SESSIONS, "25m Focus")
        )

        val grouped = SyncReviewStateHelper.groupedDiffs(diffs)
        assertEquals(3, grouped.size)
        assertEquals(SyncReviewSection.TASKS, grouped[0].first)
        assertEquals(SyncReviewSection.SESSIONS, grouped[1].first)
        assertEquals(SyncReviewSection.SETTINGS, grouped[2].first)
    }

    @Test
    fun completedAtParsesIsoAndEpochDeterministically() {
        val iso = "2026-11-15T08:30:00Z"
        val ms = SyncReviewStateHelper.parseCompletedAtMs(iso, 0L)
        assertEquals(iso, SyncReviewStateHelper.formatEpochMsToIso(ms))
        assertEquals("2026-11-15", SyncReviewStateHelper.parseEpochMsToDateStr(ms, ZoneOffset.UTC))
        assertEquals(1700000000000L, SyncReviewStateHelper.parseCompletedAtMs(1700000000000L, 0L))
        assertEquals(42L, SyncReviewStateHelper.parseCompletedAtMs("", 42L))
    }
}

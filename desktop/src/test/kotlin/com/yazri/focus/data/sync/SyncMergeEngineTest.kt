package com.yazri.focus.data.sync

import com.yazri.focus.data.model.DesktopSettings
import com.yazri.focus.data.model.ProjectItem
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.data.model.TaskItem
import org.junit.Assert.*
import org.junit.Test

class SyncMergeEngineTest {

    @Test
    fun testTwoWayTaskMergeWithTimestamps() {
        val t1 = TaskItem(id = "1", title = "Write Code", completed = false, updatedAt = 1000L)
        val t2 = TaskItem(id = "2", title = "Read Docs", completed = false, updatedAt = 1000L)

        // Incoming has updated t1 (completed) and new t3
        val incomingT1 = TaskItem(id = "1", title = "Write Code", completed = true, updatedAt = 2000L)
        val incomingT3 = TaskItem(id = "3", title = "Design UI", completed = false, updatedAt = 1500L)

        val packet = SyncPacket(
            deviceId = "mobile",
            deviceName = "Phone",
            tasks = listOf(incomingT1, incomingT3)
        )

        val result = SyncMergeEngine.merge(
            localTasks = listOf(t1, t2),
            localProjects = emptyList(),
            localSessions = emptyList(),
            localSettings = DesktopSettings(),
            incoming = packet
        )

        assertEquals(3, result.mergedTasks.size)
        val mergedT1 = result.mergedTasks.find { it.id == "1" }
        assertNotNull(mergedT1)
        assertTrue(mergedT1!!.completed) // Incoming won because 2000L > 1000L
        assertEquals(2000L, mergedT1.updatedAt)

        val mergedT2 = result.mergedTasks.find { it.id == "2" }
        assertNotNull(mergedT2)

        val mergedT3 = result.mergedTasks.find { it.id == "3" }
        assertNotNull(mergedT3)
    }

    @Test
    fun testTombstoneSoftDeletePreserved() {
        val localTask = TaskItem(id = "1", title = "Task", completed = false, updatedAt = 1000L, isDeleted = false)
        val deletedTask = TaskItem(id = "1", title = "Task", completed = false, updatedAt = 2000L, isDeleted = true)

        val packet = SyncPacket(
            deviceId = "mobile",
            deviceName = "Phone",
            tasks = listOf(deletedTask)
        )

        val result = SyncMergeEngine.merge(
            localTasks = listOf(localTask),
            localProjects = emptyList(),
            localSessions = emptyList(),
            localSettings = DesktopSettings(),
            incoming = packet
        )

        val merged = result.mergedTasks.find { it.id == "1" }
        assertNotNull(merged)
        assertTrue(merged!!.isDeleted)
    }

    @Test
    fun testSessionUnionDeduplication() {
        val s1 = SessionItem(id = "s1", duration = 25, dateStr = "2026-11-07", completedAt = 1000L)
        val s2 = SessionItem(id = "s2", duration = 25, dateStr = "2026-11-07", completedAt = 2000L)
        val s3 = SessionItem(id = "s3", duration = 50, dateStr = "2026-11-07", completedAt = 3000L)

        // Incoming has duplicate s1 and new s3
        val packet = SyncPacket(
            deviceId = "mobile",
            deviceName = "Phone",
            sessions = listOf(s1, s3)
        )

        val result = SyncMergeEngine.merge(
            localTasks = emptyList(),
            localProjects = emptyList(),
            localSessions = listOf(s1, s2),
            localSettings = DesktopSettings(),
            incoming = packet
        )

        assertEquals(3, result.mergedSessions.size)
        val ids = result.mergedSessions.map { it.id }.toSet()
        assertTrue(ids.containsAll(listOf("s1", "s2", "s3")))
    }

    @Test
    fun testQrEncoding() {
        val payload = "focus://pair?ip=192.168.18.112&port=54321&token=382910&name=Host&id=123"
        val hints = mapOf(
            com.google.zxing.EncodeHintType.ERROR_CORRECTION to com.google.zxing.qrcode.decoder.ErrorCorrectionLevel.M,
            com.google.zxing.EncodeHintType.MARGIN to 1
        )
        val matrix = com.google.zxing.qrcode.QRCodeWriter().encode(payload, com.google.zxing.BarcodeFormat.QR_CODE, 256, 256, hints)
        assertNotNull(matrix)
        assertTrue(matrix.width > 0)
    }
}

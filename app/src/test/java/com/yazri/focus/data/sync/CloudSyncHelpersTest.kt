package com.yazri.focus.data.sync

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CloudSyncHelpersTest {

    @Test
    fun parseCloudQrUri_parsesEncodedUrlAndToken() {
        val raw = "focus-cloud://?url=https%3A%2F%2Ffocus.example.com%2F&token=tok_abc%2B123"
        val parsed = MobileSyncClient.parseCloudQrUri(raw)
        assertNotNull(parsed)
        assertEquals("https://focus.example.com", parsed!!.serverUrl)
        assertEquals("tok_abc+123", parsed.token)
    }

    @Test
    fun parseCloudQrUri_rejectsNonCloudOrIncompleteUri() {
        assertNull(MobileSyncClient.parseCloudQrUri("focus-sync://?ip=192.168.1.10&port=54321&token=123456"))
        assertNull(MobileSyncClient.parseCloudQrUri("focus-cloud://?url=https%3A%2F%2Ffocus.example.com"))
        assertNull(MobileSyncClient.parseCloudQrUri("focus-cloud://?url=ftp%3A%2F%2Fbad&token=abc"))
    }

    @Test
    fun shouldHandleCloudChangeEvent_skipsSelfOriginAndAcceptsOtherDevices() {
        val myId = "android-device-1"
        assertFalse(
            MobileSyncClient.shouldHandleCloudChangeEvent(
                """{"originDeviceId":"android-device-1","serverRev":4}""",
                myId
            )
        )
        assertTrue(
            MobileSyncClient.shouldHandleCloudChangeEvent(
                """{"originDeviceId":"desktop-linux-1","serverRev":5}""",
                myId
            )
        )
        assertFalse(MobileSyncClient.shouldHandleCloudChangeEvent("not-json", myId))
    }
}

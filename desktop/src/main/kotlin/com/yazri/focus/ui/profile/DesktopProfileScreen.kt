package com.yazri.focus.ui.profile

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.sync.DesktopSyncServer
import com.yazri.focus.service.DesktopSoundEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import com.yazri.focus.ui.components.FOCUS_VECTOR_HEIGHT
import com.yazri.focus.ui.components.FOCUS_VECTOR_WIDTH
import com.yazri.focus.ui.components.FocusVectorPath
import com.yazri.focus.ui.components.QrCodeView
import com.yazri.focus.ui.theme.*

@Composable
fun DesktopProfileScreen(
    storage: DesktopStorage,
    soundEngine: DesktopSoundEngine,
    syncServer: DesktopSyncServer? = null,
    modifier: Modifier = Modifier
) {
    val settings by storage.settingsFlow.collectAsState()
    var showQrDialog by remember { mutableStateOf(false) }
    var syncMessage by remember { mutableStateOf<String?>(null) }
    var isSyncingNow by remember { mutableStateOf(false) }
    val coroutineScope = rememberCoroutineScope()

    val isServerRunning = syncServer?.isServerRunning?.collectAsState()?.value ?: false
    val connectedDevice = syncServer?.connectedDeviceName?.collectAsState()?.value
    val lastSync = syncServer?.lastSyncTimestamp?.collectAsState()?.value

    Box(modifier = modifier.fillMaxSize()) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 24.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp)
        ) {
        item {
            Spacer(modifier = Modifier.height(8.dp))
            Column {
                Text(
                    text = "PREFERENCES",
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    letterSpacing = 1.2.sp,
                    color = MossSecondary
                )
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = "Settings & Sync",
                    fontSize = 32.sp,
                    lineHeight = 36.sp,
                    fontWeight = FontWeight.Normal,
                    fontFamily = ClashDisplayFontFamily,
                    letterSpacing = (-0.8).sp,
                    color = InkDark
                )
            }
        }

        // 1. Timer Durations (3-Column Strip)
        item {
            Text(
                text = "TIMER DURATION (MINUTES)",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                color = MossSecondary
            )
            Spacer(modifier = Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                DurationSettingCard(
                    label = "FOCUS",
                    minutes = settings.workDuration,
                    onMinus = { if (settings.workDuration > 1) storage.saveSettings(settings.copy(workDuration = settings.workDuration - 5)) },
                    onPlus = { storage.saveSettings(settings.copy(workDuration = settings.workDuration + 5)) },
                    modifier = Modifier.weight(1f)
                )
                DurationSettingCard(
                    label = "SHORT",
                    minutes = settings.shortBreakDuration,
                    onMinus = { if (settings.shortBreakDuration > 1) storage.saveSettings(settings.copy(shortBreakDuration = settings.shortBreakDuration - 1)) },
                    onPlus = { storage.saveSettings(settings.copy(shortBreakDuration = settings.shortBreakDuration + 1)) },
                    modifier = Modifier.weight(1f)
                )
                DurationSettingCard(
                    label = "LONG",
                    minutes = settings.longBreakDuration,
                    onMinus = { if (settings.longBreakDuration > 1) storage.saveSettings(settings.copy(longBreakDuration = settings.longBreakDuration - 5)) },
                    onPlus = { storage.saveSettings(settings.copy(longBreakDuration = settings.longBreakDuration + 5)) },
                    modifier = Modifier.weight(1f)
                )
            }
        }

        // 2. Soundscape Selection
        item {
            Text(
                text = "AMBIENT SOUNDSCAPE",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                color = MossSecondary
            )
            Spacer(modifier = Modifier.height(8.dp))
            val soundOptions = listOf("none", "rain", "forest", "waves", "cafe", "clock")
            LazyRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                items(soundOptions) { sound ->
                    val isSelected = settings.soundscape == sound
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (isSelected) InkDark else SurfaceWhite)
                            .clickable {
                                val updated = settings.copy(soundscape = sound)
                                storage.saveSettings(updated)
                                if (sound != "none") {
                                    soundEngine.play(sound, updated.soundVolume)
                                } else {
                                    soundEngine.stop()
                                }
                            }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = sound.uppercase(),
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = if (isSelected) TextOnDark else InkDark
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.height(12.dp))

            // Volume Slider
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceWhite)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "VOLUME",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = MossSecondary
                )
                Spacer(modifier = Modifier.width(16.dp))
                Slider(
                    value = settings.soundVolume,
                    onValueChange = { newVol ->
                        storage.saveSettings(settings.copy(soundVolume = newVol))
                        soundEngine.setVolume(newVol)
                    },
                    modifier = Modifier.weight(1f),
                    colors = SliderDefaults.colors(
                        thumbColor = InkDark,
                        activeTrackColor = InkDark,
                        inactiveTrackColor = SurfaceSubtle
                    )
                )
            }
        }

        // 3. Appearance (Dark Theme Toggle)
        item {
            Text(
                text = "APPEARANCE",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                color = MossSecondary
            )
            Spacer(modifier = Modifier.height(8.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceWhite)
                    .clickable {
                        storage.saveSettings(settings.copy(isDarkTheme = !settings.isDarkTheme))
                    }
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Dark Mode",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 14.sp,
                    color = InkDark
                )
                Switch(
                    checked = settings.isDarkTheme,
                    onCheckedChange = { isDark ->
                        storage.saveSettings(settings.copy(isDarkTheme = isDark))
                    },
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = TextOnDark,
                        checkedTrackColor = InkDark,
                        uncheckedThumbColor = MossSecondary,
                        uncheckedTrackColor = SurfaceSubtle
                    )
                )
            }
        }

        // 4. Local Peer-to-Peer Sync Preview Card
        item {
            Text(
                text = "LOCAL DATA SYNC (PEER-TO-PEER)",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                color = MossSecondary
            )
            Spacer(modifier = Modifier.height(8.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceWhite)
                    .padding(16.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Pair with Mobile",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 14.sp,
                        color = InkDark
                    )

                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (isServerRunning) Color(0xFFE8F5E9) else SurfaceSubtle)
                            .padding(horizontal = 8.dp, vertical = 3.dp)
                    ) {
                        Text(
                            text = if (isServerRunning) "ONLINE" else "OFFLINE",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 9.sp,
                            color = if (isServerRunning) Color(0xFF1F5E3B) else MossSecondary
                        )
                    }
                }

                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Sync tasks and focus stats seamlessly over your local Wi-Fi network without any cloud or internet dependency.",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Medium,
                    fontSize = 12.sp,
                    color = MossSecondary,
                    lineHeight = 16.sp
                )

                if (connectedDevice != null) {
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0xFFE8F5E9))
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column {
                            Text(
                                text = "PAIRED DEVICE",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 9.sp,
                                color = MossSecondary
                            )
                            Text(
                                text = connectedDevice,
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.ExtraBold,
                                fontSize = 13.sp,
                                color = Color(0xFF1F5E3B)
                            )
                        }

                        if (lastSync != null) {
                            Text(
                                text = "Last synced: " + java.text.SimpleDateFormat("HH:mm:ss", java.util.Locale.getDefault()).format(java.util.Date(lastSync)),
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Medium,
                                fontSize = 10.sp,
                                color = MossSecondary
                            )
                        }
                    }

                    if (syncMessage != null) {
                        Spacer(modifier = Modifier.height(6.dp))
                        Text(
                            text = syncMessage!!,
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 11.sp,
                            color = if (syncMessage!!.startsWith("✓") || syncMessage!!.contains("Synced")) ActivityGreen else InkDark
                        )
                    }

                    Spacer(modifier = Modifier.height(14.dp))

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        // SYNC NOW Button
                        Box(
                            modifier = Modifier
                                .weight(1.2f)
                                .clip(RoundedCornerShape(8.dp))
                                .background(InkDark)
                                .clickable(enabled = !isSyncingNow) {
                                    isSyncingNow = true
                                    coroutineScope.launch {
                                        withContext(Dispatchers.IO) {
                                            val res = syncServer?.triggerSyncWithMobile() ?: Pair(false, "Server inactive")
                                            syncMessage = if (res.first) "✓ ${res.second}" else res.second
                                            isSyncingNow = false
                                        }
                                    }
                                }
                                .padding(vertical = 10.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = if (isSyncingNow) "SYNCING..." else "SYNC NOW",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 11.sp,
                                color = TextOnDark
                            )
                        }

                        // RE-PAIR / SHOW QR
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(8.dp))
                                .background(SurfaceSubtle)
                                .clickable { showQrDialog = true }
                                .padding(vertical = 10.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = "PAIRING QR",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 11.sp,
                                color = InkDark
                            )
                        }

                        // UNPAIR
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(Color(0xFFFFEBEE))
                                .clickable {
                                    syncServer?.unpair()
                                    syncMessage = null
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = "UNPAIR",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 11.sp,
                                color = ErrorRed
                            )
                        }
                    }
                } else {
                    Spacer(modifier = Modifier.height(14.dp))
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(InkDark)
                            .clickable { showQrDialog = true }
                            .padding(vertical = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "SHOW PAIRING QR CODE",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = TextOnDark
                        )
                    }
                }
            }
        }

        // 5. Stylized 3D FOCUS Banner
        item {
            Spacer(modifier = Modifier.height(16.dp))
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(90.dp),
                contentAlignment = Alignment.Center
            ) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val scaleX = size.width / FOCUS_VECTOR_WIDTH
                    val scaleY = size.height / FOCUS_VECTOR_HEIGHT
                    val finalScale = minOf(scaleX, scaleY) * 0.9f

                    scale(finalScale, finalScale) {
                        drawPath(FocusVectorPath, color = Color(0xFF111111).copy(alpha = 0.15f))
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
        }
    }

    // In-window QR Modal Overlay (Cross-platform Skia modal, immune to AWT dialog bugs)
    if (showQrDialog && syncServer != null) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.65f))
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null
                ) { showQrDialog = false },
            contentAlignment = Alignment.Center
        ) {
            Column(
                modifier = Modifier
                    .width(420.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(SurfaceWhite)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null
                    ) { /* prevent click propagation */ }
                    .padding(24.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Text(
                    text = "PAIR DEVICE",
                    fontFamily = StyroFontFamily,
                    fontWeight = FontWeight.Black,
                    fontSize = 20.sp,
                    color = InkDark,
                    letterSpacing = (-0.5).sp
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Scan with Focus Mobile on the same Wi-Fi",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Medium,
                    fontSize = 11.sp,
                    color = MossSecondary
                )

                Spacer(modifier = Modifier.height(16.dp))

                // QR Code View
                QrCodeView(
                    content = syncServer.getPairingQrPayload(),
                    size = 200.dp,
                    backgroundColor = CanvasBg
                )

                Spacer(modifier = Modifier.height(16.dp))

                // 6-digit PIN code
                Text(
                    text = "PAIRING CODE",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    color = MossSecondary,
                    letterSpacing = 1.sp
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = syncServer.pairingToken.chunked(3).joinToString(" "),
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 26.sp,
                    color = InkDark,
                    letterSpacing = 2.sp
                )

                Spacer(modifier = Modifier.height(10.dp))
                Text(
                    text = "Wi-Fi: ${syncServer.getLanIpAddress()}:${syncServer.port}",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 12.sp,
                    color = InkDark
                )
                Text(
                    text = "USB / ADB: 127.0.0.1:${syncServer.port}",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Normal,
                    fontSize = 10.sp,
                    color = MossSecondary
                )

                Spacer(modifier = Modifier.height(20.dp))

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(SurfaceSubtle)
                        .clickable { showQrDialog = false }
                        .padding(vertical = 11.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "CLOSE",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 12.sp,
                        color = InkDark
                    )
                }
            }
        }
    }
}
}


@Composable
private fun DurationSettingCard(
    label: String,
    minutes: Int,
    onMinus: () -> Unit,
    onPlus: () -> Unit,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(SurfaceWhite)
            .padding(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 10.sp,
            color = MossSecondary
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "$minutes",
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.ExtraBold,
            fontSize = 20.sp,
            color = InkDark
        )
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(SurfaceSubtle)
                    .clickable(onClick = onMinus),
                contentAlignment = Alignment.Center
            ) {
                Text(text = "-", fontWeight = FontWeight.Bold, fontSize = 14.sp, color = InkDark)
            }
            Box(
                modifier = Modifier
                    .size(24.dp)
                    .clip(CircleShape)
                    .background(SurfaceSubtle)
                    .clickable(onClick = onPlus),
                contentAlignment = Alignment.Center
            ) {
                Text(text = "+", fontWeight = FontWeight.Bold, fontSize = 14.sp, color = InkDark)
            }
        }
    }
}

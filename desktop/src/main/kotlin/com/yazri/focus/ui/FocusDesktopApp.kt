package com.yazri.focus.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Timer
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.sync.DesktopSyncServer
import com.yazri.focus.service.DesktopSoundEngine
import com.yazri.focus.service.DesktopTimerEngine
import com.yazri.focus.ui.analytics.DesktopAnalyticsScreen
import com.yazri.focus.ui.profile.DesktopProfileScreen
import com.yazri.focus.ui.tasks.DesktopTasksScreen
import com.yazri.focus.ui.theme.*
import com.yazri.focus.ui.timer.DesktopTimerScreen

@Composable
fun FocusDesktopApp(
    storage: DesktopStorage,
    soundEngine: DesktopSoundEngine,
    timerEngine: DesktopTimerEngine,
    syncServer: DesktopSyncServer? = null,
    onTitleChange: (String) -> Unit = {}
) {
    val settings by storage.settingsFlow.collectAsState()
    val timeLeft by timerEngine.timeLeft.collectAsState()
    val isRunning by timerEngine.isRunning.collectAsState()
    val timerMode by timerEngine.timerMode.collectAsState()

    var activeTab by remember { mutableStateOf("timer") }

    // Update window title dynamically with active countdown
    LaunchedEffect(timeLeft, isRunning, timerMode) {
        val mins = timeLeft / 60
        val secs = timeLeft % 60
        val formatted = "%02d:%02d".format(mins, secs)
        val modeLabel = if (timerMode == "work") "Focus" else "Break"
        val stateLabel = if (isRunning) "▶" else "⏸"
        onTitleChange("$stateLabel $formatted - $modeLabel | Focus")
    }

    FocusTheme(darkTheme = settings.isDarkTheme) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(CanvasBg)
        ) {
            Column(
                modifier = Modifier.fillMaxSize()
            ) {
                // Top Navigation Header
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 24.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Text(
                            text = "FOCUS",
                            fontFamily = StyroFontFamily,
                            fontWeight = FontWeight.Black,
                            fontSize = 20.sp,
                            color = InkDark,
                            letterSpacing = (-0.5).sp
                        )
                        if (isRunning) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(ActivityGreen)
                            )
                        }
                    }

                    // Navigation Pill Dock
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(24.dp))
                            .background(SurfaceWhite)
                            .raised(
                                shape = RoundedCornerShape(24.dp),
                                color = SurfaceWhite,
                                elevation = 3.dp
                            )
                            .padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        DesktopNavTabItem(
                            tabKey = "tasks",
                            label = "Today",
                            selected = activeTab == "tasks",
                            onClick = { activeTab = "tasks" }
                        )
                        DesktopNavTabItem(
                            tabKey = "timer",
                            label = "Timer",
                            selected = activeTab == "timer",
                            onClick = { activeTab = "timer" }
                        )
                        DesktopNavTabItem(
                            tabKey = "analytics",
                            label = "Reports",
                            selected = activeTab == "analytics",
                            onClick = { activeTab = "analytics" }
                        )
                        DesktopNavTabItem(
                            tabKey = "settings",
                            label = "Settings",
                            selected = activeTab == "settings",
                            onClick = { activeTab = "settings" }
                        )
                    }
                }

                // Active Tab Content
                Box(modifier = Modifier.weight(1f)) {
                    when (activeTab) {
                        "tasks" -> DesktopTasksScreen(
                            storage = storage,
                            timerEngine = timerEngine,
                            onNavigateToTimer = { activeTab = "timer" }
                        )
                        "timer" -> DesktopTimerScreen(
                            timerEngine = timerEngine
                        )
                        "analytics" -> DesktopAnalyticsScreen(
                            storage = storage
                        )
                        "settings" -> DesktopProfileScreen(
                            storage = storage,
                            soundEngine = soundEngine,
                            syncServer = syncServer
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DesktopNavTabItem(
    tabKey: String,
    label: String,
    selected: Boolean,
    onClick: () -> Unit
) {
    val bg = if (selected) InkDark else Color.Transparent
    val fg = if (selected) TextOnDark else MossSecondary

    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(20.dp))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        DesktopNavSvgIcon(
            tabKey = tabKey,
            tint = fg,
            modifier = Modifier.size(15.dp)
        )
        Spacer(modifier = Modifier.width(6.dp))
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.SemiBold,
            fontSize = 11.sp,
            color = fg
        )
    }
}

@Composable
private fun DesktopNavSvgIcon(
    tabKey: String,
    tint: Color,
    modifier: Modifier = Modifier
) {
    androidx.compose.foundation.Canvas(modifier = modifier) {
        val scaleX = size.width / 24f
        val scaleY = size.height / 24f
        val strokeWidth = 1.8f * scaleX
        val stroke = androidx.compose.ui.graphics.drawscope.Stroke(
            width = strokeWidth,
            cap = androidx.compose.ui.graphics.StrokeCap.Round,
            join = androidx.compose.ui.graphics.StrokeJoin.Round
        )

        when (tabKey) {
            "tasks" -> {
                // Calendar / Task outline
                drawRoundRect(
                    color = tint,
                    topLeft = androidx.compose.ui.geometry.Offset(3.5f * scaleX, 4.5f * scaleY),
                    size = androidx.compose.ui.geometry.Size(17f * scaleX, 16f * scaleY),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(3.5f * scaleX, 3.5f * scaleY),
                    style = stroke
                )
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(16f * scaleX, 2.5f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(16f * scaleX, 6f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(8f * scaleX, 2.5f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(8f * scaleX, 6f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(3.5f * scaleX, 9.5f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(20.5f * scaleX, 9.5f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
            }
            "timer" -> {
                // Clock outline
                drawCircle(
                    color = tint,
                    radius = 8.5f * scaleX,
                    center = androidx.compose.ui.geometry.Offset(12f * scaleX, 12f * scaleY),
                    style = stroke
                )
                val path = androidx.compose.ui.graphics.Path().apply {
                    moveTo(12f * scaleX, 7.5f * scaleY)
                    lineTo(12f * scaleX, 12f * scaleY)
                    lineTo(15f * scaleX, 13.8f * scaleY)
                }
                drawPath(path = path, color = tint, style = stroke)
            }
            "analytics" -> {
                // 3 Bar charts
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(6.5f * scaleX, 19f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(6.5f * scaleX, 13.5f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(12f * scaleX, 19f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(12f * scaleX, 5.5f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
                drawLine(
                    color = tint,
                    start = androidx.compose.ui.geometry.Offset(17.5f * scaleX, 19f * scaleY),
                    end = androidx.compose.ui.geometry.Offset(17.5f * scaleX, 10f * scaleY),
                    strokeWidth = strokeWidth,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round
                )
            }
            "settings" -> {
                // User / Settings silhouette
                drawCircle(
                    color = tint,
                    radius = 3.8f * scaleX,
                    center = androidx.compose.ui.geometry.Offset(12f * scaleX, 8.2f * scaleY),
                    style = stroke
                )
                drawArc(
                    color = tint,
                    startAngle = 180f,
                    sweepAngle = 180f,
                    useCenter = false,
                    topLeft = androidx.compose.ui.geometry.Offset(5.5f * scaleX, 13.2f * scaleY),
                    size = androidx.compose.ui.geometry.Size(13f * scaleX, 11f * scaleY),
                    style = stroke
                )
            }
        }
    }
}

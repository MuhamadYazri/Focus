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
                    Text(
                        text = "FOCUS",
                        fontFamily = StyroFontFamily,
                        fontWeight = FontWeight.Black,
                        fontSize = 20.sp,
                        color = InkDark,
                        letterSpacing = (-0.5).sp
                    )

                    // Navigation Pill Dock
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(24.dp))
                            .background(SurfaceWhite)
                            .raised(
                                shape = RoundedCornerShape(24.dp),
                                color = SurfaceWhite,
                                elevation = 2.dp
                            )
                            .padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        NavTabItem(
                            icon = Icons.Default.CheckCircle,
                            label = "Tasks",
                            selected = activeTab == "tasks",
                            onClick = { activeTab = "tasks" }
                        )
                        NavTabItem(
                            icon = Icons.Default.Timer,
                            label = "Timer",
                            selected = activeTab == "timer",
                            onClick = { activeTab = "timer" }
                        )
                        NavTabItem(
                            icon = Icons.Default.BarChart,
                            label = "Reports",
                            selected = activeTab == "analytics",
                            onClick = { activeTab = "analytics" }
                        )
                        NavTabItem(
                            icon = Icons.Default.Settings,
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
private fun NavTabItem(
    icon: ImageVector,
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
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = fg,
            modifier = Modifier.size(14.dp)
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

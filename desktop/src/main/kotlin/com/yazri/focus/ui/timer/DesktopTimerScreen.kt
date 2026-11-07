package com.yazri.focus.ui.timer

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.service.DesktopTimerEngine
import com.yazri.focus.ui.components.RollingTwoDigits
import com.yazri.focus.ui.theme.*

@Composable
fun DesktopTimerScreen(
    timerEngine: DesktopTimerEngine,
    modifier: Modifier = Modifier
) {
    val timerMode by timerEngine.timerMode.collectAsState()
    val timeLeft by timerEngine.timeLeft.collectAsState()
    val isRunning by timerEngine.isRunning.collectAsState()
    val activeTask by timerEngine.activeTask.collectAsState()
    val cycleCount by timerEngine.cycleCount.collectAsState()

    val minutes = timeLeft / 60
    val seconds = timeLeft % 60

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Spacer(modifier = Modifier.height(16.dp))

        // 1. Mode Pill Selector: FOCUS | SHORT | LONG
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(20.dp))
                .background(SurfaceSubtle)
                .padding(4.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            ModePillItem(
                label = "FOCUS",
                selected = timerMode == "work",
                onClick = { timerEngine.setMode("work") }
            )
            ModePillItem(
                label = "SHORT",
                selected = timerMode == "short_break",
                onClick = { timerEngine.setMode("short_break") }
            )
            ModePillItem(
                label = "LONG",
                selected = timerMode == "long_break",
                onClick = { timerEngine.setMode("long_break") }
            )
        }

        Spacer(modifier = Modifier.height(24.dp))

        // 2. Active Task or Cycle Indicator
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(12.dp))
                .background(SurfaceSubtle)
                .padding(horizontal = 14.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            val taskTitle = activeTask?.title
            if (taskTitle != null) {
                Text(
                    text = "TASK: ",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = MossSecondary
                )
                Text(
                    text = taskTitle.take(24) + if (taskTitle.length > 24) "..." else "",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp,
                    color = InkDark
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = "(${activeTask?.completedPomos}/${activeTask?.estimatedPomos})",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = MossSecondary
                )
            } else {
                Text(
                    text = "CYCLE $cycleCount / 4",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = MossSecondary
                )
            }
        }

        Spacer(modifier = Modifier.height(24.dp))

        // 3. Swiss 2-Tier Clash Display Rolling Digits Hero
        Column(
            modifier = Modifier.width(IntrinsicSize.Min),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            // Top Hairline
            HorizontalDivider(
                thickness = 1.dp,
                color = BorderHairline,
                modifier = Modifier.fillMaxWidth()
            )

            // Minutes Row with "min" tag
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(105.dp),
                contentAlignment = Alignment.Center
            ) {
                RollingTwoDigits(
                    value = minutes,
                    fontSize = 128.sp,
                    color = MossSecondary,
                    height = 105.dp,
                    fontFamily = ClashDisplayFontFamily,
                    verticalShift = (-6).dp
                )

                Text(
                    text = "min",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp,
                    color = MossSecondary,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 4.dp, bottom = 4.dp)
                )
            }

            // Mid Hairline Divider
            HorizontalDivider(
                thickness = 1.dp,
                color = BorderHairline,
                modifier = Modifier.fillMaxWidth()
            )

            // Seconds Row with "sec" tag
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(140.dp),
                contentAlignment = Alignment.Center
            ) {
                RollingTwoDigits(
                    value = seconds,
                    fontSize = 128.sp,
                    color = InkDark,
                    height = 140.dp,
                    fontFamily = ClashDisplayFontFamily,
                    verticalShift = (-4).dp
                )

                Text(
                    text = "sec",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp,
                    color = InkDark,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 4.dp, bottom = 4.dp)
                )
            }

            // Bottom Hairline
            HorizontalDivider(
                thickness = 1.dp,
                color = BorderHairline,
                modifier = Modifier.fillMaxWidth()
            )
        }

        Spacer(modifier = Modifier.height(32.dp))

        // 4. Control Bar: Restart | Play/Pause | Skip
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Restart button
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(SurfaceSubtle)
                    .clickable { timerEngine.restart() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Refresh,
                    contentDescription = "Restart",
                    tint = InkDark,
                    modifier = Modifier.size(20.dp)
                )
            }

            Spacer(modifier = Modifier.width(28.dp))

            // Main Play / Pause Circle
            Box(
                modifier = Modifier
                    .size(76.dp)
                    .raisedDark(
                        shape = CircleShape,
                        color = InkDark,
                        elevation = 8.dp
                    )
                    .clickable { timerEngine.togglePlay() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = if (isRunning) Icons.Outlined.Pause else Icons.Default.PlayArrow,
                    contentDescription = if (isRunning) "Pause" else "Play",
                    tint = TextOnDark,
                    modifier = Modifier.size(36.dp)
                )
            }

            Spacer(modifier = Modifier.width(28.dp))

            // Skip button
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(SurfaceSubtle)
                    .clickable { timerEngine.skip() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.SkipNext,
                    contentDescription = "Skip",
                    tint = InkDark,
                    modifier = Modifier.size(20.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(36.dp))
    }
}

@Composable
private fun ModePillItem(
    label: String,
    selected: Boolean,
    onClick: () -> Unit
) {
    val bgColor = if (selected) InkDark else Color.Transparent
    val textColor = if (selected) TextOnDark else MossSecondary

    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .background(bgColor)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 7.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 11.sp,
            color = textColor
        )
    }
}

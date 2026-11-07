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

    val today = remember { java.time.LocalDate.now() }
    val dateFormatted = remember(today) {
        today.format(java.time.format.DateTimeFormatter.ofPattern("EEE, d MMM", java.util.Locale.US)).uppercase()
    }

    val editorialTitle = remember(activeTask, timerMode) {
        if (activeTask != null && activeTask?.title?.isNotBlank() == true) {
            val words = activeTask!!.title.trim().split(Regex("\\s+"))
            if (words.size <= 2) words.joinToString(" ")
            else "${words.take(2).joinToString(" ")}\n${words.drop(2).take(2).joinToString(" ")}"
        } else {
            when (timerMode) {
                "work" -> "Focus\nSession"
                "short_break" -> "Short\nBreak"
                else -> "Long\nBreak"
            }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Spacer(modifier = Modifier.height(8.dp))

        // 1. Editorial Header matching Mobile
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top
        ) {
            Column {
                Text(
                    text = dateFormatted,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    letterSpacing = 1.2.sp,
                    color = MossSecondary
                )
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = editorialTitle,
                    fontSize = 28.sp,
                    lineHeight = 32.sp,
                    fontWeight = FontWeight.Normal,
                    fontFamily = ClashDisplayFontFamily,
                    letterSpacing = (-0.8).sp,
                    color = InkDark
                )
            }

            // Active Cycle Pill
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(12.dp))
                    .background(SurfaceSubtle)
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                Text(
                    text = if (activeTask != null) {
                        "${activeTask?.completedPomos}/${activeTask?.estimatedPomos} POMO"
                    } else {
                        "CYCLE $cycleCount/4"
                    },
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    color = MossSecondary
                )
            }
        }

        Spacer(modifier = Modifier.height(14.dp))

        // 2. Mode Pill Selector: FOCUS | SHORT BREAK | LONG BREAK
        Row(
            modifier = Modifier
                .clip(CircleShape)
                .background(SurfaceSubtle)
                .inset(CircleShape, SurfaceSubtle, depth = 3.dp)
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            ModePillItem(
                label = "FOCUS",
                selected = timerMode == "work",
                onClick = { timerEngine.setMode("work") }
            )
            ModePillItem(
                label = "SHORT BREAK",
                selected = timerMode == "short_break",
                onClick = { timerEngine.setMode("short_break") }
            )
            ModePillItem(
                label = "LONG BREAK",
                selected = timerMode == "long_break",
                onClick = { timerEngine.setMode("long_break") }
            )
        }

        Spacer(modifier = Modifier.height(16.dp))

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
                    .height(115.dp),
                contentAlignment = Alignment.Center
            ) {
                RollingTwoDigits(
                    value = minutes,
                    fontSize = 124.sp,
                    color = MossSecondary,
                    height = 115.dp,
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
                    .height(135.dp),
                contentAlignment = Alignment.Center
            ) {
                RollingTwoDigits(
                    value = seconds,
                    fontSize = 124.sp,
                    color = InkDark,
                    height = 135.dp,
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

        Spacer(modifier = Modifier.height(20.dp))

        // 4. Control Bar: Restart | Play/Pause | Skip
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Restart button
            Box(
                modifier = Modifier
                    .size(46.dp)
                    .raised(
                        shape = CircleShape,
                        color = SurfaceWhite,
                        elevation = 4.dp
                    )
                    .clickable { timerEngine.restart() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Refresh,
                    contentDescription = "Restart",
                    tint = InkDark,
                    modifier = Modifier.size(19.dp)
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
                    modifier = Modifier.size(34.dp)
                )
            }

            Spacer(modifier = Modifier.width(28.dp))

            // Skip button
            Box(
                modifier = Modifier
                    .size(46.dp)
                    .raised(
                        shape = CircleShape,
                        color = SurfaceWhite,
                        elevation = 4.dp
                    )
                    .clickable { timerEngine.skip() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.SkipNext,
                    contentDescription = "Skip",
                    tint = InkDark,
                    modifier = Modifier.size(19.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(20.dp))
    }
}

@Composable
private fun ModePillItem(
    label: String,
    selected: Boolean,
    onClick: () -> Unit
) {
    val textColor = if (selected) TextOnDark else MossSecondary

    Box(
        modifier = Modifier
            .clip(CircleShape)
            .then(
                if (selected) Modifier.raisedDark(CircleShape, InkDark, elevation = 3.dp)
                else Modifier.background(Color.Transparent)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            fontSize = 10.5.sp,
            color = textColor
        )
    }
}

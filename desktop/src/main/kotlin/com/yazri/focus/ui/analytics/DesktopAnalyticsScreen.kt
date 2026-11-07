package com.yazri.focus.ui.analytics

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.ui.theme.*
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters

@Composable
fun DesktopAnalyticsScreen(
    storage: DesktopStorage,
    modifier: Modifier = Modifier
) {
    val sessions by storage.sessionsFlow.collectAsState()
    var selectedTimeframe by remember { mutableStateOf("WEEKLY") }

    val totalMinutes = sessions.sumOf { it.duration }
    val totalHours = totalMinutes / 60
    val remMinutes = totalMinutes % 60
    val totalSessions = sessions.size

    // Calculate unique focus days streak
    val uniqueDays = sessions.map { it.dateStr }.distinct().sortedDescending()
    val streak = calculateStreak(uniqueDays)

    // Calculate 7-day week activity (Monday to Sunday)
    val today = remember { LocalDate.now() }
    val monday = remember(today) { today.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY)) }
    val weekDays = remember(monday) { (0..6).map { monday.plusDays(it.toLong()) } }
    val weekDayMinutes = remember(sessions, weekDays) {
        weekDays.map { day ->
            val dayStr = day.format(DateTimeFormatter.ISO_LOCAL_DATE)
            val mins = sessions.filter { it.dateStr == dayStr }.sumOf { it.duration }
            Pair(day, mins)
        }
    }
    val maxMins = remember(weekDayMinutes) { weekDayMinutes.maxOfOrNull { it.second }?.coerceAtLeast(60) ?: 60 }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp)
    ) {
        Spacer(modifier = Modifier.height(8.dp))

        // 1. Editorial Header matching Mobile
        Column {
            Text(
                text = "ANALYTICS",
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
                letterSpacing = 1.2.sp,
                color = MossSecondary
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = "Focus Reports",
                fontSize = 32.sp,
                lineHeight = 36.sp,
                fontWeight = FontWeight.Normal,
                fontFamily = ClashDisplayFontFamily,
                letterSpacing = (-0.8).sp,
                color = InkDark
            )
        }

        Spacer(modifier = Modifier.height(14.dp))

        // 2. Timeframe Segmented Switcher (ALL | DAILY | WEEKLY | MONTHLY)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(CircleShape)
                .background(SurfaceSubtle)
                .inset(CircleShape, SurfaceSubtle, depth = 3.dp)
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            listOf("ALL", "DAILY", "WEEKLY", "MONTHLY").forEach { timeframe ->
                val isSelected = selectedTimeframe == timeframe
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(CircleShape)
                        .then(
                            if (isSelected) Modifier.raisedDark(CircleShape, InkDark, elevation = 3.dp)
                            else Modifier.background(Color.Transparent)
                        )
                        .clickable { selectedTimeframe = timeframe }
                        .padding(vertical = 5.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = timeframe,
                        fontFamily = ClashDisplayFontFamily,
                        fontSize = 10.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                        color = if (isSelected) TextOnDark else InkDark
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(14.dp))

        // 3. 3-Column KPI Summary Cards
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            KpiCard(
                label = "FOCUS TIME",
                value = if (totalHours > 0) "${totalHours}h ${remMinutes}m" else "${remMinutes}m",
                modifier = Modifier.weight(1f)
            )
            KpiCard(
                label = "SESSIONS",
                value = "$totalSessions",
                modifier = Modifier.weight(1f)
            )
            KpiCard(
                label = "STREAK",
                value = "$streak DAYS",
                modifier = Modifier.weight(1f)
            )
        }

        Spacer(modifier = Modifier.height(16.dp))

        // 4. 7-Day Activity Capsule Chart matching Mobile ActivityCapsuleChart
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(SurfaceWhite)
                .raised(RoundedCornerShape(16.dp), SurfaceWhite, elevation = 3.dp)
                .padding(14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "THIS WEEK'S ACTIVITY",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    letterSpacing = 1.sp,
                    color = MossSecondary
                )
                Text(
                    text = "PEAK: ${maxMins}M",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    color = MossSecondary
                )
            }

            Spacer(modifier = Modifier.height(12.dp))

            // 7 Vertical Capsule Bars
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(95.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.Bottom
            ) {
                val dayLabels = listOf("M", "T", "W", "T", "F", "S", "S")
                weekDayMinutes.forEachIndexed { idx, (day, mins) ->
                    val isToday = day == today
                    val ratio = (mins.toFloat() / maxMins).coerceIn(0f, 1f)

                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Bottom,
                        modifier = Modifier.fillMaxHeight()
                    ) {
                        // Capsule Track
                        Box(
                            modifier = Modifier
                                .width(16.dp)
                                .height(72.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (isToday) Color(0xFFE2E7DF) else SurfaceSubtle),
                            contentAlignment = Alignment.BottomCenter
                        ) {
                            if (mins > 0) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .fillMaxHeight(fraction = ratio.coerceAtLeast(0.12f))
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (isToday) InkDark else ActivityGreen)
                                )
                            }
                        }

                        Spacer(modifier = Modifier.height(4.dp))

                        Text(
                            text = dayLabels[idx],
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = if (isToday) FontWeight.Bold else FontWeight.Medium,
                            fontSize = 10.sp,
                            color = if (isToday) InkDark else MossSecondary
                        )
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        Text(
            text = "RECENT SESSIONS",
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 11.sp,
            letterSpacing = 0.5.sp,
            color = MossSecondary
        )

        Spacer(modifier = Modifier.height(8.dp))

        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (sessions.isEmpty()) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 24.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "NO SESSIONS RECORDED YET",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 13.sp,
                            color = MossSecondary
                        )
                    }
                }
            }

            items(sessions.reversed().take(20)) { session ->
                SessionRow(session)
            }
        }
    }
}

@Composable
private fun KpiCard(
    label: String,
    value: String,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(SurfaceWhite)
            .raised(
                shape = RoundedCornerShape(14.dp),
                color = SurfaceWhite,
                elevation = 2.dp
            )
            .padding(12.dp)
    ) {
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 9.sp,
            color = MossSecondary,
            letterSpacing = 0.5.sp
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = value,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.ExtraBold,
            fontSize = 16.sp,
            color = InkDark
        )
    }
}

@Composable
private fun SessionRow(session: SessionItem) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(SurfaceWhite)
            .raised(
                shape = RoundedCornerShape(12.dp),
                color = SurfaceWhite,
                elevation = 1.dp
            )
            .padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column {
            Text(
                text = "${session.duration} MIN FOCUS",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 13.sp,
                color = InkDark
            )
            Text(
                text = session.dateStr,
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 11.sp,
                color = MossSecondary
            )
        }

        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(6.dp))
                .background(SurfaceSubtle)
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            Text(
                text = "COMPLETED",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 9.sp,
                color = ActivityGreen
            )
        }
    }
}

private fun calculateStreak(sortedDescendingDateStrings: List<String>): Int {
    if (sortedDescendingDateStrings.isEmpty()) return 0
    val today = LocalDate.now()
    var current = today
    var streak = 0

    val dateSet = sortedDescendingDateStrings.mapNotNull {
        try {
            LocalDate.parse(it, DateTimeFormatter.ISO_LOCAL_DATE)
        } catch (_: Exception) {
            null
        }
    }.toSet()

    // If today is not in set, check if yesterday was (streak can still be active)
    if (!dateSet.contains(current)) {
        current = current.minusDays(1)
        if (!dateSet.contains(current)) return 0
    }

    while (dateSet.contains(current)) {
        streak++
        current = current.minusDays(1)
    }

    return streak
}

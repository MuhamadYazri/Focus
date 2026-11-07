package com.yazri.focus.ui.analytics

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.model.SessionItem
import com.yazri.focus.ui.theme.*
import java.time.LocalDate
import java.time.format.DateTimeFormatter

@Composable
fun DesktopAnalyticsScreen(
    storage: DesktopStorage,
    modifier: Modifier = Modifier
) {
    val sessions by storage.sessionsFlow.collectAsState()

    val totalMinutes = sessions.sumOf { it.duration }
    val totalHours = totalMinutes / 60
    val remMinutes = totalMinutes % 60
    val totalSessions = sessions.size

    // Calculate unique focus days streak
    val uniqueDays = sessions.map { it.dateStr }.distinct().sortedDescending()
    val today = LocalDate.now().format(DateTimeFormatter.ISO_LOCAL_DATE)
    val streak = calculateStreak(uniqueDays)

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp)
    ) {
        Spacer(modifier = Modifier.height(16.dp))

        // REPORTS Header
        Text(
            text = "REPORTS",
            fontFamily = StyroFontFamily,
            fontWeight = FontWeight.Black,
            fontSize = 32.sp,
            color = InkDark,
            letterSpacing = (-1).sp
        )

        Spacer(modifier = Modifier.height(20.dp))

        // 3-Column KPI Summary Cards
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
                value = "$streak D",
                modifier = Modifier.weight(1f)
            )
        }

        Spacer(modifier = Modifier.height(24.dp))

        Text(
            text = "RECENT SESSIONS",
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 12.sp,
            color = MossSecondary
        )

        Spacer(modifier = Modifier.height(12.dp))

        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (sessions.isEmpty()) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 40.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "NO SESSIONS RECORDED YET",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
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
            .clip(RoundedCornerShape(12.dp))
            .background(SurfaceWhite)
            .raised(
                shape = RoundedCornerShape(12.dp),
                color = SurfaceWhite,
                elevation = 2.dp
            )
            .padding(14.dp)
    ) {
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 9.sp,
            color = MossSecondary,
            letterSpacing = 0.5.sp
        )
        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = value,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.ExtraBold,
            fontSize = 18.sp,
            color = InkDark
        )
    }
}

@Composable
private fun SessionRow(session: SessionItem) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(SurfaceWhite)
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
                color = MossSecondary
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

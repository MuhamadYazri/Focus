package com.yazri.focus.ui.tasks

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.yazri.focus.data.DesktopStorage
import com.yazri.focus.data.model.ProjectItem
import com.yazri.focus.data.model.TaskItem
import com.yazri.focus.service.DesktopTimerEngine
import com.yazri.focus.ui.theme.*

import androidx.compose.foundation.border
import androidx.compose.ui.text.style.TextDecoration
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

@Composable
fun DesktopTasksScreen(
    storage: DesktopStorage,
    timerEngine: DesktopTimerEngine,
    onNavigateToTimer: () -> Unit,
    modifier: Modifier = Modifier
) {
    val tasks by storage.tasksFlow.collectAsState()
    val projects by storage.projectsFlow.collectAsState()
    val sessions by storage.sessionsFlow.collectAsState()
    val activeTask by timerEngine.activeTask.collectAsState()

    var filterTab by remember { mutableStateOf("ALL") }
    var selectedProjectId by remember { mutableStateOf<String?>(null) }
    var newTaskTitle by remember { mutableStateOf("") }
    var showAddInput by remember { mutableStateOf(false) }

    val todayDateStr = remember { LocalDate.now().format(DateTimeFormatter.ISO_LOCAL_DATE) }
    val todaySessions = sessions.filter { it.dateStr == todayDateStr }
    val todayMinutes = todaySessions.sumOf { it.duration }
    val todayHours = todayMinutes / 60f
    val targetHours = 4.0f
    val progressPercent = (todayHours / targetHours).coerceIn(0f, 1f)

    val today = remember { LocalDate.now() }
    val dateFormatted = remember(today) {
        today.format(DateTimeFormatter.ofPattern("EEE, d MMM", Locale.US)).uppercase()
    }

    val activeTasks = tasks.filter { !it.completed && !it.isDeleted && (selectedProjectId == null || it.projectId == selectedProjectId) }
    val completedTasks = tasks.filter { it.completed && !it.isDeleted && (selectedProjectId == null || it.projectId == selectedProjectId) }

    val displayedTasks = when (filterTab) {
        "ACTIVE" -> activeTasks
        "COMPLETED" -> completedTasks
        else -> activeTasks + completedTasks
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp)
    ) {
        Spacer(modifier = Modifier.height(8.dp))

        // 1. Editorial Header matching Mobile
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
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
                    text = "Focus Tasks",
                    fontSize = 32.sp,
                    lineHeight = 36.sp,
                    fontWeight = FontWeight.Normal,
                    fontFamily = ClashDisplayFontFamily,
                    letterSpacing = (-0.8).sp,
                    color = InkDark
                )
            }

            // '+' Button
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .raised(CircleShape, SurfaceWhite, elevation = 6.dp)
                    .clickable { showAddInput = !showAddInput },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Add,
                    contentDescription = "Add focus task",
                    tint = InkDark,
                    modifier = Modifier.size(20.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        // 2. Daily Goal Progress Hero Card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(SurfaceWhite)
                .raised(RoundedCornerShape(16.dp), SurfaceWhite, elevation = 3.dp)
                .padding(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "TODAY'S FOCUS",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 10.sp,
                    letterSpacing = 1.sp,
                    color = MossSecondary
                )
                Text(
                    text = "%.1fh / %.1fh".format(todayHours, targetHours),
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 12.sp,
                    color = InkDark
                )
            }

            Spacer(modifier = Modifier.height(10.dp))

            // Progress Bar Track
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(CircleShape)
                    .background(SurfaceSubtle)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(fraction = progressPercent)
                        .fillMaxHeight()
                        .clip(CircleShape)
                        .background(ActivityGreen)
                )
            }
        }

        Spacer(modifier = Modifier.height(14.dp))

        // 3. Filter Pill Switcher (ALL | ACTIVE | COMPLETED)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(CircleShape)
                .background(SurfaceSubtle)
                .inset(CircleShape, SurfaceSubtle, depth = 3.dp)
                .padding(3.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            listOf("ALL", "ACTIVE", "COMPLETED").forEach { tab ->
                val isSelected = filterTab == tab
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(CircleShape)
                        .then(
                            if (isSelected) Modifier.raisedDark(CircleShape, InkDark, elevation = 3.dp)
                            else Modifier.background(Color.Transparent)
                        )
                        .clickable { filterTab = tab }
                        .padding(vertical = 6.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = tab,
                        fontFamily = ClashDisplayFontFamily,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                        color = if (isSelected) TextOnDark else InkDark
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        // Quick Entry Input Bar (Always accessible or expanded via +)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(SurfaceWhite)
                .raised(RoundedCornerShape(12.dp), SurfaceWhite, elevation = 2.dp)
                .padding(horizontal = 14.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            TextField(
                value = newTaskTitle,
                onValueChange = { newTaskTitle = it },
                placeholder = {
                    Text(
                        text = "What are you working on?",
                        color = MossSecondary,
                        fontSize = 13.sp,
                        fontFamily = ClashDisplayFontFamily
                    )
                },
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = Color.Transparent,
                    unfocusedContainerColor = Color.Transparent,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                    focusedTextColor = InkDark,
                    unfocusedTextColor = InkDark
                ),
                singleLine = true,
                modifier = Modifier.weight(1f)
            )

            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(if (newTaskTitle.isNotBlank()) InkDark else SurfaceSubtle)
                    .clickable(enabled = newTaskTitle.isNotBlank()) {
                        val newTask = TaskItem(
                            title = newTaskTitle.trim(),
                            projectId = selectedProjectId
                        )
                        storage.saveTasks(tasks + newTask)
                        newTaskTitle = ""
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.Add,
                    contentDescription = "Add Task",
                    tint = if (newTaskTitle.isNotBlank()) TextOnDark else MossSecondary,
                    modifier = Modifier.size(16.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        // Project Pills Row
        if (projects.any { !it.isDeleted }) {
            LazyRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                item {
                    CategoryPill(
                        label = "ALL PROJECTS",
                        isSelected = selectedProjectId == null,
                        onClick = { selectedProjectId = null }
                    )
                }
                items(projects.filter { !it.isDeleted }) { proj ->
                    CategoryPill(
                        label = proj.name.uppercase(),
                        isSelected = selectedProjectId == proj.id,
                        dotColor = parseHexColor(proj.color),
                        onClick = { selectedProjectId = proj.id }
                    )
                }
            }
            Spacer(modifier = Modifier.height(12.dp))
        }

        // Tasks List
        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            if (displayedTasks.isEmpty()) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 40.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "NO TASKS FOUND",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 13.sp,
                            color = MossSecondary
                        )
                    }
                }
            }

            items(displayedTasks, key = { it.id }) { task ->
                val isCurrent = activeTask?.id == task.id
                DesktopTaskRow(
                    task = task,
                    isCurrent = isCurrent,
                    onToggleComplete = {
                        val updated = task.copy(
                            completed = !task.completed,
                            updatedAt = System.currentTimeMillis()
                        )
                        storage.saveTasks(tasks.map { if (it.id == task.id) updated else it })
                    },
                    onSelect = {
                        timerEngine.setActiveTask(task)
                        onNavigateToTimer()
                    },
                    onDelete = {
                        val updated = task.copy(
                            isDeleted = true,
                            updatedAt = System.currentTimeMillis()
                        )
                        if (activeTask?.id == task.id) {
                            timerEngine.setActiveTask(null)
                        }
                        storage.saveTasks(tasks.map { if (it.id == task.id) updated else it })
                    }
                )
            }
        }
    }
}

@Composable
private fun DesktopTaskRow(
    task: TaskItem,
    isCurrent: Boolean,
    onToggleComplete: () -> Unit,
    onSelect: () -> Unit,
    onDelete: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(SurfaceWhite)
            .raised(
                shape = RoundedCornerShape(14.dp),
                color = SurfaceWhite,
                elevation = if (isCurrent) 4.dp else 2.dp
            )
            .clickable(onClick = onSelect)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // Circular Checkbox matching Mobile
        Box(
            modifier = Modifier
                .size(22.dp)
                .clip(CircleShape)
                .then(
                    if (task.completed) Modifier.raisedDark(CircleShape, InkDark, elevation = 2.dp)
                    else Modifier.border(1.5.dp, BorderHairline, CircleShape).background(Color.Transparent)
                )
                .clickable(onClick = onToggleComplete),
            contentAlignment = Alignment.Center
        ) {
            if (task.completed) {
                Icon(
                    imageVector = Icons.Default.Check,
                    contentDescription = "Completed",
                    tint = TextOnDark,
                    modifier = Modifier.size(13.dp)
                )
            }
        }

        Spacer(modifier = Modifier.width(12.dp))

        // Title and Pomodoros
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = task.title,
                fontFamily = ClashDisplayFontFamily,
                fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                fontSize = 14.sp,
                textDecoration = if (task.completed) TextDecoration.LineThrough else TextDecoration.None,
                color = if (task.completed) MossSecondary else InkDark
            )
            Spacer(modifier = Modifier.height(2.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "${task.completedPomos}/${task.estimatedPomos} POMOS",
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 10.sp,
                    color = MossSecondary
                )
                if (isCurrent) {
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "• ACTIVE IN TIMER",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 10.sp,
                        color = ActivityGreen
                    )
                }
            }
        }

        // Action Buttons: Play/Select + Delete
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            if (!task.completed) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(if (isCurrent) ActivityGreen else SurfaceSubtle)
                        .clickable(onClick = onSelect),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Default.PlayArrow,
                        contentDescription = "Start Focus",
                        tint = if (isCurrent) Color.White else InkDark,
                        modifier = Modifier.size(16.dp)
                    )
                }
            }

            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(CircleShape)
                    .clickable(onClick = onDelete),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Outlined.DeleteOutline,
                    contentDescription = "Delete",
                    tint = MossSecondary,
                    modifier = Modifier.size(16.dp)
                )
            }
        }
    }
}

@Composable
private fun CategoryPill(
    label: String,
    isSelected: Boolean,
    dotColor: Color? = null,
    onClick: () -> Unit
) {
    val bg = if (isSelected) InkDark else SurfaceSubtle
    val fg = if (isSelected) TextOnDark else MossSecondary

    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(dotColor)
            )
            Spacer(modifier = Modifier.width(6.dp))
        }
        Text(
            text = label,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 10.sp,
            color = fg
        )
    }
}

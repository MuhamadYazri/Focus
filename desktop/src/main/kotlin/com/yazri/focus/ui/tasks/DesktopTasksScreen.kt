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

@Composable
fun DesktopTasksScreen(
    storage: DesktopStorage,
    timerEngine: DesktopTimerEngine,
    onNavigateToTimer: () -> Unit,
    modifier: Modifier = Modifier
) {
    val tasks by storage.tasksFlow.collectAsState()
    val projects by storage.projectsFlow.collectAsState()
    val activeTask by timerEngine.activeTask.collectAsState()

    var selectedProjectId by remember { mutableStateOf<String?>(null) }
    var newTaskTitle by remember { mutableStateOf("") }

    val activeTasks = tasks.filter { !it.completed && !it.isDeleted && (selectedProjectId == null || it.projectId == selectedProjectId) }
    val completedTasks = tasks.filter { it.completed && !it.isDeleted && (selectedProjectId == null || it.projectId == selectedProjectId) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp)
    ) {
        Spacer(modifier = Modifier.height(16.dp))

        // Oversized TASKS Header
        Text(
            text = "TASKS",
            fontFamily = StyroFontFamily,
            fontWeight = FontWeight.Black,
            fontSize = 32.sp,
            color = InkDark,
            letterSpacing = (-1).sp
        )

        Spacer(modifier = Modifier.height(16.dp))

        // Category Filter Pills
        LazyRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            item {
                CategoryPill(
                    label = "ALL",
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

        Spacer(modifier = Modifier.height(16.dp))

        // Quick Entry Input Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(SurfaceWhite)
                .padding(horizontal = 16.dp, vertical = 6.dp),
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
                    .size(36.dp)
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
                    modifier = Modifier.size(18.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        // Tasks List
        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            if (activeTasks.isEmpty() && completedTasks.isEmpty()) {
                item {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 40.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "NO TASKS YET",
                            fontFamily = ClashDisplayFontFamily,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
                            color = MossSecondary
                        )
                    }
                }
            }

            items(activeTasks, key = { it.id }) { task ->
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

            if (completedTasks.isNotEmpty()) {
                item {
                    Spacer(modifier = Modifier.height(16.dp))
                    Text(
                        text = "COMPLETED (${completedTasks.size})",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 11.sp,
                        color = MossSecondary
                    )
                }

                items(completedTasks, key = { it.id }) { task ->
                    DesktopTaskRow(
                        task = task,
                        isCurrent = false,
                        onToggleComplete = {
                            val updated = task.copy(
                                completed = false,
                                updatedAt = System.currentTimeMillis()
                            )
                            storage.saveTasks(tasks.map { if (it.id == task.id) updated else it })
                        },
                        onSelect = {},
                        onDelete = {
                            val updated = task.copy(
                                isDeleted = true,
                                updatedAt = System.currentTimeMillis()
                            )
                            storage.saveTasks(tasks.map { if (it.id == task.id) updated else it })
                        }
                    )
                }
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
    val borderColor = if (isCurrent) InkDark else BorderHairline

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(SurfaceWhite)
            .raised(
                shape = RoundedCornerShape(12.dp),
                color = SurfaceWhite,
                elevation = if (isCurrent) 4.dp else 1.dp
            )
            .clickable(onClick = onSelect)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // Custom Square Checkbox
        Box(
            modifier = Modifier
                .size(20.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(if (task.completed) InkDark else SurfaceSubtle)
                .clickable(onClick = onToggleComplete),
            contentAlignment = Alignment.Center
        ) {
            if (task.completed) {
                Icon(
                    imageVector = Icons.Default.Check,
                    contentDescription = "Completed",
                    tint = TextOnDark,
                    modifier = Modifier.size(14.dp)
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
                        color = AccentAmber
                    )
                }
            }
        }

        // Delete button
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

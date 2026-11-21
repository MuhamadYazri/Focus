package com.yazri.focus.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.yazri.focus.data.sync.PendingSyncReview
import com.yazri.focus.data.sync.SyncChoice
import com.yazri.focus.data.sync.SyncDiffItem
import com.yazri.focus.data.sync.SyncReviewStateHelper
import com.yazri.focus.data.sync.SyncSideSummary
import com.yazri.focus.ui.theme.*

@Composable
fun SyncReviewDialog(
    review: PendingSyncReview,
    isSubmitting: Boolean = false,
    onApply: (Map<String, SyncChoice>) -> Unit,
    onDismiss: () -> Unit
) {
    var choices by remember(review.reviewId) { mutableStateOf<Map<String, SyncChoice>>(emptyMap()) }
    val grouped = remember(review.diffs) { SyncReviewStateHelper.groupedDiffs(review.diffs) }
    val allPhone = SyncReviewStateHelper.allSelected(review.diffs, choices, SyncChoice.ANDROID)
    val allDesktop = SyncReviewStateHelper.allSelected(review.diffs, choices, SyncChoice.DESKTOP)
    val resolvedCount = review.diffs.count { choices.containsKey(it.key) }
    val canApply = SyncReviewStateHelper.isComplete(review.diffs, choices) && !isSubmitting

    Dialog(
        onDismissRequest = { if (!isSubmitting) onDismiss() },
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.94f)
                .fillMaxHeight(0.84f),
            shape = RoundedCornerShape(18.dp),
            color = SurfaceWhite,
            border = BorderStroke(1.dp, BorderHairline),
            shadowElevation = 10.dp
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                // Header
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 16.dp)
                ) {
                    Text(
                        text = "REVIEW SYNC",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 15.sp,
                        letterSpacing = 1.sp,
                        color = InkDark
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    val subtitle = if (review.autoAddCount > 0) {
                        "${review.diffs.size} difference(s) · ${review.autoAddCount} clean item(s) sync automatically"
                    } else {
                        "Choose whether to keep This Phone or ${review.desktopName} for each item"
                    }
                    Text(
                        text = subtitle,
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.Normal,
                        fontSize = 12.sp,
                        color = MossSecondary
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    // Sticky 2-Column Headers with Select All Checkboxes
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        SyncColumnHeader(
                            modifier = Modifier.weight(1f),
                            title = "THIS PHONE",
                            allSelected = allPhone,
                            onToggleAll = {
                                choices = SyncReviewStateHelper.toggleAllForSide(
                                    review.diffs,
                                    choices,
                                    SyncChoice.ANDROID
                                )
                            }
                        )
                        SyncColumnHeader(
                            modifier = Modifier.weight(1f),
                            title = review.desktopName.uppercase(),
                            allSelected = allDesktop,
                            onToggleAll = {
                                choices = SyncReviewStateHelper.toggleAllForSide(
                                    review.diffs,
                                    choices,
                                    SyncChoice.DESKTOP
                                )
                            }
                        )
                    }
                }

                HorizontalDivider(color = BorderHairline, thickness = 1.dp)

                // Grouped 2-Column Diff List
                LazyColumn(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .background(CanvasBg)
                        .padding(horizontal = 14.dp),
                    contentPadding = PaddingValues(vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    for ((section, items) in grouped) {
                        item(key = "sec_${section.wireValue}") {
                            Text(
                                text = section.headerTitle,
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 10.sp,
                                letterSpacing = 1.2.sp,
                                color = MossSecondary,
                                modifier = Modifier.padding(top = 4.dp, bottom = 2.dp)
                            )
                        }
                        items(items, key = { it.key }) { item ->
                            SyncDiffRow(
                                item = item,
                                selectedChoice = choices[item.key],
                                onSelect = { side ->
                                    choices = SyncReviewStateHelper.selectItemSide(choices, item.key, side)
                                }
                            )
                        }
                    }
                }

                HorizontalDivider(color = BorderHairline, thickness = 1.dp)

                // Footer Bar
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "$resolvedCount/${review.diffs.size} chosen",
                        fontFamily = ClashDisplayFontFamily,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 12.sp,
                        color = if (canApply) ActivityGreen else MossSecondary
                    )

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(SurfaceSubtle)
                                .clickable(enabled = !isSubmitting) { onDismiss() }
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = "CANCEL",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 11.sp,
                                color = InkDark
                            )
                        }

                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (canApply) OlivePrimary else SurfaceSubtle)
                                .clickable(enabled = canApply) { onApply(choices) }
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = if (isSubmitting) "APPLYING..." else "APPLY SYNC",
                                fontFamily = ClashDisplayFontFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 11.sp,
                                color = if (canApply) TextOnDark else MossSecondary
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SyncColumnHeader(
    modifier: Modifier,
    title: String,
    allSelected: Boolean,
    onToggleAll: () -> Unit
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .background(if (allSelected) CeladonFill else SurfaceSubtle)
            .border(
                width = 1.dp,
                color = if (allSelected) OlivePrimary else BorderHairline,
                shape = RoundedCornerShape(8.dp)
            )
            .clickable(onClick = onToggleAll)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(
            text = title,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 11.sp,
            color = InkDark,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        Spacer(modifier = Modifier.width(6.dp))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Text(
                text = "All",
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 10.sp,
                color = MossSecondary
            )
            SyncCheckBoxIndicator(checked = allSelected)
        }
    }
}

@Composable
private fun SyncDiffRow(
    item: SyncDiffItem,
    selectedChoice: SyncChoice?,
    onSelect: (SyncChoice) -> Unit
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = item.title,
            fontFamily = ClashDisplayFontFamily,
            fontWeight = FontWeight.SemiBold,
            fontSize = 13.sp,
            color = InkDark,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(bottom = 5.dp)
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            SyncSideChoiceCard(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
                summary = item.android,
                selected = selectedChoice == SyncChoice.ANDROID,
                onClick = { onSelect(SyncChoice.ANDROID) }
            )
            SyncSideChoiceCard(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
                summary = item.desktop,
                selected = selectedChoice == SyncChoice.DESKTOP,
                onClick = { onSelect(SyncChoice.DESKTOP) }
            )
        }
    }
}

@Composable
private fun SyncSideChoiceCard(
    modifier: Modifier,
    summary: SyncSideSummary,
    selected: Boolean,
    onClick: () -> Unit
) {
    val labelColor = if (!summary.exists || summary.isDeleted) ErrorRed else InkDark
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(if (selected) CeladonFill else SurfaceWhite)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) OlivePrimary else BorderHairline,
                shape = RoundedCornerShape(10.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Box(modifier = Modifier.padding(top = 1.dp)) {
            SyncCheckBoxIndicator(checked = selected)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = summary.label,
                fontFamily = ClashDisplayFontFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 12.sp,
                color = labelColor
            )
            if (summary.detail.isNotBlank()) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = summary.detail,
                    fontFamily = ClashDisplayFontFamily,
                    fontWeight = FontWeight.Normal,
                    fontSize = 10.sp,
                    color = MossSecondary
                )
            }
        }
    }
}

@Composable
private fun SyncCheckBoxIndicator(checked: Boolean) {
    Box(
        modifier = Modifier
            .size(18.dp)
            .clip(RoundedCornerShape(5.dp))
            .background(if (checked) OlivePrimary else SurfaceWhite)
            .border(
                width = 1.2.dp,
                color = if (checked) OlivePrimary else BorderHairline,
                shape = RoundedCornerShape(5.dp)
            ),
        contentAlignment = Alignment.Center
    ) {
        if (checked) {
            Icon(
                imageVector = Icons.Default.Check,
                contentDescription = null,
                tint = TextOnDark,
                modifier = Modifier.size(12.dp)
            )
        }
    }
}

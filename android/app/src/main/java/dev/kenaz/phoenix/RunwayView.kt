package dev.kenaz.phoenix

import android.app.DatePickerDialog
import androidx.compose.animation.*
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

@Composable
internal fun RunwayView(
    data: Study,
    now: LocalDateTime,
    selectedDayEpoch: Long,
    busy: Boolean,
    onSelectDay: (Long) -> Unit,
    onLockIn: (Entry) -> Unit,
    onEdit: (Entry) -> Unit,
    onCapture: () -> Unit,
    onToggle: (Entry) -> Unit
) {
    val context = LocalContext.current
    val today = now.toLocalDate()
    val date = LocalDate.ofEpochDay(selectedDayEpoch)
    val rows = remember(data.agenda) { data.agenda.visible() }
    var filterDue by rememberSaveable { mutableStateOf(false) }

    val dayRows = remember(rows, date) { rows.filter { it.date == date.toString() } }
    val pendingDue = remember(rows) { rows.filter { !it.done && it.due } }
    val displayList = if (filterDue) pendingDue else dayRows
    val marker = if (!filterDue && date == today) {
        displayList.indexOfFirst { it.time >= now.format(hm) }.let { if (it < 0) displayList.size else it }
    } else -1

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                if (filterDue) "Upcoming due" else date.format(DateTimeFormatter.ofPattern("MMMM d", Locale.ENGLISH)),
                Modifier
                    .weight(1f)
                    .clickable(enabled = !filterDue) {
                        DatePickerDialog(
                            context,
                            { _, y, m, d -> onSelectDay(LocalDate.of(y, m + 1, d).toEpochDay()) },
                            date.year,
                            date.monthValue - 1,
                            date.dayOfMonth
                        ).show()
                    },
                fontSize = 30.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = (-1).sp,
                color = PhoenixPalette.TextPrimary
            )
            // Compact Day / Due filter toggle
            Row(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(PhoenixPalette.Panel2)
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .padding(3.dp)
            ) {
                listOf(false to "Day", true to "Due").forEach { (isDue, label) ->
                    val on = filterDue == isDue
                    Box(
                        Modifier
                            .clip(PhoenixPalette.PillShape)
                            .background(if (on) PhoenixPalette.Panel3 else Color.Transparent)
                            .then(if (on) Modifier.border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.PillShape) else Modifier)
                            .clickable { filterDue = isDue }
                            .padding(horizontal = 12.dp, vertical = 5.dp)
                    ) {
                        Text(label, fontSize = 11.5.sp, color = if (on) PhoenixPalette.TextPrimary else PhoenixPalette.TextMuted)
                    }
                }
            }
        }

        if (!filterDue) {
            val monday = selectedDayEpoch - date.dayOfWeek.value + 1
            var drag by remember { mutableFloatStateOf(0f) }
            AnimatedContent(
                monday,
                Modifier
                    .fillMaxWidth()
                    .pointerInput(Unit) {
                        detectHorizontalDragGestures(
                            onDragStart = { drag = 0f },
                            onDragEnd = { if (abs(drag) > 44.dp.toPx()) onSelectDay(selectedDayEpoch + if (drag < 0) 7 else -7) }
                        ) { change, dx ->
                            change.consume()
                            drag += dx
                        }
                    },
                transitionSpec = {
                    (slideInHorizontally(tween(220)) { if (targetState > initialState) it else -it } + fadeIn()) togetherWith fadeOut(tween(140))
                },
                label = "RunwayWeek"
            ) { start ->
                Row(Modifier.fillMaxWidth().padding(vertical = 14.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    repeat(7) { i ->
                        val d = LocalDate.ofEpochDay(start + i)
                        val picked = d == date
                        val bg by animateColorAsState(if (picked) PhoenixPalette.SkyDeep else Color.Transparent, label = "DayBg")
                        Column(
                            Modifier
                                .weight(1f)
                                .clip(PhoenixPalette.InnerShape)
                                .background(bg)
                                .then(
                                    if (!picked && d == today) Modifier.border(1.dp, PhoenixPalette.AmberCream.copy(alpha = 0.45f), PhoenixPalette.InnerShape)
                                    else Modifier
                                )
                                .clickable { onSelectDay(d.toEpochDay()) }
                                .padding(vertical = 9.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Text(
                                d.dayOfWeek.name.take(3),
                                fontSize = 9.5.sp,
                                fontFamily = FontFamily.Monospace,
                                color = if (picked) Color.White else PhoenixPalette.TextMuted
                            )
                            Text(
                                d.dayOfMonth.toString(),
                                fontSize = 16.sp,
                                color = when {
                                    picked -> Color.White
                                    d == today -> PhoenixPalette.AmberCream
                                    else -> PhoenixPalette.TextPrimary
                                }
                            )
                        }
                    }
                }
            }
        } else {
            Spacer(Modifier.height(14.dp))
        }

        Row(
            Modifier.fillMaxWidth().padding(bottom = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            val leftCount = displayList.count { !it.done }
            Text(
                if (filterDue) "$leftCount DUE REMAINING" else "${date.dayOfWeek.name} · $leftCount LEFT",
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                letterSpacing = 0.8.sp,
                color = PhoenixPalette.Sky
            )
            if (!filterDue && date != today) {
                Text(
                    "Jump to today",
                    Modifier.clickable { onSelectDay(today.toEpochDay()) }.padding(4.dp),
                    fontSize = 12.sp,
                    color = PhoenixPalette.AmberCream
                )
            } else {
                Text(
                    "+ Capture",
                    Modifier.clickable(onClick = onCapture).padding(4.dp),
                    fontSize = 12.sp,
                    color = PhoenixPalette.Cream
                )
            }
        }

        key(filterDue, date) {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(9.dp),
                contentPadding = PaddingValues(bottom = 116.dp)
            ) {
                itemsIndexed(displayList, key = { _, e -> e.id }) { i, e ->
                    if (i == marker) RunwayNowLine(now)
                    RunwayRow(
                        e = e,
                        showDate = filterDue,
                        today = today,
                        busy = busy,
                        onLockIn = { onLockIn(e) },
                        onEdit = { onEdit(e) },
                        onToggle = { onToggle(e) }
                    )
                }
                if (marker == displayList.size) item { RunwayNowLine(now) }
                if (displayList.isEmpty()) {
                    item {
                        Column(
                            Modifier
                                .fillMaxWidth()
                                .clip(PhoenixPalette.CardShape)
                                .background(Color(0xCC0A0D13))
                                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                                .padding(20.dp)
                        ) {
                            Text(
                                if (filterDue) "No open deadlines." else "Day is open.",
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Light,
                                color = PhoenixPalette.TextPrimary
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                if (filterDue) "All tracked deadlines and exams are complete." else "Tap + Capture to queue a block or class.",
                                fontSize = 13.sp,
                                color = PhoenixPalette.TextSecondary
                            )
                            TextButton(onClick = onCapture) {
                                Text("Add a session →", color = PhoenixPalette.Sky)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RunwayNowLine(now: LocalDateTime) {
    Row(Modifier.padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            "${now.format(hm)} · NOW",
            fontSize = 10.5.sp,
            fontFamily = FontFamily.Monospace,
            color = PhoenixPalette.AmberCream
        )
        HorizontalDivider(Modifier.padding(start = 10.dp), color = PhoenixPalette.Sky.copy(alpha = 0.45f))
    }
}

@Composable
private fun RunwayRow(
    e: Entry,
    showDate: Boolean,
    today: LocalDate,
    busy: Boolean,
    onLockIn: () -> Unit,
    onEdit: () -> Unit,
    onToggle: () -> Unit
) {
    var expanded by remember(e.id) { mutableStateOf(false) }
    val tint = when {
        e.due -> PhoenixPalette.Amber
        e.kind == "class" -> PhoenixPalette.Sky
        e.kind == "holiday" -> PhoenixPalette.AmberCream
        else -> PhoenixPalette.Cream
    }
    val opacity by animateFloatAsState(if (e.done) 0.52f else 1f, label = "DoneAlpha")

    Row(Modifier.fillMaxWidth().alpha(opacity), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.width(52.dp)) {
            if (showDate) {
                val days = LocalDate.parse(e.date).toEpochDay() - today.toEpochDay()
                Text(
                    when {
                        days < 0 -> "${-days}d late"
                        days == 0L -> "Today"
                        days == 1L -> "Tmrw"
                        else -> e.date.takeLast(5)
                    },
                    fontSize = 10.5.sp,
                    fontFamily = FontFamily.Monospace,
                    color = if (days <= 0) PhoenixPalette.Amber else PhoenixPalette.TextMuted
                )
            }
            Text(e.time, fontSize = 12.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
        }

        // Full-border card (no side-bar cliché) with leading status dot
        Row(
            Modifier
                .weight(1f)
                .clip(PhoenixPalette.InnerShape)
                .background(Color(0xE60C1018))
                .border(1.dp, if (expanded) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.InnerShape)
                .clickable { expanded = !expanded }
                .animateContentSize()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Box(Modifier.size(6.dp).background(tint, CircleShape))
                    val courseShort = semester.find { it.code == e.subject }?.name?.substringBefore(':') ?: e.subject
                    Text(
                        listOf(e.kind.ifBlank { "Task" }, courseShort).filter { it.isNotBlank() }
                            .joinToString(" · ").uppercase(Locale.ENGLISH),
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        color = tint
                    )
                }
                Text(
                    e.title,
                    fontSize = 15.sp,
                    color = PhoenixPalette.TextPrimary,
                    modifier = Modifier.padding(top = 4.dp),
                    textDecoration = if (e.done) TextDecoration.LineThrough else null
                )
                if (expanded) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "${e.date} · ${e.time} · ${e.minutes} min",
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                        color = PhoenixPalette.TextMuted
                    )
                    Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (!e.done && e.kind != "class" && e.kind != "holiday") {
                            Text(
                                "Lock in →",
                                Modifier.clickable(onClick = onLockIn).padding(vertical = 4.dp),
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = PhoenixPalette.Sky
                            )
                        }
                        Text(
                            "Edit session",
                            Modifier.clickable(onClick = onEdit).padding(vertical = 4.dp),
                            fontSize = 12.5.sp,
                            color = PhoenixPalette.Cream
                        )
                    }
                }
            }

            val check by animateColorAsState(if (e.done) PhoenixPalette.SkyDeep else Color.Transparent, label = "CheckBg")
            Box(
                Modifier
                    .size(42.dp)
                    .toggleable(e.done, enabled = !busy, role = Role.Checkbox) { onToggle() },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    Modifier
                        .size(24.dp)
                        .background(check, CircleShape)
                        .border(1.dp, if (e.done) PhoenixPalette.Sky else Color(0x4DEBF0F8), CircleShape),
                    contentAlignment = Alignment.Center
                ) {
                    androidx.compose.animation.AnimatedVisibility(visible = e.done, enter = scaleIn() + fadeIn(), exit = scaleOut() + fadeOut()) {
                        Text("✓", fontSize = 13.sp, color = Color.White)
                    }
                }
            }
        }
    }
}

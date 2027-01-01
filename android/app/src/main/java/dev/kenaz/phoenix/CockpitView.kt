package dev.kenaz.phoenix

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

@Composable
internal fun CockpitView(
    busy: Boolean,
    commit: Commit,
    data: Study,
    now: LocalDateTime,
    budget: Int,
    onBudgetChange: (Int) -> Unit,
    onStartLockIn: (Entry?, Int) -> Unit,
    onOpenCapture: (Suggestion?) -> Unit,
    onOpenBriefing: () -> Unit,
    onOpenS2: () -> Unit,
    onDismissSuggestion: (String) -> Unit
) {
    val context = LocalContext.current
    val rows = remember(data.agenda) { data.agenda.visible() }
    val today = now.toLocalDate()
    val pending = remember(rows) { rows.filterNot { it.done || it.kind in listOf("confirmed", "holiday") } }
    val (gap, choices) = remember(rows, now.withSecond(0).withNano(0), budget) { pickNow(rows, now, budget) }
    val hero = choices.firstOrNull()
    val (focusDays, focusMinutes) = remember(data.focusDays, data.focusMinutes, data.agenda.focusSessions) {
        data.focusStats()
    }
    val grid = remember(data.agenda, focusDays, focusMinutes, today) {
        consistencyGrid(data.agenda, focusDays, focusMinutes, today)
    }
    val streak = remember(data.agenda, focusDays, today) {
        executionStreak(data.agenda, focusDays, today)
    }
    val curve = remember(data.agenda, focusDays, focusMinutes, today) {
        momentumCurve(data.agenda, focusDays, focusMinutes, today)
    }
    val insight = remember(data.agenda, focusDays, now, budget) {
        cockpitInsight(data.agenda, focusDays, now, budget)
    }
    var selectedIdx by remember(today) { mutableIntStateOf(grid.indexOfFirst { it.isToday }.coerceAtLeast(0)) }

    // Live WhatsApp triage banner (zero message body persisted)
    val alerts = rememberPendingAlerts()

    val scroll = rememberScrollState()
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(scroll)
            .padding(bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        UpdatePanel(manual = false)

        // Inline WhatsApp deadline triage
        alerts.firstOrNull()?.let { alert ->
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(PhoenixPalette.CardShape)
                    .background(
                        Brush.linearGradient(listOf(Color(0x26F2AA52), Color(0xEC0A0D13)))
                    )
                    .border(1.dp, PhoenixPalette.Amber.copy(alpha = 0.4f), PhoenixPalette.CardShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        "WHATSAPP · ${alert.group.uppercase(Locale.ENGLISH)}",
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 0.8.sp,
                        color = PhoenixPalette.AmberCream
                    )
                    if (alerts.size > 1) {
                        Text(
                            "+${alerts.size - 1} MORE",
                            fontSize = 10.sp,
                            fontFamily = FontFamily.Monospace,
                            color = PhoenixPalette.Amber
                        )
                    }
                }
                val courseName = semester.find { it.code == alert.code }?.name ?: alert.code.ifBlank { "Study item" }
                Text(
                    "${alert.kind.replaceFirstChar { it.uppercase() }} · $courseName",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Medium,
                    color = PhoenixPalette.TextPrimary
                )
                Text(
                    "Detected for ${alert.date}. Queue it or drop it.",
                    fontSize = 12.sp,
                    color = PhoenixPalette.TextSecondary
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 4.dp)) {
                    Box(
                        Modifier
                            .clip(PhoenixPalette.PillShape)
                            .background(PhoenixPalette.AmberCream)
                            .clickable { onOpenCapture(alert) }
                            .padding(horizontal = 14.dp, vertical = 8.dp)
                    ) {
                        Text("Schedule & queue", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = Color(0xFF171007))
                    }
                    Box(
                        Modifier
                            .clip(PhoenixPalette.PillShape)
                            .background(Color(0x14FFFFFF))
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                            .clickable { onDismissSuggestion(alert.id) }
                            .padding(horizontal = 14.dp, vertical = 8.dp)
                    ) {
                        Text("Dismiss", fontSize = 12.sp, color = PhoenixPalette.TextSecondary)
                    }
                }
            }
        }

        // Let real deadlines lead. With no work scheduled, start directly
        // with a short warm-up instead of asking for a timetable.
        if (gap >= 5 && hero == null) DailyReview(data.agenda, today, busy, commit)
        Column(Modifier.fillMaxWidth().padding(horizontal = 2.dp, vertical = 2.dp)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                val windowText = when {
                    gap < 5 -> "IN CLASS OR EXAM WINDOW"
                    hero != null -> "${minOf(gap, hero.minutes)}M WINDOW · READY"
                    else -> "TODAY · ${rows.count { it.date == today.toString() && it.kind == "class" }} CLASSES"
                }
                Text(
                    windowText,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    letterSpacing = 0.8.sp,
                    color = PhoenixPalette.Sky
                )
                Text(
                    "${pending.size} LEFT",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = PhoenixPalette.Sky
                )
            }
            Spacer(Modifier.height(6.dp))
            val headline = when {
                gap < 5 -> "Focus on the room you’re in."
                hero != null -> hero.title
                rows.isEmpty() -> "No deadlines on file."
                else -> "Today’s priority queue is clear."
            }
            val subline = when {
                gap < 5 -> "Next study block unlocks as soon as this scheduled interval ends."
                hero != null -> listOfNotNull(
                    hero.subject.takeIf { it.isNotBlank() },
                    if (hero.due) "Due ${hero.date} · ${hero.time}" else hero.time,
                    "${minOf(gap, hero.minutes)} min fit"
                ).joinToString(" · ")
                rows.isEmpty() -> "Use Quick to save a real task whenever it comes up."
                else -> "Listen to your briefing or start an open Lock-In block."
            }
            Text(
                headline,
                fontSize = 26.sp,
                lineHeight = 31.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = (-0.8).sp,
                color = PhoenixPalette.TextPrimary
            )
            Spacer(Modifier.height(6.dp))
            Text(subline, fontSize = 13.sp, lineHeight = 18.sp, color = PhoenixPalette.TextSecondary)

            // Compact window selector pills
            if (gap >= 5 && hero != null) {
                Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (m in listOf(15, 25, 45, 60)) {
                        val active = budget == m
                        Box(
                            Modifier
                                .clip(PhoenixPalette.PillShape)
                                .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                .border(
                                    1.dp,
                                    if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line,
                                    PhoenixPalette.PillShape
                                )
                                .clickable { onBudgetChange(m) }
                                .padding(horizontal = 10.dp, vertical = 5.dp)
                        ) {
                            Text(
                                "${m}m",
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                                color = if (active) PhoenixPalette.SkyIce else PhoenixPalette.TextMuted
                            )
                        }
                    }
                }
            }

            Row(Modifier.fillMaxWidth().padding(top = 13.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val primaryLabel = when {
                    gap < 5 -> "Open S2 Pulse"
                    hero != null -> "Lock in · ${minOf(gap, hero.minutes)}m"
                    now.hour < 11 -> "Play Briefing"
                    else -> "Lock in · ${budget}m"
                }
                Box(
                    Modifier
                        .weight(1f)
                        .height(44.dp)
                        .clip(PhoenixPalette.PillShape)
                        .background(PhoenixPalette.ActionGradient)
                        .border(1.dp, Color(0x40FFF3DC), PhoenixPalette.PillShape)
                        .clickable {
                            when {
                                gap < 5 -> onOpenS2()
                                hero != null -> onStartLockIn(hero, minOf(gap, hero.minutes))
                                now.hour < 11 -> onOpenBriefing()
                                else -> onStartLockIn(null, budget)
                            }
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Text(primaryLabel, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = Color.White)
                }

                Box(
                    Modifier
                        .height(44.dp)
                        .clip(PhoenixPalette.PillShape)
                        .background(Color(0x0DFFFFFF))
                        .border(1.dp, PhoenixPalette.Cream.copy(alpha = 0.22f), PhoenixPalette.PillShape)
                        .clickable {
                            if (now.hour < 11 && hero != null) onOpenBriefing() else onOpenCapture(null)
                        }
                        .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        if (now.hour < 11 && hero != null) "Briefing" else "+ Quick",
                        fontSize = 13.sp,
                        color = PhoenixPalette.Cream
                    )
                }
            }
        }

        if (gap >= 5 && hero != null) DailyReview(data.agenda, today, busy, commit)

        // 28-Day Consistency Card
        val litCount = grid.count { it.level > 0 }
        val activeCell = grid.getOrElse(selectedIdx) { grid.last() }
        Column(
            Modifier
                .fillMaxWidth()
                .clip(PhoenixPalette.CardShape)
                .background(Color(0xDC0A0D13))
                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                .padding(14.dp)
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("CONSISTENCY", fontSize = 10.sp, fontFamily = FontFamily.Monospace, letterSpacing = 1.sp, color = PhoenixPalette.TextSecondary)
                Text("28 DAYS · $litCount/28 LIT", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
            }
            Spacer(Modifier.height(10.dp))
            Row(
                Modifier.widthIn(max = 248.dp).align(Alignment.CenterHorizontally).fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                listOf("M", "T", "W", "T", "F", "S", "S").forEach { d ->
                    Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                        Text(d, fontSize = 9.5.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                    }
                }
            }
            Spacer(Modifier.height(5.dp))
            Column(
                Modifier.widthIn(max = 248.dp).align(Alignment.CenterHorizontally),
                verticalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                for (week in 0 until 4) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        for (dow in 0 until 7) {
                            val idx = week * 7 + dow
                            val cell = grid[idx]
                            val selected = idx == selectedIdx
                            val shape = RoundedCornerShape(7.dp)
                            val fillBrush = when (cell.level) {
                                1 -> Brush.radialGradient(listOf(Color(0x5268BAFF), Color(0x241B72E8)))
                                2 -> Brush.radialGradient(listOf(Color(0x88B0E2FF), Color(0x38389EF8)))
                                3 -> Brush.radialGradient(listOf(Color(0xB8FFE8C4), Color(0x4AF2AA52)))
                                else -> Brush.radialGradient(listOf(Color(0x0AFFFFFF), Color(0x06FFFFFF)))
                            }
                            val borderColor = when {
                                selected || cell.isToday -> Color(0xFFFFF4E0)
                                cell.level == 1 -> Color(0x4D7CC6FF)
                                cell.level == 2 -> Color(0x75B0E2FF)
                                cell.level == 3 -> Color(0x8FFFDFB4)
                                else -> Color(0x12EBF0F8)
                            }
                            Box(
                                Modifier
                                    .weight(1f)
                                    .aspectRatio(1f)
                                    .clip(shape)
                                    .background(fillBrush)
                                    .border(if (cell.isToday || selected) 1.5.dp else 1.dp, borderColor, shape)
                                    .clickable { selectedIdx = idx }
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                val cellDesc = if (activeCell.isToday) {
                    "TODAY · ${activeCell.blocks} LOCKED · ${activeCell.completedTasks} DONE"
                } else {
                    val dateStr = activeCell.date.format(DateTimeFormatter.ofPattern("MMM d", Locale.ENGLISH)).uppercase(Locale.ENGLISH)
                    "$dateStr · ${activeCell.blocks + activeCell.completedTasks} COMPLETED"
                }
                Text(cellDesc, fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                Text("STREAK ${streak}D", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.AmberCream)
            }
        }

        // 7-Day Momentum Trajectory Card
        Column(
            Modifier
                .fillMaxWidth()
                .clip(PhoenixPalette.CardShape)
                .background(Color(0xDC0A0D13))
                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                .padding(14.dp)
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("MOMENTUM", fontSize = 10.sp, fontFamily = FontFamily.Monospace, letterSpacing = 1.sp, color = PhoenixPalette.TextSecondary)
                val todayBlocks = focusDays[today.toString()] ?: 0
                Text("$todayBlocks BLOCKS TODAY", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.Sky)
            }
            Spacer(Modifier.height(10.dp))
            Canvas(Modifier.fillMaxWidth().height(68.dp)) {
                val pad = 8.dp.toPx()
                val usableW = (size.width - pad * 2).coerceAtLeast(1f)
                val usableH = (size.height - pad * 2).coerceAtLeast(1f)
                val pts = curve.mapIndexed { idx, v ->
                    val x = pad + usableW * (idx / 6f)
                    val y = pad + usableH * (1f - v)
                    Offset(x, y)
                }
                val linePath = Path().apply {
                    moveTo(pts.first().x, pts.first().y)
                    for (i in 1 until pts.size) {
                        val prev = pts[i - 1]
                        val curr = pts[i]
                        val midX = (prev.x + curr.x) / 2f
                        cubicTo(midX, prev.y, midX, curr.y, curr.x, curr.y)
                    }
                }
                val areaPath = Path().apply {
                    addPath(linePath)
                    lineTo(pts.last().x, size.height)
                    lineTo(pts.first().x, size.height)
                    close()
                }
                drawPath(
                    areaPath,
                    Brush.verticalGradient(
                        listOf(Color(0x527CC6FF), Color(0x1CF2AA52), Color.Transparent)
                    )
                )
                drawPath(
                    linePath,
                    color = Color(0x45FFDFB4),
                    style = Stroke(width = 6.dp.toPx(), cap = StrokeCap.Round)
                )
                drawPath(
                    linePath,
                    color = Color(0xFFFFF2DC),
                    style = Stroke(width = 2.2.dp.toPx(), cap = StrokeCap.Round)
                )
                drawCircle(PhoenixPalette.Sky, radius = 4.dp.toPx(), center = pts.first())
                drawCircle(Color(0x48FFDFB4), radius = 10.dp.toPx(), center = pts.last())
                drawCircle(PhoenixPalette.AmberCream, radius = 5.dp.toPx(), center = pts.last())
            }
            Spacer(Modifier.height(8.dp))
            Text(insight, fontSize = 12.5.sp, lineHeight = 18.sp, color = PhoenixPalette.TextSecondary)
        }
    }
}

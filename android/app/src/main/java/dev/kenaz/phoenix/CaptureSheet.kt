package dev.kenaz.phoenix

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private val captureKinds = listOf(
    "" to "Task",
    "deadline" to "Deadline",
    "assignment" to "Assignment",
    "lab" to "Lab",
    "submission" to "Submission",
    "exam" to "Exam",
    "holiday" to "Holiday"
)

@Composable
internal fun CaptureView(
    data: Study,
    now: LocalDateTime,
    initialDate: LocalDate,
    edit: Entry?,
    prefillSuggestion: Suggestion?,
    onClose: () -> Unit,
    onSave: (String?, (Study) -> Study) -> Unit
) {
    val context = LocalContext.current
    var rawLine by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(
            when {
                edit != null -> edit.title
                prefillSuggestion != null -> "${prefillSuggestion.kind.replaceFirstChar { it.uppercase() }} · ${semester.find { it.code == prefillSuggestion.code }?.name?.substringBefore(':') ?: prefillSuggestion.code}".trim(' ', '·')
                else -> ""
            }
        )
    }
    var overrideKind by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(edit?.kind ?: prefillSuggestion?.kind)
    }
    var overrideSubject by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(edit?.subject ?: prefillSuggestion?.code)
    }
    var overrideDate by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(
            edit?.let { LocalDate.parse(it.date) } ?: prefillSuggestion?.date
        )
    }
    var overrideTime by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(edit?.time)
    }
    var showAdjust by remember { mutableStateOf(edit != null || prefillSuggestion != null) }
    var feedback by remember { mutableStateOf("") }

    val parsed = remember(rawLine, now) { parseQuickCapture(rawLine, now.withSecond(0).withNano(0)) }
    val resolvedKind = overrideKind ?: parsed?.kind ?: ""
    val resolvedSubject = when {
        resolvedKind == "holiday" -> "Campus"
        resolvedKind.isEmpty() -> ""
        else -> (overrideSubject ?: parsed?.subject.orEmpty()).ifBlank { "Personal" }
    }
    val resolvedDate = overrideDate ?: parsed?.date ?: initialDate
    val resolvedTime = overrideTime ?: parsed?.time ?: now.plusHours(1).withMinute(0).format(hm)
    val resolvedMinutes = edit?.minutes ?: parsed?.minutes ?: 30
    val resolvedTitle = rawLine.filterNot { it.isISOControl() }.trim().take(80)
        .ifBlank { if (resolvedKind == "class") "Lecture" else "" }

    val subjects = remember(data.agenda) {
        (semester.map { it.code } + data.agenda.entries.map { it.subject }.filter { it.isNotBlank() }).distinct()
    }

    Column(
        Modifier
            .fillMaxSize()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Text(
                if (edit != null) "Edit session" else "Quick capture",
                fontSize = 27.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = (-0.8).sp,
                color = PhoenixPalette.TextPrimary
            )
            Box(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x0DFFFFFF))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .clickable(onClick = onClose)
                    .padding(horizontal = 12.dp, vertical = 6.dp)
            ) {
                Text("Cancel", fontSize = 12.sp, color = PhoenixPalette.TextSecondary)
            }
        }

        Text(
            if (edit != null) "Update this item in place. Weekly S2 classes live under S2."
            else "Type one line—Phoenix detects course, kind, date, and time automatically.",
            fontSize = 13.sp,
            color = PhoenixPalette.TextSecondary
        )

        // Custom 1-line dark input
        Box(
            Modifier
                .fillMaxWidth()
                .clip(PhoenixPalette.InnerShape)
                .background(PhoenixPalette.Panel2)
                .border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.InnerShape)
                .padding(horizontal = 16.dp, vertical = 15.dp)
        ) {
            if (rawLine.isEmpty()) {
                Text(
                    "e.g. Submit C record tomorrow 5pm",
                    fontSize = 15.sp,
                    color = PhoenixPalette.TextMuted
                )
            }
            BasicTextField(
                value = rawLine,
                onValueChange = { rawLine = it.take(120); feedback = "" },
                singleLine = true,
                textStyle = TextStyle(color = PhoenixPalette.TextPrimary, fontSize = 15.sp),
                cursorBrush = SolidColor(PhoenixPalette.Sky),
                modifier = Modifier.fillMaxWidth()
            )
        }

        // Live smart parse strip
        val kindTag = resolvedKind.ifEmpty { "task" }.uppercase(Locale.ENGLISH)
        val dateTag = resolvedDate.format(DateTimeFormatter.ofPattern("EEE d MMM", Locale.ENGLISH)).uppercase(Locale.ENGLISH)
        val detectedLine = listOfNotNull(
            kindTag,
            resolvedSubject.takeIf { it.isNotBlank() },
            dateTag,
            resolvedTime
        ).joinToString(" · ")
        Box(
            Modifier
                .fillMaxWidth()
                .clip(PhoenixPalette.InnerShape)
                .background(Color(0x1C389EF8))
                .border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.InnerShape)
                .clickable { showAdjust = !showAdjust }
                .padding(horizontal = 14.dp, vertical = 11.dp)
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "DETECTED → $detectedLine",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = PhoenixPalette.SkyIce,
                    modifier = Modifier.weight(1f)
                )
                Text(
                    if (showAdjust) "Hide" else "Adjust",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = PhoenixPalette.AmberCream
                )
            }
        }

        if (showAdjust) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(PhoenixPalette.CardShape)
                    .background(Color(0xDC0A0D13))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("TYPE", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    captureKinds.forEach { (id, label) ->
                        val active = resolvedKind == id
                        Box(
                            Modifier
                                .clip(PhoenixPalette.PillShape)
                                .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                .clickable { overrideKind = id }
                                .padding(horizontal = 11.dp, vertical = 6.dp)
                        ) {
                            Text(label, fontSize = 12.sp, color = if (active) PhoenixPalette.SkyIce else PhoenixPalette.TextSecondary)
                        }
                    }
                }
                if (resolvedKind == "holiday") {
                    Text(
                        "Holidays hide scheduled classes on that day until marked done.",
                        fontSize = 12.sp,
                        color = PhoenixPalette.AmberCream
                    )
                }
                if (resolvedKind.isNotEmpty() && resolvedKind != "holiday") {
                    Text("SUBJECT", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        (listOf("Personal") + subjects).distinct().forEach { s ->
                            val active = resolvedSubject == s
                            Box(
                                Modifier
                                    .clip(PhoenixPalette.PillShape)
                                    .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                    .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                    .clickable { overrideSubject = s }
                                    .padding(horizontal = 10.dp, vertical = 5.dp)
                            ) {
                                Text(s, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = if (active) PhoenixPalette.AmberCream else PhoenixPalette.TextSecondary)
                            }
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(
                        Modifier
                            .weight(1f)
                            .clip(PhoenixPalette.PillShape)
                            .background(PhoenixPalette.Panel2)
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                            .clickable {
                                DatePickerDialog(
                                    context,
                                    { _, y, m, d -> overrideDate = LocalDate.of(y, m + 1, d) },
                                    resolvedDate.year,
                                    resolvedDate.monthValue - 1,
                                    resolvedDate.dayOfMonth
                                ).show()
                            }
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            resolvedDate.format(DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH)),
                            fontSize = 12.5.sp,
                            color = PhoenixPalette.TextPrimary
                        )
                    }
                    Box(
                        Modifier
                            .clip(PhoenixPalette.PillShape)
                            .background(PhoenixPalette.Panel2)
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                            .clickable {
                                val t = LocalTime.parse(resolvedTime)
                                TimePickerDialog(
                                    context,
                                    { _, h, min -> overrideTime = LocalTime.of(h, min).format(hm) },
                                    t.hour,
                                    t.minute,
                                    true
                                ).show()
                            }
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(resolvedTime, fontSize = 12.5.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.SkyIce)
                    }
                }
            }
        }

        if (feedback.isNotEmpty()) {
            Text(feedback, fontSize = 12.5.sp, color = PhoenixPalette.Amber)
        }

        Box(
            Modifier
                .fillMaxWidth()
                .height(48.dp)
                .clip(PhoenixPalette.PillShape)
                .background(PhoenixPalette.ActionGradient)
                .border(1.dp, Color(0x45FFF3DC), PhoenixPalette.PillShape)
                .clickable {
                    if (resolvedTitle.isBlank()) {
                        feedback = "Type what needs to get done first."
                        return@clickable
                    }
                    if (resolvedDate.year !in 2000..2099) {
                        feedback = "Choose a date between 2000 and 2099."
                        return@clickable
                    }
                    val row = Entry(
                        title = resolvedTitle,
                        date = resolvedDate.toString(),
                        time = resolvedTime,
                        minutes = resolvedMinutes.coerceIn(1, 720),
                        kind = resolvedKind,
                        subject = resolvedSubject
                    )
                    val suggestionId = prefillSuggestion?.id
                    if (suggestionId != null && data.agenda.entries.any {
                            it.kind == row.kind && it.subject == row.subject &&
                                it.date == row.date && it.time == row.time && it.title == row.title
                        }
                    ) {
                        feedback = "Already scheduled—edit the title or dismiss the alert."
                        return@clickable
                    }
                    onSave(suggestionId) { old ->
                        val agenda = if (edit == null) {
                            old.agenda.schedule(row, 1)
                        } else {
                            val current = old.agenda.entries.first { it.id == edit.id }
                            check(current.stamp == edit.stamp)
                            old.agenda.merge(Agenda(listOf(row.copy(id = edit.id, done = edit.done, rev = edit.rev + 1))))
                        }
                        if (suggestionId != null) check(agenda != old.agenda)
                        old.copy(agenda = agenda)
                    }
                    onClose()
                },
            contentAlignment = Alignment.Center
        ) {
            Text(
                if (edit == null) "Commit to Runway" else "Save changes",
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                color = Color.White
            )
        }
    }
}

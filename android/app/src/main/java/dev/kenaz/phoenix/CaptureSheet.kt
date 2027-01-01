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
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale

private val captureKinds = listOf(
    "" to "Task",
    "class" to "S2 class",
    "deadline" to "Deadline",
    "assignment" to "Assignment",
    "lab" to "Lab record",
    "submission" to "Submission",
    "exam" to "Exam",
    "holiday" to "Holiday",
    "predicted" to "Predicted topic",
    "confirmed" to "Confirmed topic"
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
    var overrideMinutesText by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(edit?.minutes?.toString())
    }
    var weeksText by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf("1")
    }
    var showAdjust by remember(edit?.id, prefillSuggestion?.id) {
        mutableStateOf(edit != null || prefillSuggestion != null)
    }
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
    val defaultMinutes = when (resolvedKind) {
        "class" -> 45
        "exam" -> 90
        "lab", "submission", "assignment", "deadline" -> 45
        else -> parsed?.minutes ?: 25
    }
    val minutesInput = overrideMinutesText ?: defaultMinutes.toString()
    val resolvedMinutes = minutesInput.toIntOrNull()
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
            if (edit != null) "Update this item in place."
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
                    if (resolvedKind == "class") "Class detail / room (optional)"
                    else "e.g. Submit C record tomorrow 5pm",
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
            resolvedTime,
            resolvedMinutes?.let { "${it}M" },
            if (resolvedKind == "class" && edit == null) "${weeksText.ifBlank { "?" }}W" else null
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
                                .clickable {
                                    if (id == "holiday") overrideSubject = "Campus"
                                    else if (resolvedKind == "holiday") overrideSubject = null
                                    overrideKind = id
                                    feedback = ""
                                }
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
                if (resolvedKind == "predicted" || resolvedKind == "confirmed") {
                    Text(
                        "Predicted topics forecast upcoming lectures; confirmed topics record covered syllabus.",
                        fontSize = 12.sp,
                        color = PhoenixPalette.SkyIce
                    )
                }
                if (resolvedKind.isNotEmpty() && resolvedKind != "holiday") {
                    Text("SUBJECT", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                    semester.find { it.code == resolvedSubject }?.let {
                        Text(it.name, fontSize = 12.sp, color = PhoenixPalette.SkyIce)
                    }
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        (subjects + listOf("Personal")).distinct().forEach { s ->
                            val active = resolvedSubject == s
                            Box(
                                Modifier
                                    .clip(PhoenixPalette.PillShape)
                                    .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                    .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                    .clickable { overrideSubject = s; feedback = "" }
                                    .padding(horizontal = 10.dp, vertical = 5.dp)
                            ) {
                                Text(s, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = if (active) PhoenixPalette.AmberCream else PhoenixPalette.TextSecondary)
                            }
                        }
                    }
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(PhoenixPalette.InnerShape)
                            .background(PhoenixPalette.Panel2)
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.InnerShape)
                            .padding(horizontal = 12.dp, vertical = 10.dp)
                    ) {
                        val subjectFieldValue = overrideSubject ?: parsed?.subject.orEmpty()
                        if (subjectFieldValue.isEmpty()) {
                            Text("Custom subject (or tap chip above)", fontSize = 12.5.sp, color = PhoenixPalette.TextMuted)
                        }
                        BasicTextField(
                            value = subjectFieldValue,
                            onValueChange = { overrideSubject = it.filterNot { c -> c.isISOControl() }.take(32); feedback = "" },
                            singleLine = true,
                            textStyle = TextStyle(color = PhoenixPalette.TextPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace),
                            cursorBrush = SolidColor(PhoenixPalette.Sky),
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                }

                if (resolvedKind != "holiday") {
                    Text("DURATION (MIN)", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                    val presets = if (resolvedKind == "class") listOf(45, 90, 135, 180) else listOf(15, 25, 45, 60, 90)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            presets.forEach { n ->
                                val active = minutesInput == n.toString()
                                Box(
                                    Modifier
                                        .clip(PhoenixPalette.PillShape)
                                        .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                        .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                        .clickable { overrideMinutesText = n.toString(); feedback = "" }
                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                ) {
                                    Text("${n}m", fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = if (active) PhoenixPalette.SkyIce else PhoenixPalette.TextSecondary)
                                }
                            }
                        }
                        Box(
                            Modifier
                                .width(72.dp)
                                .clip(PhoenixPalette.InnerShape)
                                .background(PhoenixPalette.Panel2)
                                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.InnerShape)
                                .padding(horizontal = 10.dp, vertical = 8.dp)
                        ) {
                            BasicTextField(
                                value = minutesInput,
                                onValueChange = {
                                    overrideMinutesText = it.filter { ch -> ch in '0'..'9' }.take(3)
                                    feedback = ""
                                },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                textStyle = TextStyle(color = PhoenixPalette.AmberCream, fontSize = 12.5.sp, fontFamily = FontFamily.Monospace),
                                cursorBrush = SolidColor(PhoenixPalette.Sky),
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                    }
                    if (resolvedKind == "class") {
                        Text(
                            "Enter each uninterrupted block separately to keep breaks free.",
                            fontSize = 11.5.sp,
                            color = PhoenixPalette.TextMuted
                        )
                    }
                }

                if (resolvedKind == "class" && edit == null) {
                    Text("WEEKLY CLASSES (1–24)", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextMuted)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf(1, 4, 12, 16).forEach { w ->
                                val active = weeksText == w.toString()
                                Box(
                                    Modifier
                                        .clip(PhoenixPalette.PillShape)
                                        .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                        .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                        .clickable { weeksText = w.toString(); feedback = "" }
                                        .padding(horizontal = 10.dp, vertical = 6.dp)
                                ) {
                                    Text("${w}w", fontSize = 11.5.sp, fontFamily = FontFamily.Monospace, color = if (active) PhoenixPalette.AmberCream else PhoenixPalette.TextSecondary)
                                }
                            }
                        }
                        Box(
                            Modifier
                                .width(72.dp)
                                .clip(PhoenixPalette.InnerShape)
                                .background(PhoenixPalette.Panel2)
                                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.InnerShape)
                                .padding(horizontal = 10.dp, vertical = 8.dp)
                        ) {
                            BasicTextField(
                                value = weeksText,
                                onValueChange = {
                                    weeksText = it.filter(Char::isDigit).take(2)
                                    feedback = ""
                                },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                textStyle = TextStyle(color = PhoenixPalette.AmberCream, fontSize = 12.5.sp, fontFamily = FontFamily.Monospace),
                                cursorBrush = SolidColor(PhoenixPalette.Sky),
                                modifier = Modifier.fillMaxWidth()
                            )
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
                    if (resolvedKind.isNotEmpty() && resolvedSubject.isBlank()) {
                        feedback = "Choose or enter a subject (1–32 characters)."
                        return@clickable
                    }
                    val n = if (resolvedKind == "class" && edit == null) weeksText.toIntOrNull() ?: 0 else 1
                    if (n !in 1..24 || resolvedDate.year !in 2000..2099 || resolvedDate.plusWeeks(n - 1L).year > 2099) {
                        feedback = "Choose 1–24 weeks within 2000–2099."
                        return@clickable
                    }
                    val minutesVal = if (resolvedKind == "holiday") {
                        edit?.minutes ?: 45
                    } else {
                        minutesInput.toIntOrNull() ?: 0
                    }
                    if (minutesVal !in 1..720) {
                        feedback = "Choose a duration of 1–720 minutes."
                        return@clickable
                    }
                    val row = Entry(
                        title = resolvedTitle,
                        date = resolvedDate.toString(),
                        time = resolvedTime,
                        minutes = minutesVal,
                        kind = resolvedKind,
                        subject = resolvedSubject
                    )
                    val suggestionId = prefillSuggestion?.id
                    if (suggestionId != null && data.agenda.entries.any {
                            !it.deleted && it.kind == row.kind && it.subject == row.subject &&
                                it.date == row.date && it.time == row.time && it.title == row.title
                        }
                    ) {
                        feedback = "Already scheduled—edit the title or dismiss the alert."
                        return@clickable
                    }
                    onSave(suggestionId) { old ->
                        val agenda = if (edit == null) {
                            old.agenda.schedule(row, n)
                        } else {
                            val current = old.agenda.entries.first { it.id == edit.id }
                            check(current.stamp == edit.stamp)
                            old.agenda.merge(
                                Agenda(
                                    listOf(
                                        row.copy(
                                            id = edit.id,
                                            done = edit.done,
                                            rev = edit.rev + 1,
                                            seriesId = edit.seriesId
                                        )
                                    )
                                )
                            )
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

        if (edit != null) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Box(
                    Modifier
                        .weight(1f)
                        .height(42.dp)
                        .clip(PhoenixPalette.PillShape)
                        .background(Color(0x16FF8A7A))
                        .border(1.dp, Color(0x45FF8A7A), PhoenixPalette.PillShape)
                        .clickable {
                            onSave(null) { old ->
                                val current = old.agenda.entries.firstOrNull { it.id == edit.id }
                                    ?: return@onSave old
                                check(current.stamp == edit.stamp)
                                old.copy(agenda = old.agenda.merge(Agenda(listOf(current.markDeleted()))))
                            }
                            onClose()
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Text("Delete", fontSize = 13.sp, color = Color(0xFFFFB4A8), fontWeight = FontWeight.Medium)
                }
                if (edit.seriesId.isNotEmpty()) {
                    Box(
                        Modifier
                            .weight(1f)
                            .height(42.dp)
                            .clip(PhoenixPalette.PillShape)
                            .background(Color(0x12FFFFFF))
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                            .clickable {
                                onSave(null) { old ->
                                    old.copy(agenda = old.agenda.cancelSeriesFrom(edit.seriesId, edit.date))
                                }
                                onClose()
                            },
                        contentAlignment = Alignment.Center
                    ) {
                        Text("Cancel this & future", fontSize = 12.5.sp, color = PhoenixPalette.TextSecondary)
                    }
                }
            }
        }
    }
}

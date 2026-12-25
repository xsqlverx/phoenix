package dev.kenaz.phoenix

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.util.Locale

internal data class GridDay(
    val date: LocalDate,
    val blocks: Int,
    val completedTasks: Int,
    val minutes: Int,
    val level: Int,
    val isToday: Boolean,
    val isFuture: Boolean
)

internal data class CapturedDraft(
    val title: String,
    val kind: String,
    val subject: String,
    val date: LocalDate,
    val time: String,
    val minutes: Int
)

internal fun consistencyGrid(
    agenda: Agenda,
    focusDays: Map<String, Int>,
    focusMinutes: Map<String, Int>,
    today: LocalDate
): List<GridDay> {
    val currentMonday = today.minusDays((today.dayOfWeek.value - 1).toLong())
    val gridStart = currentMonday.minusWeeks(3)
    val rows = agenda.visible().filterNot { it.kind == "confirmed" || it.kind == "holiday" }
    val doneByDay = rows.filter { it.done }.groupBy { it.date }
    return List(28) { i ->
        val day = gridStart.plusDays(i.toLong())
        val key = day.toString()
        val blocks = focusDays[key] ?: 0
        val completed = doneByDay[key]?.size ?: 0
        val mins = (focusMinutes[key] ?: 0) + (doneByDay[key]?.sumOf { it.minutes } ?: 0)
        val score = blocks + completed
        val future = day.isAfter(today)
        val level = when {
            future || score == 0 -> 0
            score == 1 -> 1
            score == 2 -> 2
            else -> 3
        }
        GridDay(day, blocks, completed, mins, level, day == today, future)
    }
}

internal fun executionStreak(
    agenda: Agenda,
    focusDays: Map<String, Int>,
    today: LocalDate
): Int {
    val rows = agenda.visible().filterNot { it.kind == "confirmed" || it.kind == "holiday" }
    val activeDates = rows.filter { it.done }.map { it.date }.toMutableSet().apply {
        addAll(focusDays.filterValues { it > 0 }.keys)
    }
    var cursor = if (today.toString() in activeDates) today else today.minusDays(1)
    var streak = 0
    while (cursor.toString() in activeDates && streak < 365) {
        streak++
        cursor = cursor.minusDays(1)
    }
    return streak
}

internal fun momentumCurve(
    agenda: Agenda,
    focusDays: Map<String, Int>,
    focusMinutes: Map<String, Int>,
    today: LocalDate
): List<Float> {
    val rows = agenda.visible().filterNot { it.kind == "confirmed" || it.kind == "holiday" }
    val raw = List(7) { offset ->
        val day = today.minusDays((6 - offset).toLong()).toString()
        val blocks = (focusDays[day] ?: 0) * 25
        val mins = focusMinutes[day] ?: 0
        val done = rows.count { it.date == day && it.done } * 20
        (blocks + mins + done).toFloat()
    }
    val peak = maxOf(60f, raw.maxOrNull() ?: 60f)
    return raw.mapIndexed { idx, v ->
        val prev = if (idx > 0) raw[idx - 1] else v
        ((v * 0.72f + prev * 0.28f) / peak).coerceIn(0.08f, 1f)
    }
}

internal fun cockpitInsight(
    agenda: Agenda,
    focusDays: Map<String, Int>,
    now: LocalDateTime,
    budget: Int
): String {
    val rows = agenda.visible()
    val today = now.toLocalDate()
    val tightest = semester.mapNotNull { c ->
        val rec = c.record(agenda.entries) ?: return@mapNotNull null
        val h = hoursOf(fields(rec))
        if (h.held > 0 && h.gap > 0) c to h else null
    }.maxByOrNull { (_, h) -> h.gap }

    val nextDue = rows.filter { it.due && !it.done && it.date >= today.toString() }
        .minWithOrNull(compareBy({ it.date }, { it.time }))

    val (gap, picks) = pickNow(rows, now, budget)
    val streak = executionStreak(agenda, focusDays, today)
    val todayBlocks = focusDays[today.toString()] ?: 0

    return when {
        tightest != null -> {
            val (c, h) = tightest
            val short = c.name.substringBefore(":")
            String.format(Locale.ROOT, "%s at %.1f%% — attend next %d h to hit 75%%.", short, 100f * h.ratio, h.gap)
        }
        nextDue != null && LocalDate.parse(nextDue.date).toEpochDay() - today.toEpochDay() <= 1L -> {
            val whenLabel = if (nextDue.date == today.toString()) "today at ${nextDue.time}" else "tomorrow at ${nextDue.time}"
            "${nextDue.title} due $whenLabel — lock a block in before it stacks up."
        }
        picks.isNotEmpty() && gap >= 5 -> {
            val top = picks.first()
            "$gap min clear before your next block — start ${top.title} now."
        }
        streak > 0 || todayBlocks > 0 ->
            "Streak at $streak day${if (streak == 1) "" else "s"} · $todayBlocks lock-in block${if (todayBlocks == 1) "" else "s"} logged today."
        rows.isEmpty() ->
            "Add your S2 timetable or capture one line below to set today's runway."
        else ->
            "All urgent work cleared. Keep the streak alive with one short lock-in block."
    }
}

private val courseAliases = listOf(
    "A205PHT02" to listOf("physics", "pht02", "optics"),
    "A205EST04" to listOf("programming in c", "prog in c", "c lab", "c record", "est04", " c "),
    "A205PCT05" to listOf("discrete", "pct05", "dm"),
    "A205MAT01" to listOf("math 2", "maths 2", "mathematics 2", "mat01", "linear algebra", "math"),
    "A205EST03" to listOf("computing", "hardware", "web design", "est03", "foc"),
    "A205EST06" to listOf("entrepreneurship", "ipr", "est06"),
    "A205ESL08" to listOf("workshop", "it workshop", "esl08"),
    "A205HWT07" to listOf("health", "wellness", "hwt07")
)

private val explicitDate = Regex("""\b(\d{1,2})[./-](\d{1,2})(?:[./-](20\d{2}))?\b""")
private val isoDate = Regex("""\b(20\d{2})-(\d{2})-(\d{2})\b""")
private val clockPattern = Regex("""\b(\d{1,2})(?::(\d{2}))?\s*(am|pm)\b|\b([01]?\d|2[0-3]):([0-5]\d)\b""", RegexOption.IGNORE_CASE)

internal fun parseQuickCapture(raw: String, now: LocalDateTime): CapturedDraft? {
    val clean = raw.filterNot { it.isISOControl() }.trim().replace(Regex("\\s+"), " ")
    if (clean.isEmpty()) return null
    val low = " ${clean.lowercase(Locale.ROOT)} "

    val kind = when {
        "exam" in low || "quiz" in low || "viva" in low || "test" in low -> "exam"
        "lab" in low || "record" in low -> "lab"
        "submit" in low || "submission" in low -> "submission"
        "assignment" in low -> "assignment"
        "due" in low || "deadline" in low -> "deadline"
        "holiday" in low || "off day" in low -> "holiday"
        "class" in low || "lecture" in low -> "class"
        else -> ""
    }

    val matchedCourse = semester.firstOrNull { low.contains(it.code.lowercase(Locale.ROOT)) }?.code
        ?: courseAliases.firstOrNull { (_, keys) -> keys.any { it in low } }?.first
        ?: if (kind.isNotEmpty() && kind != "holiday") "Personal" else if (kind == "holiday") "Campus" else ""

    val today = now.toLocalDate()
    val date = isoDate.find(clean)?.let {
        runCatching { LocalDate.of(it.groupValues[1].toInt(), it.groupValues[2].toInt(), it.groupValues[3].toInt()) }.getOrNull()
    } ?: explicitDate.find(clean)?.let { m ->
        val day = m.groupValues[1].toInt()
        val month = m.groupValues[2].toInt()
        val year = m.groupValues[3].toIntOrNull() ?: today.year
        runCatching {
            val d = LocalDate.of(year, month, day)
            if (m.groupValues[3].isEmpty() && d.isBefore(today.minusDays(7))) d.plusYears(1) else d
        }.getOrNull()
    } ?: when {
        "tomorrow" in low || " tmrw " in low || " tmr " in low -> today.plusDays(1)
        "today" in low -> today
        else -> {
            val weekday = listOf(
                DayOfWeek.MONDAY to listOf("monday", "mon"),
                DayOfWeek.TUESDAY to listOf("tuesday", "tue"),
                DayOfWeek.WEDNESDAY to listOf("wednesday", "wed"),
                DayOfWeek.THURSDAY to listOf("thursday", "thu"),
                DayOfWeek.FRIDAY to listOf("friday", "fri"),
                DayOfWeek.SATURDAY to listOf("saturday", "sat"),
                DayOfWeek.SUNDAY to listOf("sunday", "sun")
            ).firstOrNull { (_, names) -> names.any { " $it " in low } }?.first
            if (weekday != null) {
                var offset = (weekday.value - today.dayOfWeek.value + 7) % 7
                if (offset == 0) offset = 7
                today.plusDays(offset.toLong())
            } else today
        }
    }

    val time = clockPattern.find(clean)?.let { m ->
        if (m.groupValues[4].isNotEmpty()) {
            val h = m.groupValues[4].toInt()
            val min = m.groupValues[5].toInt()
            LocalTime.of(h, min).format(hm)
        } else {
            var h = m.groupValues[1].toInt()
            val min = m.groupValues[2].toIntOrNull() ?: 0
            val mer = m.groupValues[3].lowercase(Locale.ROOT)
            if (mer == "pm" && h in 1..11) h += 12
            if (mer == "am" && h == 12) h = 0
            if (h in 0..23 && min in 0..59) LocalTime.of(h, min).format(hm) else null
        }
    } ?: now.plusHours(1).withMinute(0).format(hm)

    val title = clean.take(80)
    val duration = when (kind) {
        "class" -> 45
        "exam" -> 90
        "lab", "submission", "assignment", "deadline" -> 45
        else -> 25
    }
    return CapturedDraft(
        title = title,
        kind = kind,
        subject = matchedCourse,
        date = date.takeIf { it.year in 2000..2099 } ?: today,
        time = time,
        minutes = duration
    )
}

package dev.kenaz.phoenix

import java.time.Duration
import java.time.LocalDateTime

internal fun pickNow(rows: List<Entry>, now: LocalDateTime, budget: Int): Pair<Int, List<Entry>> {
    var gap = budget
    for (e in rows.filter { it.kind == "class" || it.kind == "exam" }) {
        val start = LocalDateTime.parse(e.date + "T" + e.time)
        if (now >= start.plusMinutes(e.minutes.toLong())) continue
        gap = minOf(gap, Duration.between(now, start).toMinutes().coerceAtLeast(0).toInt())
    }
    val day = now.toLocalDate().toString()
    return gap to rows.filter {
        gap >= 5 && !it.done && (it.due || it.kind.isEmpty() && it.date <= day) &&
            (it.kind != "exam" || it.date + "T" + it.time > now.toString())
    }.sortedWith(
        compareBy<Entry>(
            { if (it.due && it.date <= day) 0 else if (it.date == day) 1 else if (it.due) 2 else 3 },
            { it.minutes > gap },
            { it.date },
            { it.time },
            { it.id }
        )
    )
}

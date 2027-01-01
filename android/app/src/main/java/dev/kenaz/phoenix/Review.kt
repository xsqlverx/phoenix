package dev.kenaz.phoenix

import java.time.LocalDate
import java.util.UUID
import org.json.JSONObject

internal data class Review(val day: String, val interval: Int, val rev: Long, val stamp: String) {
    init {
        val date = LocalDate.parse(day)
        require(date.year in 2000..2099 && day == date.toString())
        require(interval in listOf(1, 3, 7, 14, 30))
        require(rev in 1..1_000_000_000L && tokenPattern.matches(stamp))
    }
    fun due() = LocalDate.parse(day).plusDays(interval.toLong())
    fun json(): JSONObject = JSONObject().put("day", day).put("interval", interval)
        .put("rev", rev).put("stamp", stamp)
}

internal data class Prompt(val id: String, val course: String, val question: String, val answer: String)
internal data class Round(val completed: Int, val next: Prompt?, val earliest: LocalDate?)

internal fun foundations(lines: Sequence<String>) = lines.filter { it.isNotBlank() }.map {
    val fields = it.split('\t')
    require(fields.size == 4)
    Prompt(fields[0], fields[1], fields[2], fields[3])
}.toList()

internal fun Agenda.round(today: LocalDate, starters: List<Prompt>): Round {
    val day = today.toString()
    val completed = reviews.values.count { it.day == day }
    val topics = entries.filter { !it.deleted && it.kind == "confirmed" && it.date <= day }
        .sortedWith(compareByDescending<Entry> { it.date }.thenBy { it.id })
        .map { Prompt(it.id, it.subject, it.title,
            "Check your notes. Can you explain the main idea and give an example without looking?") }
    val cards = topics + starters
    val next = if (completed >= 3) null else cards.asSequence()
        .filter { reviews[it.id]?.due()?.let { due -> due <= today } ?: true }
        .minWithOrNull(compareBy<Prompt>({ it.id.length != 32 }, { reviews[it.id]?.due() ?: LocalDate.MAX }))
    return Round(completed, next, if (next == null) cards.minOfOrNull {
        maxOf(today.plusDays(1), reviews[it.id]?.due() ?: today)
    } else null)
}

internal fun Agenda.intervalAfter(id: String): Int = when (reviews[id]?.interval) {
    null, 1 -> 3
    3 -> 7
    7 -> 14
    else -> 30
}

internal fun Agenda.rate(id: String, day: LocalDate, recalled: Boolean): Agenda {
    val old = reviews[id]
    if (old != null && old.due() > day) return this
    if (reviews.values.count { it.day == day.toString() } >= 3) return this
    val record = Review(day.toString(), if (recalled) intervalAfter(id) else 1,
        (old?.rev ?: 0L) + 1L, UUID.randomUUID().toString().replace("-", ""))
    return merge(Agenda(reviews = mapOf(id to record)))
}

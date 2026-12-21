package dev.kenaz.phoenix

import java.time.*
import java.time.format.DateTimeFormatter
import java.util.Locale

internal data class BriefSection(val heading:String, val lines:List<String>)

internal fun morningPlan(agenda:Agenda, now:LocalDateTime, budget:Int):List<BriefSection> {
    val rows=agenda.visible().sortedWith(compareBy({it.date},{it.time},{it.id}))
    val day=now.toLocalDate()
    val today=rows.filter { it.date==day.toString() }
    val classes=today.filter { it.kind=="class" }
    val due=today.filter { it.due && !it.done }
    val clock=DateTimeFormatter.ofPattern("h:mm a",Locale.ENGLISH)
    fun Entry.line()=LocalTime.parse(time).format(clock)+" · "+
        listOf(subject,title).filter { it.isNotBlank() }.distinct().joinToString(" · ")
    val (gap,picks)=pickNow(rows,now,budget)
    val next=picks.firstOrNull()
    val idea=when {
        gap<5 -> "Keep this time free for class or an exam. Check back during a break."
        next!=null -> {
            val label=listOf(next.subject,next.title).filter{it.isNotBlank()}.distinct().joinToString(" · ")
            val whenDue=when {
                !next.due -> ""
                next.date<day.toString() -> " Check if it still needs submitting."
                next.date==day.toString() -> " It’s on today’s schedule."
                else -> " It’s coming up on "+LocalDate.parse(next.date).format(DateTimeFormatter.ofPattern("EEEE, MMMM d",Locale.ENGLISH))+"."
            }
            "If you have time, spend up to ${minOf(gap,next.minutes)} minutes on $label.$whenDue"
        }
        classes.any { it.time>now.format(hm) } -> {
            val first=classes.first { it.time>now.format(hm) }
            "Before your next lecture, check that you have your ${first.subject} materials."
        }
        rows.isEmpty() -> "Your planner is empty. Add a session on Today when you’re ready."
        else -> "No extra work to suggest. Enjoy the space in your day."
    }
    return listOf(
        BriefSection("Lectures",classes.map{it.line()}.ifEmpty{listOf("No lectures scheduled today.")}),
        BriefSection("Deadlines and exams",due.map{it.line()}.ifEmpty{listOf("No open deadlines or exams today.")}),
        BriefSection("One idea",listOf(idea))
    )
}

internal fun nextMorning(now:ZonedDateTime, minute:Int):ZonedDateTime {
    val time=LocalTime.of(minute/60,minute%60)
    val today=now.toLocalDate().atTime(time).atZone(now.zone)
    return if(today>now) today else now.toLocalDate().plusDays(1).atTime(time).atZone(now.zone)
}

internal fun morningDue(now:LocalDateTime, minute:Int, last:String?)=
    now.hour<12 && now.hour*60+now.minute>=minute && last!=now.toLocalDate().toString()

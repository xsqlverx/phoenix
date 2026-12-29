package dev.kenaz.phoenix

import org.junit.Assert.*
import org.junit.Test
import java.time.*

class BriefTest {
    private val now=LocalDateTime.parse("2026-12-21T07:00")
    private val day=now.toLocalDate().toString()
    private val lesson=Entry("Circuits",day,"09:00",kind="class",subject="EE")
    private val lab=Entry("Record",day,"14:00",kind="lab",subject="CS")

    @Test fun oncePerMorning(){
        assertFalse(morningDue(now.minusMinutes(1),420,null))
        assertTrue(morningDue(now,420,null))
        assertFalse(morningDue(now.plusHours(1),420,day))
        assertFalse(morningDue(now.plusHours(5),420,null))
        assertTrue(morningDue(now.plusDays(1),420,day))
    }
    @Test fun nextAlarmUsesLocalClock(){
        val before=ZonedDateTime.parse("2026-03-07T07:00-05:00[America/New_York]")
        assertEquals(23L,Duration.between(before,nextMorning(before,420)).toHours())
        assertEquals(before,nextMorning(before.minusMinutes(1),420))
    }
    @Test fun realAgenda(){
        val plan=morningPlan(Agenda(listOf(lesson,lab,lab.copy(title="Finished",done=true),
            lesson.copy(title="Earlier",time="08:00"),lesson.copy(date="2026-12-22"))),now,15)
        assertEquals(2,plan[0].lines.size)
        assertTrue(plan[0].lines.first().contains("Earlier"))
        assertTrue(plan[1].lines.single().contains("Record"))
        assertTrue(plan[2].lines.single().contains("15 minutes"))
        assertTrue(plan[2].lines.single().contains("Record"))
    }
    @Test fun classAndHoliday(){
        val rows=listOf(lesson,lab)
        assertTrue(morningPlan(Agenda(rows),now.plusHours(2),30).last().lines.single().contains("free"))
        val holiday=lesson.copy(kind="holiday")
        assertTrue(morningPlan(Agenda(rows+holiday),now,30).first().lines.single().contains("No lectures"))
        assertTrue(morningPlan(Agenda(),now,30).last().lines.single().contains("empty"))
    }
}

package dev.kenaz.phoenix

import java.io.File
import java.time.LocalDate
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ReviewTest {
    private val day = LocalDate.parse("2028-02-29")
    private val cards = File("src/main/assets/foundations.tsv").useLines { foundations(it) }

    @Test fun threeQuestionsWithoutCalendarOrFakeActivity() {
        assertEquals(30, cards.map { it.id }.distinct().size)
        var agenda = Agenda.parse(JSONObject("""{"entries":[]}"""))
        for (id in listOf("c01", "d01", "m01")) {
            assertEquals(id, agenda.round(day, cards).next!!.id)
            agenda = agenda.rate(id, day, id != "c01")
            assertEquals(agenda, agenda.rate(id, day, false))
        }
        assertNull(agenda.round(day, cards).next)
        assertEquals(agenda, agenda.rate("c02", day, true))
        assertTrue(agenda.entries.isEmpty())
        val restored = Agenda.parse(agenda.json())
        assertEquals(agenda, restored)
        assertEquals("c01", restored.round(day.plusDays(1), cards).next!!.id)
        assertEquals("d01", restored.rate("c01", day.plusDays(1), true)
            .round(day.plusDays(3), cards).next!!.id)
    }

    @Test fun realTopicsComeFirstButPredictionsWait() {
        val topic = Entry("Recursion", day.toString(), "10:00", kind = "confirmed", subject = "C", done = true)
        val agenda = Agenda(listOf(topic))
        assertEquals(topic.id, agenda.round(day, cards).next!!.id)
        assertEquals("c01", agenda.round(day.minusDays(1), cards).next!!.id)
        assertEquals("c01", Agenda(listOf(topic.copy(kind = "predicted"))).round(day, cards).next!!.id)
        val first = agenda.rate(topic.id, day, false)
        val second = agenda.rate(topic.id, day, true)
        assertEquals(first.merge(second), second.merge(first))
        assertEquals(agenda.entries, first.entries)
    }

    @Test fun intervalsIncreaseAndReset() {
        var date = day
        var agenda = Agenda()
        for (interval in listOf(3, 7, 14, 30, 30, 1)) {
            agenda = agenda.rate("c01", date, interval != 1)
            date = date.plusDays(interval.toLong())
            assertEquals(date, agenda.reviews.getValue("c01").due())
        }
    }
}

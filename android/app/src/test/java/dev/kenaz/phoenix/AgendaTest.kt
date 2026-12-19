package dev.kenaz.phoenix

import java.io.File
import java.nio.file.Files
import org.junit.Assert.*
import org.junit.Test

class AgendaTest {
    @Test fun timetable() {
        val lab = Entry("Lab", "2028-02-22", "09:00", kind = "class", subject = "Example")
        val schedule = Agenda().schedule(lab, 3)
        assertEquals("2028-02-29", schedule.entries[1].date)
        assertEquals(schedule, schedule.schedule(lab, 3))
        assertTrue(runCatching { schedule.schedule(lab, 25) }.isFailure)
    }

    @Test fun roundTrip() {
        val exe = System.getenv("PHOENIX_INTEROP") ?: error("Run with the hosted Rust fixture")
        val dir = Files.createTempDirectory("phoenix-test").toFile()
        fun step(mode: String) {
            assertEquals(0, ProcessBuilder(exe, mode).directory(dir).inheritIO().start().waitFor())
        }
        try {
            step("send")
            val key = File(dir, "test.key").readText()
            val bytes = File(dir, "pc.phx").readBytes()
            val phone = Agenda.open(bytes, key)
            assertEquals("Sample Ω", phone.entries.single().title)
            val edited = phone.merge(Agenda(listOf(phone.entries.single().toggle(),
                Entry("Offline phone", "2028-03-01", "12:00", kind = "deadline", subject = "Sample"))))
            assertEquals(edited, edited.merge(phone))
            File(dir, "phone.phx").writeBytes(edited.seal(key))
            step("receive")
            val result = Agenda.open(File(dir, "return.phx").readBytes(), key)
            assertEquals(3, result.entries.size)
            assertEquals("deadline", result.entries[1].kind)
            assertEquals("Sample", result.entries[1].subject)
            assertEquals(result, edited.merge(result).merge(phone))
            assertTrue(result.entries.first().done)
            assertTrue(runCatching { Entry("Invalid", "2027-02-29", "09:00") }.isFailure)
            bytes[20] = (bytes[20].toInt() xor 1).toByte()
            assertTrue(runCatching { Agenda.open(bytes, key) }.isFailure)
        } finally {
            dir.listFiles()?.forEach { it.delete() }
            dir.delete()
        }
    }
}

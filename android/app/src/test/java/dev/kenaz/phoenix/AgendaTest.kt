package dev.kenaz.phoenix

import java.io.File
import java.nio.file.Files
import org.junit.Assert.*
import org.junit.Test

class AgendaTest {
    @Test fun nowRespectsGapsAndDeadlines(){
        val now=java.time.LocalDateTime.parse("2026-12-21T09:00")
        val task=Entry("Read","2026-12-21","10:00")
        val due=task.copy(title="Record",kind="lab",subject="EE")
        val lesson=task.copy(kind="class",subject="CS",time="09:08")
        val rows=listOf(task,due,lesson,task.copy(done=true))
        assertEquals(8 to listOf(due,task), pickNow(rows,now,30))
        assertTrue(pickNow(rows,now.plusMinutes(10),30).second.isEmpty())
        assertEquals(15,pickNow(rows,now.plusHours(1),15).first)
        assertTrue(pickNow(emptyList(),now,15).second.isEmpty())
    }

    @Test fun quickHours(){
        val before=listOf("","6","8","1","35","45")
        val missed=hoursOf(before).logged(before,false)
        assertEquals(3,hoursOf(missed).gap)
        assertEquals("1",missed[3])
        assertEquals(0,hoursOf(before).gap)
        val original=Study().saveAcademic(3,null,before)
        val row=semester[3].record(original.agenda.entries)!!
        val next=original.saveAcademic(3,row,missed)
        val changed=next.agenda.entries.single()
        assertEquals(row.id,changed.id)
        assertEquals(2L,changed.rev)
        assertTrue(runCatching{next.saveAcademic(3,row,before)}.isFailure)
        assertEquals(before,fields(next.saveAcademic(3,changed,before).agenda.entries.single()))
        assertEquals(7,hoursOf(hoursOf(before).logged(before,true)).present)
    }
    @Test fun academics(){
        val v=listOf("","6","8","1","40","23")
        assertEquals(0.0,semester.first().points(v)!!,0.0)
        assertEquals(10.0,semester.first().points(v.dropLast(1)+"50")!!,0.0)
        assertEquals(22,semester.sumOf{it.weight})
        assertTrue(attendance(v).contains("75.0%"))
        assertFalse(semester.first().valid(v.toMutableList().apply{set(3,"7")}))
        val holiday=Entry("Off","2027-01-05","00:00",kind="holiday",subject="Campus")
        val lecture=holiday.copy(kind="class",subject=semester.first().code)
        assertEquals(listOf(holiday),Agenda(listOf(holiday,lecture)).visible())
        assertEquals(2,Agenda(listOf(holiday.toggle(),lecture)).visible().size)
    }

    @Test fun dates(){
        val today=java.time.LocalDate.of(2027,1,30)
        assertEquals("exam" to today.plusDays(1),suggestion("Exam tomorrow",today))
        assertNull(suggestion("submit 31/02/2027",today))
        assertNull(suggestion("assignment 10/01/2027 to 12/01/2027",today))
        assertNull(suggestion("See you tomorrow",today))
    }
    @Test fun planner(){
        val c=semester.first()
        val line="1\tA205MAT01\t7\t8\t2\t87.5\t62.5"
        assertEquals(listOf("7","8","2"),c.reportHours(line))
        assertNull(semester[1].reportHours(line))
        val lab=Entry("Lab","2027-02-01","09:00",kind="class",subject=c.code)
        val holiday=Entry("Holiday",lab.date,"00:00",kind="holiday",subject="Campus")
        val rows=Agenda(listOf(holiday)).schedule(lab,3)
        val result=rows.forecast(c.code,listOf("Topic"),java.time.LocalDateTime.parse("2027-01-31T09:00"))
        assertEquals("2027-02-08",result.single().date)
        assertEquals("predicted",result.single().kind)
    }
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
            assertEquals(2, phone.entries.size)
            val sample = phone.entries.first { it.title == "Sample Ω" }
            val cls = phone.entries.first { it.title == "Class Ω" }
            assertTrue(cls.seriesId.isNotEmpty())
            assertEquals(1, phone.profiles.size)
            assertEquals(1, phone.focusSessions.size)
            assertEquals(3, phone.reviews.getValue("c01").interval)
            val reviewed = phone.rate("c01", java.time.LocalDate.parse("2028-03-03"), true)
            val edited = reviewed.merge(
                Agenda(
                    entries = listOf(
                        sample.toggle(),
                        cls.markDeleted(),
                        Entry("Offline phone", "2028-03-01", "12:00", kind = "deadline", subject = "Sample")
                    )
                )
            ).recordFocusSession("2028-02-29", 20, "A205EST04", "", "academic")
            assertEquals(edited, edited.merge(phone))
            File(dir, "phone.phx").writeBytes(edited.seal(key))
            val nonce=ByteArray(12).also{java.security.SecureRandom().nextBytes(it)}
            val encrypted=Agenda.cipher(javax.crypto.Cipher.ENCRYPT_MODE,key,nonce,
                "PhoenixPDF/1/test/A205MAT01/example".toByteArray()).doFinal("%PDF-synthetic".toByteArray())
            File(dir,"material.bin").writeBytes(nonce+encrypted)
            val course=Entry("Demo|6|8|1|30|45","2027-01-01","00:00",kind="academic",subject="A205MAT01",done=true)
            File(dir,"academic.phx").writeBytes(Agenda(listOf(course)).seal(key))
            step("receive")
            assertEquals(course,Agenda.open(File(dir,"academic-return.phx").readBytes(),key).entries.single())
            val result = Agenda.open(File(dir, "return.phx").readBytes(), key)
            assertEquals(edited.reviews, result.reviews)
            assertEquals(4, result.entries.size)
            assertEquals(3, result.active().size)
            assertEquals(2, result.focusSessions.size)
            assertEquals(1, result.profiles.size)
            val offline = result.entries.first { it.title == "Offline phone" }
            assertEquals("deadline", offline.kind)
            assertEquals("Sample", offline.subject)
            assertEquals(result, edited.merge(result).merge(phone))
            assertTrue(result.entries.first { it.title == "Sample Ω" }.done)
            assertTrue(result.entries.first { it.title == "Class Ω" }.deleted)
            assertTrue(runCatching { Entry("Invalid", "2027-02-29", "09:00") }.isFailure)
            bytes[20] = (bytes[20].toInt() xor 1).toByte()
            assertTrue(runCatching { Agenda.open(bytes, key) }.isFailure)
        } finally {
            dir.listFiles()?.forEach { it.delete() }
            dir.delete()
        }
    }

    @Test fun quickCaptureAndTelemetry() {
        val now = java.time.LocalDateTime.parse("2026-12-25T14:15")
        val draft = parseQuickCapture("Submit C record tomorrow 5pm", now)!!
        assertEquals("lab", draft.kind)
        assertEquals("A205EST04", draft.subject)
        assertEquals(now.toLocalDate().plusDays(1), draft.date)
        assertEquals("17:00", draft.time)

        val quiz = parseQuickCapture("Discrete quiz 28/12 9:30", now)!!
        assertEquals("exam", quiz.kind)
        assertEquals("A205PCT05", quiz.subject)
        assertEquals(java.time.LocalDate.of(2026, 12, 28), quiz.date)
        assertEquals("09:30", quiz.time)

        val today = now.toLocalDate()
        val doneEntry = Entry("Proofs", today.toString(), "10:00", done = true)
        val study = Study(agenda = Agenda(listOf(doneEntry)))
            .recordFocus(today, 25)
            .recordFocus(today, 20)
        val (focusDays, focusMinutes) = study.focusStats()
        assertEquals(2, focusDays[today.toString()])
        assertEquals(45, focusMinutes[today.toString()])

        val grid = consistencyGrid(study.agenda, focusDays, focusMinutes, today)
        assertEquals(28, grid.size)
        val todayCell = grid.single { it.isToday }
        assertEquals(2, todayCell.blocks)
        assertEquals(1, todayCell.completedTasks)
        assertEquals(3, todayCell.level)
        assertEquals(1, executionStreak(study.agenda, focusDays, today))

        val curve = momentumCurve(study.agenda, focusDays, focusMinutes, today)
        assertEquals(7, curve.size)
        assertTrue(curve.last() > curve.first())
    }

    @Test fun captureSchedulingAndRollingBackups() {
        val classRow = Entry("Lecture", "2027-01-04", "09:00", kind = "class", subject = "A205MAT01", minutes = 90)
        val topicPred = Entry("Eigenvalues", "2027-01-04", "10:00", kind = "predicted", subject = "A205MAT01", minutes = 45)
        val topicConf = Entry("Matrices", "2027-01-02", "10:00", kind = "confirmed", subject = "A205MAT01", minutes = 45)
        val shortTask = Entry("Read summary", "2027-01-04", "18:00", kind = "", subject = "", minutes = 25)
        val agenda = Agenda().schedule(classRow, 3).merge(Agenda(listOf(topicPred, topicConf, shortTask)))
        assertEquals(3, agenda.entries.count { it.kind == "class" && it.minutes == 90 })
        assertEquals(1, agenda.entries.count { it.kind == "predicted" })
        assertEquals(1, agenda.entries.count { it.kind == "confirmed" })
        assertEquals(25, agenda.entries.single { it.title == "Read summary" }.minutes)

        val dir = Files.createTempDirectory("phoenix-backup-test").toFile()
        try {
            for (d in 10..19) {
                writeEncryptedSnapshot(File(dir, "daily-2026-12-$d.bin"), byteArrayOf(d.toByte()))
            }
            pruneRollingBackups(dir, "daily-", ".bin", MAX_DAILY_BACKUPS)
            val kept = dir.listFiles { f -> f.name.startsWith("daily-") }!!.map { it.name }.sorted()
            assertEquals(MAX_DAILY_BACKUPS, kept.size)
            assertEquals("daily-2026-12-13.bin", kept.first())
            assertEquals("daily-2026-12-19.bin", kept.last())
        } finally {
            dir.listFiles()?.forEach { it.delete() }
            dir.delete()
        }

        assertTrue(isNewerVersion("0.6.2", "0.5.0"))
        assertTrue(isNewerVersion("0.6.10", "0.6.2"))
        assertFalse(isNewerVersion("0.6.2", "0.6.2"))
        assertFalse(isNewerVersion("0.5.0", "0.6.2"))
    }
}

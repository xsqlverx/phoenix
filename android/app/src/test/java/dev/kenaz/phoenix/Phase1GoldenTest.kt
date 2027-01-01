package dev.kenaz.phoenix

import java.io.File
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class Phase1GoldenTest {
    private fun loadFixture(): JSONObject {
        val envPath = System.getenv("PHOENIX_GOLDEN")
        val candidates = listOfNotNull(
            envPath?.let { File(it) },
            File("../../shared/golden-phase1.json"),
            File("../shared/golden-phase1.json"),
            File("shared/golden-phase1.json")
        )
        val file = candidates.firstOrNull { it.isFile }
            ?: error("Could not locate shared/golden-phase1.json from ${File(".").absolutePath}")
        return JSONObject(file.readText())
    }

    @Test fun matchesSharedPhase1GoldenFixtures() {
        val json = loadFixture()

        val valid = json.getJSONArray("valid_entries")
        for (i in 0 until valid.length()) {
            val e = Agenda.parseEntry(valid.getJSONObject(i))
            assertEquals(e, Agenda.parseEntry(e.json()))
        }

        val invalid = json.getJSONArray("invalid_entries")
        for (i in 0 until invalid.length()) {
            val obj = invalid.getJSONObject(i)
            assertTrue("expected invalid: ${obj.optString("reason")}", runCatching {
                Agenda.parseEntry(obj)
            }.isFailure)
        }

        // Tombstone merge
        val tm = json.getJSONObject("tombstone_merge")
        val merged = Agenda.parse(tm.getJSONObject("local"))
            .merge(Agenda.parse(tm.getJSONObject("remote")))
        val expectedDeleted = tm.getJSONObject("expected_deleted")
        for (id in expectedDeleted.keys()) {
            val entry = merged.entries.first { it.id == id }
            assertEquals(expectedDeleted.getBoolean(id), entry.deleted)
        }
        assertEquals(tm.getInt("expected_active_count"), merged.active().size)

        // Series cancel
        val so = json.getJSONObject("series_ops")
        val seriesArr = so.getJSONArray("entries")
        val seriesAgenda = Agenda(List(seriesArr.length()) { Agenda.parseEntry(seriesArr.getJSONObject(it)) })
            .cancelSeriesFrom(so.getString("series_id"), so.getString("cancel_from"))
        val expectedActive = so.getJSONArray("expected_active_after_cancel")
        assertEquals(
            List(expectedActive.length()) { expectedActive.getString(it) },
            seriesAgenda.active().map { it.id }
        )

        // Focus session G-Set merge
        val fm = json.getJSONObject("focus_merge")
        val localSessionsArr = fm.getJSONArray("local")
        val remoteSessionsArr = fm.getJSONArray("remote")
        val mergedFocus = Agenda(
            focusSessions = List(localSessionsArr.length()) { Agenda.parseFocusSession(localSessionsArr.getJSONObject(it)) }
        ).merge(
            Agenda(
                focusSessions = List(remoteSessionsArr.length()) { Agenda.parseFocusSession(remoteSessionsArr.getJSONObject(it)) }
            )
        )
        assertEquals(fm.getInt("expected_count"), mergedFocus.focusSessions.size)
        val (_, mins) = mergedFocusStats(emptyMap(), emptyMap(), mergedFocus.focusSessions)
        val expectedMins = fm.getJSONObject("expected_total_minutes_on_date")
        for (day in expectedMins.keys()) {
            assertEquals(expectedMins.getInt(day), mins[day] ?: 0)
        }

        // Academic profile merge
        val pm = json.getJSONObject("profile_merge")
        val mergedProfiles = Agenda(profiles = listOf(Agenda.parseProfile(pm.getJSONObject("local"))))
            .merge(Agenda(profiles = listOf(Agenda.parseProfile(pm.getJSONObject("remote")))))
        assertEquals(pm.getString("expected_name"), mergedProfiles.profiles.single().name)
        assertEquals(pm.getInt("expected_course_count"), mergedProfiles.profiles.single().courses.size)

        // Built-in preset validity
        assertEquals(8, aisatS2Profile().courses.size)

        // Review merge
        val rm = json.getJSONObject("review_merge")
        val rid = rm.getString("id")
        fun parseReview(o: JSONObject) = Review(o.getString("day"), o.getInt("interval"), o.getLong("rev"), o.getString("stamp"))
        val mergedReview = Agenda(reviews = mapOf(rid to parseReview(rm.getJSONObject("local"))))
            .merge(Agenda(reviews = mapOf(rid to parseReview(rm.getJSONObject("remote")))))
        assertEquals(rm.getInt("expected_interval"), mergedReview.reviews.getValue(rid).interval)
        assertEquals(rm.getString("expected_day"), mergedReview.reviews.getValue(rid).day)
    }
}

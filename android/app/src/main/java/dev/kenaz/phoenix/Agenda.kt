package dev.kenaz.phoenix

import java.security.SecureRandom
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONArray
import org.json.JSONObject

internal const val LIMIT = 2_000_000
internal const val MAX_FOCUS_SESSIONS = 2_000
internal const val MAX_PROFILES = 24
internal val tokenPattern = Regex("[0-9a-f]{32}")
internal val profileIdPattern = Regex("[a-z0-9_-]{1,48}")
internal val courseCodePattern = Regex("[A-Z0-9_-]{1,16}")
internal val validAreas = setOf("", "academic", "career", "health", "life")
private fun token() = UUID.randomUUID().toString().replace("-", "")
internal val hm: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm", java.util.Locale.ROOT)

private fun isValidIsoDate(d: String): Boolean =
    d.length == 10 && d in "2000-01-01".."2099-12-31" &&
        runCatching { LocalDate.parse(d).toString() == d }.getOrDefault(false)

internal data class Entry(
    val title: String, val date: String, val time: String,
    val id: String = token(), val done: Boolean = false, val rev: Long = 1,
    val stamp: String = token(), val kind: String = "", val subject: String = "",
    val minutes: Int = 45, val deleted: Boolean = false, val seriesId: String = ""
) {
    init {
        require(minutes in 1..720)
        require(kind in listOf("", "class", "deadline", "assignment", "lab", "submission", "exam", "holiday", "predicted", "confirmed", "academic") && (kind.isEmpty() || subject.isNotBlank()))
        require(subject.length <= 32 && subject.none { it.isISOControl() })
        require(title.isNotBlank() && title.length <= 80 && title.none { it.isISOControl() })
        require(isValidIsoDate(date))
        require(time.length == 5 && LocalTime.parse(time).format(hm) == time)
        require(tokenPattern.matches(id) && tokenPattern.matches(stamp) && rev in 1..1_000_000_000L)
        require(seriesId.isEmpty() || tokenPattern.matches(seriesId))
    }
    val label: String get() = when (kind) {
        "class" -> "Class · $subject · $title"
        "deadline" -> "Due · $subject · $title"
        else -> title
    }
    fun toggle() = copy(done = !done, rev = rev + 1, stamp = token())
    fun markDeleted() = copy(deleted = true, rev = rev + 1, stamp = token())
    fun json(): JSONObject = JSONObject().put("title", title).put("date", date).put("time", time)
        .put("id", id).put("done", done).put("rev", rev).put("stamp", stamp).put("kind", kind)
        .put("subject", subject).put("minutes", minutes).apply {
            if (deleted) put("deleted", true)
            if (seriesId.isNotEmpty()) put("series_id", seriesId)
        }
}

internal data class FocusSession(
    val id: String = token(),
    val date: String,
    val minutes: Int,
    val subject: String = "",
    val entryId: String = "",
    val area: String = ""
) {
    init {
        require(tokenPattern.matches(id))
        require(isValidIsoDate(date))
        require(minutes in 1..720)
        require(subject.length <= 32 && subject.none { it.isISOControl() })
        require(entryId.isEmpty() || tokenPattern.matches(entryId))
        require(area in validAreas)
    }
    fun json(): JSONObject = JSONObject()
        .put("id", id)
        .put("date", date)
        .put("minutes", minutes)
        .apply {
            if (subject.isNotEmpty()) put("subject", subject)
            if (entryId.isNotEmpty()) put("entry_id", entryId)
            if (area.isNotEmpty()) put("area", area)
        }
}

internal data class CourseDef(
    val code: String,
    val name: String,
    val shortName: String = "",
    val credits: Int,
    val ciaMax: Int,
    val symbol: String = ""
) {
    init {
        require(courseCodePattern.matches(code))
        require(name.isNotBlank() && name.length <= 96 && name.none { it.isISOControl() })
        require(shortName.length <= 40 && shortName.none { it.isISOControl() })
        require(credits in 0..20)
        require(ciaMax in 0..100)
        require(symbol.length <= 4 && symbol.none { it.isISOControl() })
    }
    fun json(): JSONObject = JSONObject()
        .put("code", code)
        .put("name", name)
        .put("short_name", shortName)
        .put("credits", credits)
        .put("cia_max", ciaMax)
        .put("symbol", symbol)
}

internal data class AcademicProfile(
    val id: String,
    val name: String,
    val attendanceTarget: Int = 75,
    val esePassPercent: Int = 40,
    val overallPassPercent: Int = 50,
    val courses: List<CourseDef>,
    val rev: Long = 1,
    val stamp: String = token()
) {
    init {
        require(profileIdPattern.matches(id))
        require(name.isNotBlank() && name.length <= 64 && name.none { it.isISOControl() })
        require(attendanceTarget in 1..100)
        require(esePassPercent in 0..100)
        require(overallPassPercent in 0..100)
        require(courses.size in 1..20)
        require(courses.map { it.code }.toSet().size == courses.size)
        require(rev in 1..1_000_000_000L && tokenPattern.matches(stamp))
    }
    fun json(): JSONObject = JSONObject()
        .put("id", id)
        .put("name", name)
        .put("attendance_target", attendanceTarget)
        .put("ese_pass_percent", esePassPercent)
        .put("overall_pass_percent", overallPassPercent)
        .put("courses", JSONArray().also { arr -> courses.forEach { arr.put(it.json()) } })
        .put("rev", rev)
        .put("stamp", stamp)
}

internal fun aisatS2Profile() = AcademicProfile(
    id = "aisat-cse-2026-s2",
    name = "AISAT CSE 2026 · S2",
    attendanceTarget = 75,
    esePassPercent = 40,
    overallPassPercent = 50,
    courses = listOf(
        CourseDef("A205MAT01", "Mathematics for Information Science-2", "Mathematics II", 3, 40, "∫"),
        CourseDef("A205PHT02", "Physics for Information Science", "Physics", 4, 40, "λ"),
        CourseDef("A205EST03", "Foundations of Computing: From Hardware Essentials to Web Design", "Foundations of Computing", 3, 40, "⌘"),
        CourseDef("A205EST04", "Programming in C", "Programming in C", 4, 40, "{ }"),
        CourseDef("A205PCT05", "Discrete Mathematics", "Discrete Mathematics", 4, 40, "∩"),
        CourseDef("A205EST06", "Engineering Entrepreneurship & IPR", "Entrepreneurship & IPR", 3, 60, "↗"),
        CourseDef("A205HWT07", "Health and Wellness", "Health and Wellness", 0, 50, "♡"),
        CourseDef("A205ESL08", "IT Workshop", "IT Workshop", 1, 50, "⌁")
    ),
    rev = 1,
    stamp = "00000000000000000000000000000001"
)

internal fun mergedFocusStats(
    legacyDays: Map<String, Int>,
    legacyMinutes: Map<String, Int>,
    sessions: List<FocusSession>
): Pair<Map<String, Int>, Map<String, Int>> {
    val syncedDays = mutableMapOf<String, Int>()
    val syncedMins = mutableMapOf<String, Int>()
    for (s in sessions) {
        syncedDays[s.date] = (syncedDays[s.date] ?: 0) + 1
        syncedMins[s.date] = (syncedMins[s.date] ?: 0) + s.minutes
    }
    val outDays = legacyDays.toMutableMap()
    for ((day, count) in syncedDays) {
        outDays[day] = maxOf(outDays[day] ?: 0, count)
    }
    val outMins = legacyMinutes.toMutableMap()
    for ((day, mins) in syncedMins) {
        outMins[day] = maxOf(outMins[day] ?: 0, mins)
    }
    return outDays to outMins
}

internal data class Agenda(
    val entries: List<Entry> = emptyList(),
    val reviews: Map<String, Review> = emptyMap(),
    val focusSessions: List<FocusSession> = emptyList(),
    val profiles: List<AcademicProfile> = emptyList(),
    val activeProfile: String = "",
    val activeProfileRev: Long = 0,
    val activeProfileStamp: String = ""
) {
    fun active(): List<Entry> = entries.filterNot { it.deleted }

    fun activeProfileOrDefault(): AcademicProfile {
        if (activeProfile.isNotEmpty()) {
            profiles.firstOrNull { it.id == activeProfile }?.let { return it }
        }
        return profiles.firstOrNull() ?: aisatS2Profile()
    }

    fun schedule(row: Entry, weeks: Int): Agenda {
        require(weeks in 1..24 && (row.kind == "class" || weeks == 1))
        val start = LocalDate.parse(row.date)
        val series = if (row.kind == "class") token() else ""
        val batch = List(weeks) { i ->
            row.copy(
                date = start.plusWeeks(i.toLong()).toString(),
                id = token(),
                stamp = token(),
                deleted = false,
                seriesId = series
            )
        }.filterNot { new ->
            new.kind.isNotEmpty() && entries.any { old ->
                !old.deleted && old.kind == new.kind && old.subject == new.subject &&
                    old.title == new.title && old.date == new.date && old.time == new.time
            }
        }
        return merge(Agenda(batch))
    }

    fun cancelSeriesFrom(seriesId: String, fromDate: String): Agenda {
        require(tokenPattern.matches(seriesId) && isValidIsoDate(fromDate))
        val tombstones = entries.filter { !it.deleted && it.seriesId == seriesId && it.date >= fromDate }
            .map { it.markDeleted() }
        return if (tombstones.isEmpty()) this else merge(Agenda(tombstones))
    }

    fun updateSeriesFrom(
        seriesId: String,
        fromDate: String,
        title: String,
        subject: String,
        time: String,
        minutes: Int
    ): Agenda {
        require(tokenPattern.matches(seriesId) && isValidIsoDate(fromDate))
        val updated = entries.filter { !it.deleted && it.seriesId == seriesId && it.date >= fromDate }
            .map {
                it.copy(
                    title = title.trim(),
                    subject = subject.trim(),
                    time = time,
                    minutes = minutes,
                    rev = it.rev + 1,
                    stamp = token()
                )
            }
        return if (updated.isEmpty()) this else merge(Agenda(updated))
    }

    fun recordFocusSession(
        date: String,
        minutes: Int,
        subject: String = "",
        entryId: String = "",
        area: String = ""
    ): Agenda {
        val session = FocusSession(
            date = date,
            minutes = minutes.coerceIn(1, 720),
            subject = subject.trim(),
            entryId = entryId,
            area = area
        )
        return merge(Agenda(focusSessions = listOf(session)))
    }

    fun merge(other: Agenda): Agenda {
        val rows = entries.associateBy { it.id }.toMutableMap()
        for (e in other.entries) {
            val old = rows[e.id]
            if (old == null || e.rev > old.rev || (old.rev == e.rev && e.stamp > old.stamp)) rows[e.id] = e
        }
        require(rows.size <= 2000)

        val history = reviews.toMutableMap()
        for ((id, incoming) in other.reviews) {
            require(tokenPattern.matches(id) || Regex("[a-z][0-9]{2}").matches(id))
            val current = history[id]
            if (current == null || compareValuesBy(incoming, current, Review::rev, Review::day, Review::stamp) > 0) {
                history[id] = incoming
            }
        }
        require(history.size <= 2200)

        require(other.focusSessions.size <= MAX_FOCUS_SESSIONS)
        val sessionsMap = focusSessions.associateBy { it.id }.toMutableMap()
        for (s in other.focusSessions) {
            if (s.id !in sessionsMap) sessionsMap[s.id] = s
        }
        val mergedSessions = sessionsMap.values
            .sortedWith(compareBy({ it.date }, { it.id }))
            .let { if (it.size > MAX_FOCUS_SESSIONS) it.drop(it.size - MAX_FOCUS_SESSIONS) else it }

        require(other.profiles.size <= MAX_PROFILES)
        val profilesMap = profiles.associateBy { it.id }.toMutableMap()
        for (p in other.profiles) {
            val old = profilesMap[p.id]
            if (old == null || p.rev > old.rev || (old.rev == p.rev && p.stamp > old.stamp)) {
                profilesMap[p.id] = p
            }
        }
        require(profilesMap.size <= MAX_PROFILES)

        var nextActiveProfile = activeProfile
        var nextActiveRev = activeProfileRev
        var nextActiveStamp = activeProfileStamp
        if (other.activeProfileRev > 0) {
            require(profileIdPattern.matches(other.activeProfile))
            require(tokenPattern.matches(other.activeProfileStamp))
            require(other.activeProfileRev <= 1_000_000_000L)
            if (other.activeProfileRev > nextActiveRev ||
                (other.activeProfileRev == nextActiveRev && other.activeProfileStamp > nextActiveStamp)
            ) {
                nextActiveProfile = other.activeProfile
                nextActiveRev = other.activeProfileRev
                nextActiveStamp = other.activeProfileStamp
            }
        }

        return Agenda(
            entries = rows.values.sortedWith(compareBy({ it.date }, { it.time }, { it.id })),
            reviews = history,
            focusSessions = mergedSessions,
            profiles = profilesMap.values.sortedBy { it.id },
            activeProfile = nextActiveProfile,
            activeProfileRev = nextActiveRev,
            activeProfileStamp = nextActiveStamp
        )
    }

    fun json(): JSONObject = JSONObject()
        .put("entries", JSONArray().also { a -> entries.forEach { a.put(it.json()) } })
        .put("reviews", JSONObject().also { obj ->
            reviews.forEach { (id, r) -> obj.put(id, r.json()) }
        })
        .apply {
            if (focusSessions.isNotEmpty()) {
                put("focus_sessions", JSONArray().also { a -> focusSessions.forEach { a.put(it.json()) } })
            }
            if (profiles.isNotEmpty()) {
                put("profiles", JSONArray().also { a -> profiles.forEach { a.put(it.json()) } })
            }
            if (activeProfileRev > 0) {
                put("active_profile", activeProfile)
                put("active_profile_rev", activeProfileRev)
                put("active_profile_stamp", activeProfileStamp)
            }
        }

    fun seal(key: String, aad: ByteArray = "PhoenixStudy/1".toByteArray()): ByteArray {
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val bytes = nonce + cipher(Cipher.ENCRYPT_MODE, key, nonce, aad).doFinal(json().toString().toByteArray())
        require(bytes.size <= LIMIT)
        return bytes
    }

    companion object {
        fun parseEntry(e: JSONObject): Entry = Entry(
            title = e.getString("title"),
            date = e.getString("date"),
            time = e.getString("time"),
            id = e.getString("id"),
            done = e.getBoolean("done"),
            rev = e.getLong("rev"),
            stamp = e.getString("stamp"),
            kind = e.optString("kind", ""),
            subject = e.optString("subject", ""),
            minutes = e.optInt("minutes", 45),
            deleted = e.optBoolean("deleted", false),
            seriesId = e.optString("series_id", "")
        )

        fun parseFocusSession(s: JSONObject): FocusSession = FocusSession(
            id = s.getString("id"),
            date = s.getString("date"),
            minutes = s.getInt("minutes"),
            subject = s.optString("subject", ""),
            entryId = s.optString("entry_id", ""),
            area = s.optString("area", "")
        )

        fun parseProfile(p: JSONObject): AcademicProfile {
            val coursesArr = p.getJSONArray("courses")
            val courses = List(coursesArr.length()) { i ->
                val c = coursesArr.getJSONObject(i)
                CourseDef(
                    code = c.getString("code"),
                    name = c.getString("name"),
                    shortName = c.optString("short_name", ""),
                    credits = c.getInt("credits"),
                    ciaMax = c.getInt("cia_max"),
                    symbol = c.optString("symbol", "")
                )
            }
            return AcademicProfile(
                id = p.getString("id"),
                name = p.getString("name"),
                attendanceTarget = p.optInt("attendance_target", 75),
                esePassPercent = p.optInt("ese_pass_percent", 40),
                overallPassPercent = p.optInt("overall_pass_percent", 50),
                courses = courses,
                rev = p.getLong("rev"),
                stamp = p.getString("stamp")
            )
        }

        fun parse(data: JSONObject): Agenda {
            val a = data.getJSONArray("entries")
            require(a.length() <= 2000)
            val records = if (data.has("reviews")) data.getJSONObject("reviews") else JSONObject()
            require(records.length() <= 2200)
            val history = records.keys().asSequence().associateWith { id ->
                val r = records.getJSONObject(id)
                Review(r.getString("day"), r.getInt("interval"), r.getLong("rev"), r.getString("stamp"))
            }
            val sessionsArr = data.optJSONArray("focus_sessions")
            val sessions = if (sessionsArr == null) emptyList() else {
                require(sessionsArr.length() <= MAX_FOCUS_SESSIONS)
                List(sessionsArr.length()) { i -> parseFocusSession(sessionsArr.getJSONObject(i)) }
            }
            val profilesArr = data.optJSONArray("profiles")
            val profiles = if (profilesArr == null) emptyList() else {
                require(profilesArr.length() <= MAX_PROFILES)
                List(profilesArr.length()) { i -> parseProfile(profilesArr.getJSONObject(i)) }
            }
            val activeRev = data.optLong("active_profile_rev", 0L)
            return Agenda().merge(
                Agenda(
                    entries = List(a.length()) { i -> parseEntry(a.getJSONObject(i)) },
                    reviews = history,
                    focusSessions = sessions,
                    profiles = profiles,
                    activeProfile = if (activeRev > 0) data.optString("active_profile", "") else "",
                    activeProfileRev = activeRev,
                    activeProfileStamp = if (activeRev > 0) data.optString("active_profile_stamp", "") else ""
                )
            )
        }

        internal fun cipher(mode: Int, key: String, nonce: ByteArray, aad: ByteArray): Cipher {
            require(tokenPattern.matches(key))
            val raw = key.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
            return Cipher.getInstance("AES/GCM/NoPadding").apply {
                init(mode, SecretKeySpec(raw, "AES"), GCMParameterSpec(128, nonce))
                updateAAD(aad)
            }
        }

        fun open(data: ByteArray, key: String, aad: ByteArray = "PhoenixStudy/1".toByteArray()): Agenda =
            parse(decode(data, key, aad))

        fun decode(data: ByteArray, key: String, aad: ByteArray): JSONObject {
            require(data.size in 28..LIMIT)
            val plain = cipher(Cipher.DECRYPT_MODE, key, data.copyOf(12), aad).doFinal(data, 12, data.size - 12)
            return JSONObject(plain.decodeToString())
        }
    }
}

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
internal val tokenPattern = Regex("[0-9a-f]{32}")
private fun token() = UUID.randomUUID().toString().replace("-", "")
internal val hm: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm", java.util.Locale.ROOT)

internal data class Entry(
    val title: String, val date: String, val time: String,
    val id: String = token(), val done: Boolean = false, val rev: Long = 1,
    val stamp: String = token(), val kind: String = "", val subject: String = "",
    val minutes: Int = 45
) {
    init {
        require(minutes in 1..720)
        require(kind in listOf("", "class", "deadline", "assignment", "lab", "submission", "exam", "holiday", "predicted", "confirmed", "academic") && (kind.isEmpty() || subject.isNotBlank()))
        require(subject.length <= 32 && subject.none { it.isISOControl() })
        require(title.isNotBlank() && title.length <= 80 && title.none { it.isISOControl() })
        require(LocalDate.parse(date).let { it.year in 2000..2099 && it.toString() == date })
        require(LocalTime.parse(time).format(hm) == time)
        require(tokenPattern.matches(id) && tokenPattern.matches(stamp) && rev in 1..1_000_000_000L)
    }
    val label: String get() = when (kind) {
        "class" -> "Class · $subject · $title"
        "deadline" -> "Due · $subject · $title"
        else -> title
    }
    fun toggle() = copy(done = !done, rev = rev + 1, stamp = token())
    fun json(): JSONObject = JSONObject().put("title", title).put("date", date).put("time", time)
        .put("id", id).put("done", done).put("rev", rev).put("stamp", stamp).put("kind", kind).put("subject", subject).put("minutes", minutes)
}

internal data class Agenda(val entries: List<Entry> = emptyList()) {
    fun schedule(row: Entry, weeks: Int): Agenda {
        require(weeks in 1..24 && (row.kind == "class" || weeks == 1))
        val start = LocalDate.parse(row.date)
        val batch = List(weeks) { i ->
            row.copy(date = start.plusWeeks(i.toLong()).toString(), id = token(), stamp = token())
        }.filterNot { new ->
            new.kind.isNotEmpty() && entries.any { old ->
                old.kind == new.kind && old.subject == new.subject && old.title == new.title &&
                    old.date == new.date && old.time == new.time
            }
        }
        return merge(Agenda(batch))
    }
    fun merge(other: Agenda): Agenda {
        val rows = entries.associateBy { it.id }.toMutableMap()
        for (e in other.entries) {
            val old = rows[e.id]
            if (old == null || e.rev > old.rev || (old.rev == e.rev && e.stamp > old.stamp)) rows[e.id] = e
        }
        require(rows.size <= 2000)
        return Agenda(rows.values.sortedWith(compareBy({ it.date }, { it.time }, { it.id })))
    }
    fun json(): JSONObject = JSONObject().put("entries", JSONArray().also { a -> entries.forEach { a.put(it.json()) } })
    fun seal(key: String, aad: ByteArray = "PhoenixStudy/1".toByteArray()): ByteArray {
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val bytes = nonce + cipher(Cipher.ENCRYPT_MODE, key, nonce, aad).doFinal(json().toString().toByteArray())
        require(bytes.size <= LIMIT)
        return bytes
    }
    companion object {
        fun parse(data: JSONObject): Agenda {
            val a = data.getJSONArray("entries")
            require(a.length() <= 2000)
            return Agenda().merge(Agenda(List(a.length()) { i ->
                val e = a.getJSONObject(i)
                Entry(e.getString("title"), e.getString("date"), e.getString("time"),
                    e.getString("id"), e.getBoolean("done"), e.getLong("rev"), e.getString("stamp"),
                    e.optString("kind", ""), e.optString("subject", ""), e.optInt("minutes",45))
            }))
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
            parse(decode(data,key,aad))

        fun decode(data:ByteArray,key:String,aad:ByteArray):JSONObject {
            require(data.size in 28..LIMIT)
            val plain = cipher(Cipher.DECRYPT_MODE, key, data.copyOf(12), aad).doFinal(data, 12, data.size - 12)
            return JSONObject(plain.decodeToString())
        }
    }
}

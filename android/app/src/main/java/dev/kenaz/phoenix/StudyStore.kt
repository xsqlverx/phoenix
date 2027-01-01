package dev.kenaz.phoenix

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.KeyStore
import java.time.LocalDate
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

internal const val MAX_DAILY_BACKUPS = 7
internal const val MAX_PRE_RESTORE_BACKUPS = 5

internal fun writeEncryptedSnapshot(target: File, bytes: ByteArray) {
    target.parentFile?.mkdirs()
    val temp = File(target.parentFile, "${target.name}.tmp")
    temp.outputStream().use { out ->
        out.write(bytes)
        out.fd.sync()
    }
    if (!temp.renameTo(target)) {
        temp.delete()
        error("Could not finalize backup snapshot")
    }
}

internal fun pruneRollingBackups(dir: File, prefix: String, suffix: String, keep: Int) {
    val matching = dir.listFiles { f ->
        f.isFile && f.name.startsWith(prefix) && f.name.endsWith(suffix)
    }?.sortedBy { it.name } ?: return
    if (matching.size > keep) {
        matching.take(matching.size - keep).forEach { it.delete() }
    }
}

internal data class Study(
    val agenda: Agenda = Agenda(),
    val code: String = "",
    val motion: Boolean = true,
    val page: Int = 0,
    val host: String = "",
    val lastSync: Long = 0,
    val focusDays: Map<String, Int> = emptyMap(),
    val focusMinutes: Map<String, Int> = emptyMap(),
    val pinOnLockIn: Boolean = false,
    val dndOnLockIn: Boolean = false
) {
    fun recordFocus(
        day: LocalDate,
        minutes: Int,
        subject: String = "",
        entryId: String = "",
        area: String = "academic"
    ): Study {
        return copy(
            agenda = agenda.recordFocusSession(
                date = day.toString(),
                minutes = minutes.coerceIn(1, 720),
                subject = subject,
                entryId = entryId,
                area = area
            )
        )
    }

    fun focusStats(): Pair<Map<String, Int>, Map<String, Int>> =
        mergedFocusStats(focusDays, focusMinutes, agenda.focusSessions)
}

internal class StudyStore(context: Context) {
    private val file = AtomicFile(File(context.noBackupFilesDir, "study-v1"))
    private val backupsDir = File(context.noBackupFilesDir, "backups")
    private val key: SecretKey by lazy {
        val alias = "PhoenixStudyLocal"
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey) ?:
            KeyGenerator.getInstance("AES", "AndroidKeyStore").run {
                init(KeyGenParameterSpec.Builder(alias,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
                generateKey()
            }
    }

    private fun readIntMap(raw: JSONObject?): Map<String, Int> {
        if (raw == null) return emptyMap()
        val out = linkedMapOf<String, Int>()
        val keys = raw.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            val v = raw.optInt(k, 0)
            if (v > 0 && runCatching { LocalDate.parse(k) }.isSuccess) out[k] = v
        }
        return out
    }

    private fun hasExistingData(): Boolean =
        file.baseFile.exists() || File(file.baseFile.path + ".bak").exists()

    private fun saveDailySnapshot(bytes: ByteArray, day: LocalDate = LocalDate.now()) {
        runCatching {
            writeEncryptedSnapshot(File(backupsDir, "daily-$day.bin"), bytes)
            pruneRollingBackups(backupsDir, "daily-", ".bin", MAX_DAILY_BACKUPS)
        }
    }

    fun snapshotBeforeRestore() {
        if (!hasExistingData()) return
        val bytes = file.readFully()
        writeEncryptedSnapshot(File(backupsDir, "pre-restore-${System.currentTimeMillis()}.bin"), bytes)
        pruneRollingBackups(backupsDir, "pre-restore-", ".bin", MAX_PRE_RESTORE_BACKUPS)
    }

    fun read(): Study {
        if (!hasExistingData()) return Study()
        val bytes = file.readFully()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes.copyOf(12)))
        val json = JSONObject(cipher.doFinal(bytes, 12, bytes.size - 12).decodeToString())
        val study = Study(
            agenda = Agenda.parse(json),
            code = json.getString("code"),
            motion = json.getBoolean("motion"),
            page = json.getInt("page").coerceIn(0, 3),
            host = json.optString("host", ""),
            lastSync = json.optLong("lastSync", 0),
            focusDays = readIntMap(json.optJSONObject("focusDays")),
            focusMinutes = readIntMap(json.optJSONObject("focusMinutes")),
            pinOnLockIn = json.optBoolean("pinOnLockIn", false),
            dndOnLockIn = json.optBoolean("dndOnLockIn", false)
        )
        val hasDaily = backupsDir.listFiles { f ->
            f.isFile && f.name.startsWith("daily-") && f.name.endsWith(".bin")
        }?.isNotEmpty() == true
        if (!hasDaily) {
            runCatching {
                val preUpgrade = File(backupsDir, "pre-upgrade.bin")
                if (!preUpgrade.exists()) writeEncryptedSnapshot(preUpgrade, bytes)
            }
            saveDailySnapshot(bytes)
        }
        return study
    }

    fun save(data: Study) {
        val daysJson = JSONObject().apply { data.focusDays.forEach { (k, v) -> put(k, v) } }
        val minsJson = JSONObject().apply { data.focusMinutes.forEach { (k, v) -> put(k, v) } }
        val plain = data.agenda.json()
            .put("code", data.code)
            .put("motion", data.motion)
            .put("host", data.host)
            .put("lastSync", data.lastSync)
            .put("page", data.page)
            .put("focusDays", daysJson)
            .put("focusMinutes", minsJson)
            .put("pinOnLockIn", data.pinOnLockIn)
            .put("dndOnLockIn", data.dndOnLockIn)
            .toString()
            .toByteArray()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val bytes = cipher.iv + cipher.doFinal(plain)
        val stream = file.startWrite()
        try {
            stream.write(bytes)
            file.finishWrite(stream)
        } catch (e: Exception) {
            file.failWrite(stream)
            throw e
        }
        saveDailySnapshot(bytes)
    }
}

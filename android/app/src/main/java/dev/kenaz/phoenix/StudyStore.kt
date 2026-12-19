package dev.kenaz.phoenix

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

internal data class Study(val agenda: Agenda = Agenda(), val code: String = "",
    val motion: Boolean = true, val page: Int = 0, val host: String = "", val lastSync: Long = 0)

internal class StudyStore(context: Context) {
    private val file = AtomicFile(File(context.noBackupFilesDir, "study-v1"))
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
    fun read(): Study {
        if (!file.baseFile.exists() && !File(file.baseFile.path + ".bak").exists()) return Study()
        val bytes = file.readFully()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes.copyOf(12)))
        val json = JSONObject(cipher.doFinal(bytes, 12, bytes.size - 12).decodeToString())
        return Study(Agenda.parse(json), json.getString("code"), json.getBoolean("motion"),
            json.getInt("page").coerceIn(0, 3), json.optString("host", ""), json.optLong("lastSync", 0))
    }
    fun save(data: Study) {
        val plain = data.agenda.json().put("code", data.code).put("motion", data.motion)
            .put("host", data.host).put("lastSync", data.lastSync).put("page", data.page).toString().toByteArray()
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
    }
}

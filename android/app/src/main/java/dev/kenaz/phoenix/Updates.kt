package dev.kenaz.phoenix

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import java.io.File
import java.net.URL
import java.security.MessageDigest
import javax.net.ssl.HttpsURLConnection
import kotlinx.coroutines.*
import org.json.JSONObject

private data class Release(val version: String, val digest: String) {
    val url get() = "https://github.com/xsqlverx/phoenix/releases/download/v$version/Phoenix-$version.apk"
}

private fun fetch(url: String, consume: (java.io.InputStream) -> Unit) {
    val conn = URL(url).openConnection() as HttpsURLConnection
    try {
        conn.connectTimeout = 12000
        conn.readTimeout = 30000
        conn.setRequestProperty("User-Agent", "Phoenix-Android")
        check(conn.responseCode == 200)
        conn.inputStream.use(consume)
    } finally {
        conn.disconnect()
    }
}

internal fun isNewerVersion(candidate: String, current: String): Boolean {
    if (!candidate.matches(Regex("[0-9]+[.][0-9]+[.][0-9]+"))) return false
    val nextParts = candidate.split('.').map(String::toInt)
    val currParts = current.split('.').map(String::toInt)
    val delta = nextParts.zip(currParts).firstOrNull { p -> p.first != p.second }
    return delta != null && delta.first > delta.second
}

private fun discover(): Release? {
    var release: Release? = null
    fetch("https://api.github.com/repos/xsqlverx/phoenix/releases/latest") {
        val json = JSONObject(it.bufferedReader().readText())
        val version = json.getString("tag_name").removePrefix("v")
        require(version.matches(Regex("[0-9]+[.][0-9]+[.][0-9]+")))
        if (!isNewerVersion(version, BuildConfig.VERSION_NAME)) return@fetch
        val assets = json.getJSONArray("assets")
        val asset = (0 until assets.length()).map { n -> assets.getJSONObject(n) }
            .single { a -> a.getString("name") == "Phoenix-$version.apk" }
        release = Release(version, asset.getString("digest"))
    }
    return release
}

@Suppress("DEPRECATION")
private fun download(c: Context, r: Release): Uri = synchronized(Release::class.java) {
    val dir = File(c.cacheDir, "updates").apply { mkdirs() }
    val tmp = File(dir, "partial.apk")
    val target = File(dir, "release.apk")
    try {
        val hash = MessageDigest.getInstance("SHA-256")
        fetch(r.url) { input ->
            tmp.outputStream().use { out ->
                val buf = ByteArray(65536)
                var size = 0L
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    size += n
                    require(size <= 150_000_000)
                    hash.update(buf, 0, n)
                    out.write(buf, 0, n)
                }
            }
        }
        require("sha256:" + hash.digest().joinToString("") { "%02x".format(it) } == r.digest)
        val pm = c.packageManager
        val apk = checkNotNull(pm.getPackageArchiveInfo(tmp.path, PackageManager.GET_SIGNATURES))
        val self = pm.getPackageInfo(c.packageName, PackageManager.GET_SIGNATURES)
        require(apk.packageName == c.packageName && apk.versionName == r.version && apk.versionCode > self.versionCode)
        require(checkNotNull(apk.signatures).single() == checkNotNull(self.signatures).single())
        check(tmp.renameTo(target))
        FileProvider.getUriForFile(c, c.packageName + ".updates", target)
    } finally {
        tmp.delete()
    }
}

@Composable
internal fun UpdatePanel(manual: Boolean) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val prefs = c.getSharedPreferences("updates", 0)
    var release by remember {
        val version = prefs.getString("available", null)
        val cached = if (version != null && prefs.getInt("installed", 0) == BuildConfig.VERSION_CODE) {
            Release(version, prefs.getString("digest", "").orEmpty())
        } else null
        mutableStateOf(cached)
    }
    var status by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    fun checkRelease() {
        busy = true
        status = "Checking…"
        scope.launch {
            try {
                release = withContext(Dispatchers.IO) { discover() }
                prefs.edit().putString("available", release?.version).putString("digest", release?.digest)
                    .putInt("installed", BuildConfig.VERSION_CODE).putLong("last", System.currentTimeMillis()).apply()
                status = if (release == null) "Up to date" else ""
            } catch (_: Exception) {
                status = "Couldn’t check for updates"
            } finally {
                busy = false
            }
        }
    }

    if (!manual) LaunchedEffect(Unit) {
        val time = System.currentTimeMillis()
        if (time - prefs.getLong("last", 0) > 21600000) checkRelease()
    }

    val r = release
    if (manual && r == null) {
        TextButton({ checkRelease() }, enabled = !busy) {
            Text(
                "Phoenix ${BuildConfig.VERSION_NAME} · Check updates",
                color = PhoenixPalette.Sky
            )
        }
    }
    if (r != null) {
        Row(
            Modifier
                .fillMaxWidth()
                .clip(PhoenixPalette.InnerShape)
                .background(Color(0x1F3DA4FF))
                .border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.InnerShape)
                .clickable(enabled = !busy) {
                    busy = true
                    scope.launch {
                        try {
                            if (!c.packageManager.canRequestPackageInstalls()) {
                                status = "Allow Phoenix, then tap Update again."
                                c.startActivity(
                                    Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + c.packageName))
                                )
                            } else {
                                status = "Downloading and verifying…"
                                val uri = withContext(Dispatchers.IO) { download(c, r) }
                                ensureActive()
                                c.startActivity(
                                    Intent(Intent.ACTION_VIEW)
                                        .setDataAndType(uri, "application/vnd.android.package-archive")
                                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                )
                                status = ""
                            }
                        } catch (_: Exception) {
                            status = "Update failed. Try again later."
                        } finally {
                            busy = false
                        }
                    }
                }
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    "UPDATE AVAILABLE · ${r.version}",
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    color = PhoenixPalette.Sky
                )
                Text(
                    if (status.isNotEmpty()) status else "Tap to download verified release",
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    color = PhoenixPalette.TextPrimary
                )
            }
            Text("Install →", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = PhoenixPalette.AmberCream)
        }
    }
    if (manual && r == null && status.isNotEmpty()) {
        Text(status, fontSize = 12.sp, color = PhoenixPalette.TextSecondary)
    }
}

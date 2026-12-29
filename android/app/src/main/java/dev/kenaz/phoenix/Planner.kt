package dev.kenaz.phoenix

import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.provider.Settings
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.repeatOnLifecycle
import java.io.ByteArrayOutputStream
import java.time.LocalDate
import java.time.LocalDateTime
import java.util.Locale
import kotlinx.coroutines.*

internal typealias EditorCommit = (String?, (Study) -> Study) -> Unit
internal typealias Commit = (String, (Study) -> Study) -> Unit
private fun Context.notice(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

@Composable
internal fun StudyApp(openTab: String? = null, onConsumedTab: () -> Unit = {}) {
    val context = LocalContext.current.applicationContext
    val owner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    val study by Link.current.collectAsState()
    var failed by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var clock by remember { mutableStateOf(LocalDateTime.now()) }
    LaunchedEffect(owner) {
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            try { Link.load(context) } catch (_: Exception) { failed = true; return@repeatOnLifecycle }
            launch {
                while (isActive) {
                    clock = LocalDateTime.now()
                    delay(60_000L - System.currentTimeMillis() % 60_000L)
                }
            }
            while (isActive) {
                if (Link.current.value?.host?.isNotEmpty() == true) Link.sync(context)
                delay(30_000)
            }
        }
    }
    val data = study
    if (data == null) {
        if (failed) {
            Text(
                "Could not unlock the saved planner. Your file was left intact.",
                Modifier.safeDrawingPadding().padding(32.dp),
                color = PhoenixPalette.TextPrimary
            )
        }
        return
    }
    fun persist(message: String, suggestionId: String?, backupBefore: Boolean = false, transform: (Study) -> Study) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                Link.update(context, backupBefore = backupBefore, edit = transform)
                suggestionId?.let { context.reviewed(it) }
                if (message.isNotBlank()) context.notice(message)
            } catch (_: Exception) {
                context.notice("Could not save. Check the entry, file or code. Your plan is unchanged.")
                return@launch
            } finally {
                busy = false
            }
            if (Link.current.value?.host?.isNotEmpty() == true) Link.sync(context)
        }
    }
    Phoenix(
        data = data,
        now = clock,
        busy = busy,
        openTab = openTab,
        onConsumedTab = onConsumedTab,
        commit = { message, transform -> persist(message, null, false, transform) },
        restoreCommit = { message, transform -> persist(message, null, true, transform) },
        editorCommit = { id, transform -> persist("Saved locally", id, false, transform) }
    )
}

@Composable
internal fun DevicesPanel(
    data: Study,
    busy: Boolean,
    close: () -> Unit,
    commit: Commit,
    restoreCommit: Commit = commit
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val nm = remember { context.getSystemService(NotificationManager::class.java) }
    var dndAccess by remember { mutableStateOf(nm?.isNotificationPolicyAccessGranted == true) }
    LifecycleResumeEffect(Unit) {
        dndAccess = nm?.isNotificationPolicyAccessGranted == true
        onPauseOrDispose {}
    }

    var host by remember { mutableStateOf(data.host) }
    var code by remember { mutableStateOf("") }
    var exporting by remember { mutableStateOf(false) }
    val status by Link.status.collectAsState()

    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) scope.launch {
            exporting = true
            try {
                withContext(Dispatchers.IO) {
                    val bytes = data.agenda.seal(data.code)
                    checkNotNull(context.contentResolver.openOutputStream(uri, "wt")).use { it.write(bytes) }
                }
                context.notice("Encrypted agenda exported.")
            } catch (_: Exception) {
                context.notice("Could not export the file.")
            } finally {
                exporting = false
            }
        }
    }
    val receive = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val pair = code.ifEmpty { data.code }
            restoreCommit("Authenticated and merged. Reimporting the same file is safe.") { old ->
                val bytes = checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
                    val out = ByteArrayOutputStream()
                    val buf = ByteArray(8192)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        require(out.size() + n <= LIMIT)
                        out.write(buf, 0, n)
                    }
                    out.toByteArray()
                }
                old.copy(
                    agenda = old.agenda.merge(Agenda.open(bytes, pair)),
                    code = pair,
                    host = if (old.code == pair) old.host else ""
                )
            }
            code = ""
        }
    }

    val enabled = !busy && !exporting && status != "Syncing…"
    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = PhoenixPalette.Sky,
        unfocusedBorderColor = PhoenixPalette.Line,
        focusedLabelColor = PhoenixPalette.Sky,
        unfocusedLabelColor = PhoenixPalette.TextMuted,
        focusedTextColor = PhoenixPalette.TextPrimary,
        unfocusedTextColor = PhoenixPalette.TextPrimary
    )
    val switchColors = SwitchDefaults.colors(
        checkedThumbColor = Color.White,
        checkedTrackColor = PhoenixPalette.SkyDeep,
        uncheckedThumbColor = PhoenixPalette.TextSecondary,
        uncheckedTrackColor = PhoenixPalette.Panel2
    )

    Box(
        Modifier
            .fillMaxSize()
            .background(Color(0xF2030407))
            .safeDrawingPadding()
    ) {
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .imePadding()
                .padding(horizontal = 20.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text("System & Sync", fontSize = 27.sp, fontWeight = FontWeight.Light, color = PhoenixPalette.TextPrimary)
                Box(
                    Modifier
                        .clip(PhoenixPalette.PillShape)
                        .background(Color(0x0DFFFFFF))
                        .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                        .clickable(onClick = close)
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Text("Close", fontSize = 12.sp, color = PhoenixPalette.TextSecondary)
                }
            }

            UpdatePanel(manual = true)

            // Focus Lockdown Controls
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(PhoenixPalette.CardShape)
                    .background(Color(0xDC0A0D13))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("LOCK-IN CONTROLS", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.AmberCream)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Pin screen during Lock-In", fontSize = 14.sp, color = PhoenixPalette.TextPrimary)
                        Text("Uses Android app pinning to block switching apps.", fontSize = 11.5.sp, color = PhoenixPalette.TextMuted)
                    }
                    Switch(
                        checked = data.pinOnLockIn,
                        enabled = enabled,
                        colors = switchColors,
                        onCheckedChange = { value -> commit("") { it.copy(pinOnLockIn = value) } }
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("Silence notifications (DND)", fontSize = 14.sp, color = PhoenixPalette.TextPrimary)
                        Text(
                            if (dndAccess) "Priority-only during countdown." else "Grant DND policy access to activate.",
                            fontSize = 11.5.sp,
                            color = if (dndAccess) PhoenixPalette.TextMuted else PhoenixPalette.Amber
                        )
                    }
                    Switch(
                        checked = data.dndOnLockIn && dndAccess,
                        enabled = enabled,
                        colors = switchColors,
                        onCheckedChange = { value ->
                            if (value && !dndAccess) {
                                runCatching { context.startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)) }
                            } else {
                                commit("") { it.copy(dndOnLockIn = value) }
                            }
                        }
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Animate ambient waves", Modifier.weight(1f), fontSize = 14.sp, color = PhoenixPalette.TextPrimary)
                    Switch(
                        checked = data.motion,
                        enabled = enabled,
                        colors = switchColors,
                        onCheckedChange = { value -> commit("") { it.copy(motion = value) } }
                    )
                }
            }

            // Tailscale P2P Sync
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(PhoenixPalette.CardShape)
                    .background(Color(0xDC0A0D13))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("DEVICES & TAILSCALE SYNC", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.Sky)
                Text(
                    if (data.host.isEmpty()) "Open Sync on your PC and enable Tailscale. Enter its address and private code once."
                    else "Linked to ${data.host} · $status",
                    fontSize = 13.sp,
                    color = PhoenixPalette.TextSecondary
                )
                if (data.lastSync > 0) {
                    Text(
                        "Last sync  " + java.text.DateFormat.getDateTimeInstance().format(java.util.Date(data.lastSync)),
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                        color = PhoenixPalette.TextMuted
                    )
                }
                OutlinedTextField(
                    host, { host = it.trim().take(15) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("PC Tailscale IPv4") },
                    shape = RoundedCornerShape(14.dp),
                    colors = fieldColors
                )
                OutlinedTextField(
                    code,
                    { code = it.lowercase(Locale.ROOT).filterNot { c -> c.isWhitespace() || c == '-' }.take(32) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    visualTransformation = PasswordVisualTransformation(),
                    shape = RoundedCornerShape(14.dp),
                    label = { Text(if (data.code.isEmpty()) "Pairing code" else "New code if changed") },
                    colors = fieldColors
                )
                val canSync = enabled && host.isNotBlank() && tokenPattern.matches(code.ifEmpty { data.code })
                val syncBrush = if (canSync) PhoenixPalette.ActionGradient else Brush.linearGradient(listOf(PhoenixPalette.Panel2, PhoenixPalette.Panel2))
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(44.dp)
                        .clip(PhoenixPalette.PillShape)
                        .background(syncBrush)
                        .border(1.dp, if (canSync) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                        .clickable(enabled = canSync) {
                            scope.launch {
                                if (Link.sync(context.applicationContext, host, code)) code = ""
                                context.notice(Link.status.value)
                            }
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        if (data.host.isEmpty()) "Pair and sync" else "Sync now",
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = if (canSync) Color.White else PhoenixPalette.TextMuted
                    )
                }
                if (data.host.isNotEmpty()) {
                    TextButton(enabled = enabled, onClick = {
                        commit("Automatic sync stopped") { it.copy(host = "", lastSync = 0) }
                        Link.schedule(context, false)
                        host = ""
                    }) {
                        Text("Disconnect PC", color = PhoenixPalette.Amber)
                    }
                }
                HorizontalDivider(color = PhoenixPalette.Line)
                Text("Encrypted .phx backups", fontSize = 13.sp, color = PhoenixPalette.Cream)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TextButton(
                        enabled = enabled && tokenPattern.matches(code.ifEmpty { data.code }),
                        onClick = { receive.launch(arrayOf("*/*")) }
                    ) { Text("Import and merge", color = PhoenixPalette.Sky) }
                    TextButton(
                        enabled = enabled && data.code.isNotEmpty(),
                        onClick = { export.launch("Phoenix-${LocalDate.now()}.phx") }
                    ) { Text("Export backup", color = PhoenixPalette.Cream) }
                }
            }

            // WhatsApp Alerts
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(PhoenixPalette.CardShape)
                    .background(Color(0xDC0A0D13))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                AcademicSettings()
            }
        }
    }
}

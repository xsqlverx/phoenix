package dev.kenaz.phoenix

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.Role
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import java.io.ByteArrayOutputStream
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.*

private fun Context.notice(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

@Composable
internal fun StudyApp() {
    val context = LocalContext.current
    val store = remember { StudyStore(context) }
    val scope = rememberCoroutineScope()
    var study by remember { mutableStateOf<Study?>(null) }
    var failed by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf(false) }
    var clock by remember { mutableStateOf(LocalDateTime.now()) }
    LaunchedEffect(store) {
        try { study = withContext(Dispatchers.IO) { store.read() } }
        catch (_: Exception) { failed = true }
    }
    LaunchedEffect(Unit) {
        while (true) {
            clock = LocalDateTime.now()
            delay(60_000L - System.currentTimeMillis() % 60_000L)
        }
    }
    val data = study
    if (data == null) {
        if (failed) Text("Could not unlock the saved planner. Your file was left intact.",
            Modifier.safeDrawingPadding().padding(32.dp))
        return
    }
    fun commit(message: String, transform: (Study) -> Study) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                study = withContext(Dispatchers.IO) {
                    transform(data).also { store.save(it) }
                }
                if (message.isNotBlank()) context.notice(message)
            } catch (_: Exception) {
                context.notice("Save or import failed. Check the file and pairing code. Your existing plan is unchanged.")
            } finally { busy = false }
        }
    }
    Phoenix(data, clock, { open = true })
    if (open) {
        Planner(data, busy, { if (!busy) open = false }, ::commit)
    }
}

@Composable
private fun Planner(data: Study, busy: Boolean, close: () -> Unit,
                    commit: (String, (Study) -> Study) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var date by remember { mutableStateOf(LocalDate.now()) }
    var time by remember { mutableStateOf(LocalTime.now().plusHours(1).format(hm)) }
    var title by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("") }
    var subject by remember { mutableStateOf("") }
    var weeks by remember { mutableStateOf("1") }
    val subjects = data.agenda.entries.map { it.subject }.filter { it.isNotBlank() }.distinct().sorted()
    var code by remember { mutableStateOf("") }
    var sync by remember { mutableStateOf(false) }
    var exporting by remember { mutableStateOf(false) }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) scope.launch {
            exporting = true
            try {
                withContext(Dispatchers.IO) {
                    val bytes = data.agenda.seal(data.code)
                    checkNotNull(context.contentResolver.openOutputStream(uri, "wt")).use { it.write(bytes) }
                }
                context.notice("Encrypted agenda exported.")
            } catch (_: Exception) { context.notice("Could not export the file.") }
            finally { exporting = false }
        }
    }
    val receive = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val pair = code.ifEmpty { data.code }
            commit("Authenticated and merged. Reimporting the same file is safe.") { old ->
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
                old.copy(agenda = old.agenda.merge(Agenda.open(bytes, pair)), code = pair)
            }
            code = ""
        }
    }
    val enabled = !busy && !exporting
    val onDate = data.agenda.entries.filter { it.date == date.toString() }
    AlertDialog(onDismissRequest = { if (enabled) close() },
        title = { Text(if (sync) "Offline sync" else "Study planner") },
        text = {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (sync) {
                    item { Text(if (data.code.isEmpty())
                        "On Windows, open Plan → Pair and export a .phx file. Type the private code below and import the file to confirm pairing."
                        else "Paired · Manual file transfer. Export a .phx file and move it to your PC. Import the PC’s file here after offline changes.") }
                    item { OutlinedTextField(code, { code = it.lowercase(Locale.ROOT).filterNot { c -> c.isWhitespace() || c == '-' }.take(32) },
                        singleLine = true, visualTransformation = PasswordVisualTransformation(),
                        label = { Text(if (data.code.isEmpty()) "32-digit hex code" else "New code (optional)") }) }
                    item { Button(enabled = enabled && tokenPattern.matches(code.ifEmpty { data.code }),
                        onClick = { receive.launch(arrayOf("*/*")) }) { Text("Import and merge") } }
                    if (data.code.isNotEmpty()) item {
                        OutlinedButton(enabled = enabled, onClick = { export.launch("Phoenix-${LocalDate.now()}.phx") }) {
                            Text("Export encrypted file")
                        }
                    }
                    item { Text("Only study entries travel. Keep the code separate from the file. A new code replaces the old pairing only after successful import.") }
                } else {
                    item {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TextButton(onClick = { date = date.minusDays(1) }) { Text("‹") }
                            TextButton(modifier = Modifier.weight(1f), onClick = {
                                DatePickerDialog(context, { _, y, m, d -> date = LocalDate.of(y,m+1,d) },
                                    date.year,date.monthValue-1,date.dayOfMonth).show()
                            }) { Text(date.format(DateTimeFormatter.ofPattern("dd MMM yyyy"))) }
                            TextButton(onClick = { date = date.plusDays(1) }) { Text("›") }
                        }
                    }
                    item {
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            listOf("" to "Task", "class" to "S2 class", "deadline" to "Deadline").forEach { (key, name) ->
                                FilterChip(selected = kind == key, onClick = { kind = key }, label = { Text(name) })
                            }
                        }
                    }
                    if (kind.isNotEmpty()) {
                        item {
                            OutlinedTextField(subject, { subject = it.take(32) }, singleLine = true,
                                label = { Text("S2 subject") })
                        }
                        if (subjects.isNotEmpty()) item {
                            androidx.compose.foundation.lazy.LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                items(subjects) { name ->
                                    AssistChip(onClick = { subject = name }, label = { Text(name) })
                                }
                            }
                        }
                        if (kind == "class") item {
                            OutlinedTextField(weeks, { weeks = it.filter(Char::isDigit).take(2) }, singleLine = true,
                                label = { Text("Weekly classes (1–24)") })
                        }
                    }
                    item { OutlinedTextField(title, { title = it.take(80) }, singleLine = true,
                        label = { Text(when (kind) { "class" -> "Class detail (optional)"; "deadline" -> "Due item"; else -> "Study task" }) }) }
                    item {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            TextButton(onClick = {
                                val t = LocalTime.parse(time)
                                TimePickerDialog(context, { _, h, m -> time = LocalTime.of(h,m).format(hm) },
                                    t.hour,t.minute,true).show()
                            }) { Text(time) }
                            Button(enabled = enabled && (title.isNotBlank() || kind == "class") &&
                                (kind.isEmpty() || subject.isNotBlank()), onClick = {
                                val count = if (kind == "class") weeks.toIntOrNull() ?: 0 else 1
                                if (count !in 1..24) {
                                    context.notice("Choose between 1 and 24 weeks.")
                                    return@Button
                                }
                                val row = runCatching { Entry(title.trim().ifEmpty { "Lecture" },date.toString(),time,
                                    kind = kind, subject = if (kind.isEmpty()) "" else subject.trim()) }.getOrNull()
                                if (row == null) context.notice("Choose a date from 2000 to 2099 and a valid title.")
                                else {
                                    commit("Saved locally") { it.copy(agenda = it.agenda.schedule(row, count)) }
                                    title = ""
                                }
                            }) { Text(when (kind) { "class" -> "Add class"; "deadline" -> "Add due"; else -> "Add task" }) }
                        }
                    }
                    if (onDate.isEmpty()) item { Text("Nothing planned for this day.") }
                    items(onDate, key = { it.id }) { row ->
                        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
                            .toggleable(row.done, enabled = enabled, role = Role.Checkbox) {
                                commit("") { it.copy(agenda = it.agenda.merge(Agenda(listOf(row.toggle())))) }
                            }, verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(row.done, enabled = enabled, onCheckedChange = null,
                                modifier = Modifier.padding(end = 12.dp))
                            Text(row.time + "  " + row.label)
                        }
                    }
                    item {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("Animate waves", Modifier.weight(1f))
                            Switch(data.motion, enabled = enabled, onCheckedChange = { value ->
                                commit("") { it.copy(motion = value) }
                            })
                        }
                    }
                }
            }
        },
        dismissButton = { TextButton(enabled = enabled, onClick = { sync = !sync }) { Text(if (sync) "Plan" else "Sync") } },
        confirmButton = { TextButton(enabled = enabled, onClick = close) { Text("Done") } })
}

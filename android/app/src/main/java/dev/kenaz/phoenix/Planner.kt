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

import androidx.compose.foundation.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle

internal typealias EditorCommit = (String?, (Study) -> Study) -> Unit
internal typealias Commit = (String, (Study) -> Study) -> Unit
private fun Context.notice(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

@Composable
internal fun StudyApp() {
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
        if (failed) Text("Could not unlock the saved planner. Your file was left intact.",
            Modifier.safeDrawingPadding().padding(32.dp))
        return
    }
    fun persist(message: String, suggestionId:String?, transform: (Study) -> Study) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                Link.update(context, transform)
                suggestionId?.let{context.reviewed(it)}
                if (message.isNotBlank()) context.notice(message)
            } catch (_: Exception) {
                context.notice("Could not save. Check the entry, file or code. Your plan is unchanged.")
                return@launch
            } finally { busy = false }
            if (Link.current.value?.host?.isNotEmpty() == true) Link.sync(context)
        }
    }
    Phoenix(data,clock,busy,{message,transform->persist(message,null,transform)},
        {id,transform->persist("Saved locally",id,transform)})
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Devices(data: Study, busy: Boolean, close: () -> Unit, commit: Commit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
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
                old.copy(agenda = old.agenda.merge(Agenda.open(bytes, pair)), code = pair, host = if (old.code == pair) old.host else "")
            }
            code = ""
        }
    }

    val enabled = !busy && !exporting && status != "Syncing…"
    ModalBottomSheet(onDismissRequest = close, containerColor = Color(0xff141019),
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            UpdatePanel(true)
            AcademicSettings()
            Text("Devices", fontSize = 30.sp, fontWeight = FontWeight.Light)
            Text(if (data.host.isEmpty()) "Open Sync on your PC and enable Tailscale. Enter its address and private code once."
                else "Linked to ${data.host} · $status", color = Color(0xffd1c0e9))
            if (data.lastSync > 0) Text("Last sync  " + java.text.DateFormat.getDateTimeInstance().format(java.util.Date(data.lastSync)), fontSize = 13.sp)
            OutlinedTextField(host, { host = it.trim().take(15) }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                label = { Text("PC Tailscale IPv4") }, shape = RoundedCornerShape(18.dp))
            OutlinedTextField(code, { code = it.lowercase(Locale.ROOT).filterNot { c -> c.isWhitespace() || c == '-' }.take(32) },
                singleLine = true, modifier = Modifier.fillMaxWidth(), visualTransformation = PasswordVisualTransformation(),
                shape = RoundedCornerShape(18.dp),label = { Text(if(data.code.isEmpty()) "Pairing code" else "New code if changed") })
            Button(modifier = Modifier.fillMaxWidth(),enabled = enabled && host.isNotBlank() && tokenPattern.matches(code.ifEmpty { data.code }),
                onClick = { scope.launch {
                    if (Link.sync(context.applicationContext,host,code)) code = ""
                    context.notice(Link.status.value)
                } }) { Text(if (data.host.isEmpty()) "Pair and sync" else "Sync now") }
            if (data.host.isNotEmpty()) TextButton(enabled = enabled,onClick = {
                commit("Automatic sync stopped") { it.copy(host = "",lastSync = 0) }
                Link.schedule(context,false); host = ""
            }) { Text("Disconnect PC") }
            HorizontalDivider()
            Text("Encrypted backups", color = Color(0xffdccaff))
            Text("Use the PC code above to restore an older .phx file.", fontSize = 13.sp)
            Row {
                TextButton(enabled = enabled && tokenPattern.matches(code.ifEmpty { data.code }),
                    onClick = { receive.launch(arrayOf("*/*")) }) { Text("Import and merge") }
                TextButton(enabled = enabled && data.code.isNotEmpty(),
                    onClick = { export.launch("Phoenix-${LocalDate.now()}.phx") }) { Text("Export backup") }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Animate waves",Modifier.weight(1f))
                Switch(data.motion,enabled = enabled,onCheckedChange = { value -> commit("") { it.copy(motion=value) } })
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Editor(data: Study, start: LocalDate, edit: Entry?, close: () -> Unit, commit: EditorCommit) {
    val context = LocalContext.current
    var date by remember { mutableStateOf(edit?.let { LocalDate.parse(it.date) } ?: start) }
    var time by remember { mutableStateOf(edit?.time ?: LocalTime.now().plusHours(1).format(hm)) }
    var title by remember { mutableStateOf(edit?.title ?: "") }
    var kind by remember { mutableStateOf(edit?.kind ?: "") }
    var subject by remember { mutableStateOf(edit?.subject ?: "") }
    var suggestionId by remember{mutableStateOf<String?>(null)}
    var minutes by remember { mutableStateOf((edit?.minutes?:45).toString()) }
    var weeks by remember { mutableStateOf("1") }
    val subjects = remember(data.agenda) { (semester.map{it.code}+data.agenda.entries.map { it.subject }.filter(String::isNotBlank)).distinct() }
    val shape = RoundedCornerShape(18.dp)
    ModalBottomSheet(onDismissRequest = close,containerColor = Color(0xff141019),
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if(edit==null)Candidate(suggestionId){item->
                suggestionId=item?.id
                if(item!=null){
                    kind=item.kind
                    date=item.date
                    subject=item.code
                    if(title.isBlank())title=kind.replaceFirstChar{it.uppercase()}
                }
            }
            Text(if(edit==null) "New session" else "Edit session", fontSize = 30.sp,fontWeight = FontWeight.Light)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("" to "Task","class" to "S2 class","deadline" to "Deadline","assignment" to "Assignment","lab" to "Lab record","submission" to "Submission","exam" to "Exam","holiday" to "Holiday","predicted" to "Predicted topic","confirmed" to "Confirmed topic").forEach { (id,label) ->
                    FilterChip(kind==id,{if(id=="holiday")subject="Campus" else if(kind=="holiday")subject="";kind=id},{Text(label)},shape=shape)
                }
            }
            OutlinedTextField(title,{title=it.take(80)},singleLine=true,shape=shape,modifier=Modifier.fillMaxWidth(),
                label={Text(when(kind){"class"->"Class detail (optional)";"deadline"->"Due item";else->"Study task"})})
            if(kind=="holiday")Text("Hides classes for the day. Mark done to restore them.")
            if(kind.isNotEmpty()&&kind!="holiday") {
                semester.find{it.code==subject}?.let{Text(it.name)}
                OutlinedTextField(subject,{subject=it.take(32)},singleLine=true,shape=shape,modifier=Modifier.fillMaxWidth(),label={Text("Subject")})
                if(subjects.isNotEmpty()) androidx.compose.foundation.lazy.LazyRow(horizontalArrangement=Arrangement.spacedBy(8.dp)){
                    items(subjects){s->AssistChip(onClick={subject=s},label={Text(s)})}
                }
                if(kind=="class"){
                    OutlinedTextField(minutes,{minutes=it.filter{ch->ch in '0'..'9'}.take(3)},
                        keyboardOptions=androidx.compose.foundation.text.KeyboardOptions(keyboardType=androidx.compose.ui.text.input.KeyboardType.Number),
                        singleLine=true,shape=shape,label={Text("Duration in minutes")})
                    Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(8.dp)){
                        listOf(45,90,135,180).forEach{n->
                            FilterChip(minutes==n.toString(),{minutes=n.toString()},{Text("$n min")})
                        }
                    }
                    Text("Enter each uninterrupted block separately to keep breaks free.",fontSize=12.sp)
                }
                if(kind=="class" && edit==null) OutlinedTextField(weeks,{weeks=it.filter(Char::isDigit).take(2)},singleLine=true,shape=shape,label={Text("Weekly classes (1–24)")})
            }
            Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(10.dp)) {
                OutlinedButton(onClick={DatePickerDialog(context,{_,y,m,d->date=LocalDate.of(y,m+1,d)},date.year,date.monthValue-1,date.dayOfMonth).show()},modifier=Modifier.weight(1f)){
                    Text(date.format(DateTimeFormatter.ofPattern("d MMM yyyy")))
                }
                OutlinedButton(onClick={val t=LocalTime.parse(time)
                    TimePickerDialog(context,{_,h,m->time=LocalTime.of(h,m).format(hm)},t.hour,t.minute,true).show()}){Text(time)}
            }
            Button(modifier=Modifier.fillMaxWidth().height(54.dp),enabled=(kind=="class"||title.isNotBlank())&&(kind.isEmpty()||subject.isNotBlank()),onClick={
                val n=if(kind=="class"&&edit==null) weeks.toIntOrNull()?:0 else 1
                if(n !in 1..24 || date.year !in 2000..2099 || date.plusWeeks(n-1L).year>2099){
                    context.notice("Choose 1–24 weeks within 2000–2099.")
                    return@Button
                }
                val length=if(kind=="class")minutes.toIntOrNull()?:0 else 45
                if(length !in 1..720){
                    context.notice("Choose a duration of 1–720 minutes.")
                    return@Button
                }
                val row=Entry(title.trim().ifBlank{"Lecture"},date.toString(),time,minutes=length,kind=kind,subject=if(kind.isEmpty()) "" else subject.trim())
                // Do not consume two distinct alerts if their generic titles coincide.
                val reviewedId=suggestionId
                if(reviewedId!=null && data.agenda.entries.any{
                    it.kind==row.kind && it.subject==row.subject && it.date==row.date &&
                        it.time==row.time && it.title==row.title
                }){
                    context.notice("Already scheduled. Change the title or dismiss the duplicate.")
                    return@Button
                }
                commit(reviewedId){old->
                    val agenda=if(edit==null) old.agenda.schedule(row,n) else {
                        val current=old.agenda.entries.first { it.id==edit.id }
                        check(current.stamp==edit.stamp)
                        old.agenda.merge(Agenda(listOf(row.copy(id=edit.id,done=edit.done,rev=edit.rev+1))))
                    }
                    if(reviewedId!=null)check(agenda!=old.agenda)
                    old.copy(agenda=agenda)
                }
                close()
            }){Text(if(edit==null)"Add to calendar" else "Save changes")}
        }
    }
}

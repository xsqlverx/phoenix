package dev.kenaz.phoenix

import android.app.*
import android.content.*
import android.os.Build
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.work.*
import java.time.*
import java.util.concurrent.TimeUnit

private val datePattern=Regex("""\b(\d{1,2})[./-](\d{1,2})[./-](20\d\d)\b""")
internal fun suggestion(text:String,today:LocalDate):Pair<String,LocalDate>?{
    val t=text.lowercase()
    val kind=when {
        "exam" in t->"exam"
        "assignment" in t->"assignment"
        "record" in t->"lab"
        "submit" in t||"submission" in t->"submission"
        "deadline" in t->"deadline"
        else->return null
    }
    val dates=datePattern.findAll(t).toList()
    val date=when{
        dates.size>1->return null
        dates.size==1->dates.first().groupValues.let{runCatching{LocalDate.of(it[3].toInt(),it[2].toInt(),it[1].toInt())}.getOrNull()}
        "tomorrow" in t->today.plusDays(1)
        "today" in t->today
        else->null
    }?:return null
    return kind to date
}
private fun Context.settings()=getSharedPreferences("academic",0)
// The selected titles and review queue stay on this device. Do not persist notification bodies.
private const val groupsKey="selected-groups"
private const val inboxKey="review-queue"
private const val seenKey="reviewed"
private fun SharedPreferences.groups():Set<String> =
    getStringSet(groupsKey,null)?.toSet() ?: setOfNotNull(getString("group",null)).filter(String::isNotBlank).toSet()

internal data class Suggestion(val id:String,val group:String,val kind:String,val date:LocalDate,val code:String){
    fun encode()=org.json.JSONArray().put(id).put(group).put(kind).put(date.toString()).put(code)
}

private fun SharedPreferences.pending():List<Suggestion>{
    val raw=getString(inboxKey,null)
    if(raw==null){
        val legacy=getString("candidate",null)?.split('|')?:return emptyList()
        return listOf(Suggestion("legacy",getString("group","").orEmpty(),legacy[0],LocalDate.parse(legacy[1]),legacy[2]))
    }
    val array=org.json.JSONArray(raw)
    return List(array.length()){i->
        val item=array.getJSONArray(i)
        Suggestion(item.getString(0),item.getString(1),item.getString(2),LocalDate.parse(item.getString(3)),item.getString(4))
    }
}

private fun SharedPreferences.Editor.queue(rows:List<Suggestion>)=
    remove("candidate").putString(inboxKey,org.json.JSONArray().apply{rows.forEach{put(it.encode())}}.toString())

internal fun Context.pendingSuggestions(): List<Suggestion> = settings().pending()

@Composable
internal fun rememberPendingAlerts(): List<Suggestion> {
    val ctx = LocalContext.current
    val prefs = remember { ctx.settings() }
    var rows by remember { mutableStateOf(prefs.pending()) }
    DisposableEffect(prefs) {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
            if (key == inboxKey) rows = prefs.pending()
        }
        prefs.registerOnSharedPreferenceChangeListener(listener)
        rows = prefs.pending()
        onDispose { prefs.unregisterOnSharedPreferenceChangeListener(listener) }
    }
    return rows
}

internal fun Context.reviewed(id:String){
    val prefs=settings()
    synchronized(prefs){
        val pending=prefs.pending()
        if(pending.none{it.id==id})return
        val seen=org.json.JSONArray(prefs.getString(seenKey,"[]"))
        val recent=org.json.JSONArray()
        for(i in maxOf(0,seen.length()-511) until seen.length())recent.put(seen.getString(i))
        prefs.edit().queue(pending.filterNot{it.id==id}).putString(seenKey,recent.put(id).toString()).apply()
    }
}

private fun parseAlert(body:String,group:String,day:LocalDate):Suggestion?{
    val (kind,date)=suggestion(body,day)?:return null
    val code=semester.singleOrNull{body.contains(it.code,true)}?.code.orEmpty()
    val normalized=body.lowercase().trim().replace(Regex("""\s+""")," ")
    val digest=java.security.MessageDigest.getInstance("SHA-256").digest("$date|$normalized".toByteArray())
    val id=android.util.Base64.encodeToString(digest,android.util.Base64.NO_WRAP)
    return Suggestion(id,group,kind,date,code)
}

class AcademicListener:NotificationListenerService(){
    @Suppress("DEPRECATION")
    override fun onNotificationPosted(sbn:StatusBarNotification){
        val note=sbn.notification
        if(sbn.packageName!="com.whatsapp" || note.flags and Notification.FLAG_GROUP_SUMMARY != 0)return
        val prefs=settings()
        val groups=prefs.groups()
        if(groups.isEmpty())return
        val extras=note.extras
        // Require a group conversation. Never interpret an ordinary contact as a group.
        val conversation=extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE)
        if(Build.VERSION.SDK_INT>=28 && !extras.getBoolean("android.isGroupConversation",conversation!=null))return
        if(Build.VERSION.SDK_INT<28 && conversation==null)return
        val title=(conversation?:extras.getCharSequence(Notification.EXTRA_TITLE))?.toString()?:return
        if(title !in groups)return
        val batch=mutableListOf<Suggestion>()
        fun add(text:CharSequence?,timestamp:Long){
            val body=text?.toString()?.takeIf{it.length in 1..8192}?:return
            val day=Instant.ofEpochMilli(timestamp).atZone(ZoneId.systemDefault()).toLocalDate()
            parseAlert(body,title,day)?.let{batch.add(it)}
        }
        val messages=extras.getParcelableArray(Notification.EXTRA_MESSAGES)?.filterIsInstance<android.os.Bundle>().orEmpty()
        if(messages.isEmpty())add(extras.getCharSequence(Notification.EXTRA_TEXT),sbn.postTime)
        else messages.forEach{add(it.getCharSequence("text"),it.getLong("time",sbn.postTime))}
        if(batch.isEmpty())return
        synchronized(prefs){
            if(title !in prefs.groups())return
            val rows=prefs.pending()
            val ids=rows.mapTo(mutableSetOf()){it.id}
            val seen=org.json.JSONArray(prefs.getString(seenKey,"[]"))
            for(i in 0 until seen.length())ids.add(seen.getString(i))
            val fresh=batch.filter{ids.add(it.id)}
            if(fresh.isNotEmpty())prefs.edit().queue(rows+fresh).apply()
        }
    }
}

@Composable
internal fun AcademicSettings(){
    val ctx=LocalContext.current
    val prefs=remember{ctx.settings()}
    var group by remember{mutableStateOf("")}
    var groups by remember{mutableStateOf(prefs.groups())}
    fun select(next:Set<String>){
        groups=next
        prefs.edit().remove("group").putStringSet(groupsKey,next).apply()
    }
    var alerts by remember{mutableStateOf(prefs.getBoolean("alerts",false))}
    fun enable(on:Boolean){
        alerts=on
        prefs.edit().putBoolean("alerts",on).apply()
        val wm=WorkManager.getInstance(ctx)
        if(on)wm.enqueueUniquePeriodicWork("agenda",ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<AgendaWorker>(15,TimeUnit.MINUTES).build())
        else wm.cancelUniqueWork("agenda")
    }
    val permission=rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()){enable(it)}
    Text("Academic alerts",color=PhoenixPalette.TextPrimary,style=MaterialTheme.typography.titleMedium)
    Text("Approaching deadlines, 07–20h. Daily summary skips days with Morning Briefing enabled. Quiet during scheduled classes.",
        color=PhoenixPalette.TextSecondary,style=MaterialTheme.typography.bodySmall)
    androidx.compose.foundation.layout.Row(horizontalArrangement=androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp)){
        OutlinedButton(onClick={
            if(!alerts&&Build.VERSION.SDK_INT>=33)permission.launch(android.Manifest.permission.POST_NOTIFICATIONS)
            else enable(!alerts)
        }){Text(if(alerts)"Turn off reminders" else "Enable reminders",color=PhoenixPalette.Sky)}
        TextButton(onClick={
            runCatching{ctx.startActivity(Intent(android.provider.Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))}
        }){Text("Notification access",color=PhoenixPalette.Cream)}
    }
    Text("WhatsApp groups",color=PhoenixPalette.TextPrimary,style=MaterialTheme.typography.titleSmall)
    Text("Android grants broad notification access. Phoenix checks exact group titles locally and stores no message body.",
        color=PhoenixPalette.TextSecondary,style=MaterialTheme.typography.bodySmall)
    groups.sorted().forEach{title->
        OutlinedButton(onClick={select(groups-title)}){Text("Remove · $title",color=PhoenixPalette.Amber)}
    }
    OutlinedTextField(group,{group=it.take(120)},label={Text("Exact group title")},singleLine=true,
        colors=OutlinedTextFieldDefaults.colors(
            focusedBorderColor=PhoenixPalette.Sky,
            unfocusedBorderColor=PhoenixPalette.Line,
            focusedLabelColor=PhoenixPalette.Sky,
            unfocusedLabelColor=PhoenixPalette.TextMuted,
            focusedTextColor=PhoenixPalette.TextPrimary,
            unfocusedTextColor=PhoenixPalette.TextPrimary
        ))
    androidx.compose.foundation.layout.Row(horizontalArrangement=androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp)){
        OutlinedButton(enabled=group.isNotBlank()&&group.trim() !in groups,onClick={
            select(groups+group.trim())
            group=""
        }){Text("Add group",color=PhoenixPalette.Sky)}
        if(groups.isNotEmpty())TextButton(onClick={select(emptySet())}){Text("Stop all",color=PhoenixPalette.Amber)}
    }
}

@Composable
internal fun Candidate(selected:String?,use:(Suggestion?)->Unit){
    val prefs=LocalContext.current.settings()
    var rows by remember{mutableStateOf(prefs.pending())}
    val ctx=LocalContext.current
    DisposableEffect(prefs){
        val listener=SharedPreferences.OnSharedPreferenceChangeListener{_,key->
            if(key==inboxKey)rows=prefs.pending()
        }
        prefs.registerOnSharedPreferenceChangeListener(listener)
        rows=prefs.pending()
        onDispose{prefs.unregisterOnSharedPreferenceChangeListener(listener)}
    }
    if(rows.isEmpty())return
    var cursor by remember{mutableIntStateOf(0)}
    val at=rows.indexOfFirst{it.id==selected}.takeIf{it>=0}?:cursor.coerceIn(rows.indices)
    val item=rows[at]
    Text("WhatsApp   ·   ${at+1} of ${rows.size}")
    Text(listOf(item.group,item.kind,item.date.toString(),item.code).filter{it.isNotBlank()}.joinToString("   ·   "))
    if(selected!=null){
        Text("Check the time and subject. Saving clears this suggestion.")
        TextButton(onClick={use(null)}){Text("Unlink suggestion")}
    }else{
        androidx.compose.foundation.layout.Row{
            TextButton(onClick={use(item)}){Text("Use date and type")}
            TextButton(onClick={ctx.reviewed(item.id)}){Text("Dismiss")}
            if(rows.size>1)TextButton(onClick={cursor=(at+1)%rows.size}){Text("Next")}
        }
    }
}

// Compare wall-clock instants, including classes that cross midnight.
// visible() removes holiday classes before this check. Breaks remain separate intervals.
internal fun Agenda.inClass(now:LocalDateTime):Boolean {
    val date=now.toLocalDate().toString()
    if(entries.any{it.date==date && it.kind=="holiday" && !it.done})return false
    return visible().any{row->
        if(row.kind!="class")return@any false
        val start=LocalDateTime.parse(row.date+"T"+row.time)
        !now.isBefore(start) && now.isBefore(start.plusMinutes(row.minutes.toLong()))
    }
}

class AgendaWorker(ctx:Context,params:WorkerParameters):CoroutineWorker(ctx,params){
    override suspend fun doWork():Result{
        val ctx=applicationContext
        val prefs=ctx.settings()
        val now=LocalDateTime.now()
        if(!prefs.getBoolean("alerts",false)||now.hour !in 7..19)return Result.success()
        val agenda=Link.snapshot(ctx)
        if(agenda.inClass(now))return Result.success()
        val rows=agenda.visible().filterNot{it.kind in listOf("confirmed","holiday")}
        val day=now.toLocalDate().toString()
        val today=rows.filter{it.date==day}
        val due=rows.filter{it.due&&!it.done&&Duration.between(now,LocalDateTime.parse(it.date+"T"+it.time)).toMinutes() in 0L..120L}
        val key=due.joinToString{it.stamp}
        val summaryCovered=ctx.morningPrefs().getBoolean("enabled",false) || prefs.getString("day",null)==day
        if(summaryCovered&&(due.isEmpty()||prefs.getString("due",null)==key))return Result.success()
        val manager=ctx.getSystemService(NotificationManager::class.java)
        if(!manager.areNotificationsEnabled())return Result.success()
        manager.createNotificationChannel(NotificationChannel("agenda","Study reminders",NotificationManager.IMPORTANCE_DEFAULT))
        val tap=PendingIntent.getActivity(ctx,0,Intent(ctx,MainActivity::class.java),PendingIntent.FLAG_IMMUTABLE)
        manager.notify(205,Notification.Builder(ctx,"agenda").setSmallIcon(android.R.drawable.ic_dialog_info)
            .setVisibility(Notification.VISIBILITY_PRIVATE).setContentIntent(tap).setAutoCancel(true)
            .setContentTitle("Phoenix   ·   ${today.count{!it.done}} left today")
            .setContentText(due.firstOrNull()?.let{"Due ${it.time} · ${it.title}"}?:"${today.count{it.kind=="class"}} classes · ${today.count{it.due&&!it.done}} deadlines")
            .build())
        prefs.edit().putString("day",day).putString("due",key).apply()
        return Result.success()
    }
}

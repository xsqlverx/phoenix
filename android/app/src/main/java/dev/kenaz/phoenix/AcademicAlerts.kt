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
class AcademicListener:NotificationListenerService(){
    override fun onNotificationPosted(sbn:StatusBarNotification){
        if(sbn.packageName!="com.whatsapp" || sbn.notification.flags and Notification.FLAG_GROUP_SUMMARY != 0)return
        val prefs=settings()
        val group=prefs.getString("group","").orEmpty()
        if(group.isBlank())return
        val extras=sbn.notification.extras
        val title=(extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE)
            ?:extras.getCharSequence(Notification.EXTRA_TITLE))?.toString()?:return
        if(title!=group)return
        val body=extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()?:return
        val day=Instant.ofEpochMilli(sbn.postTime).atZone(ZoneId.systemDefault()).toLocalDate()
        val (kind,date)=suggestion(body,day)?:return
        val code=semester.firstOrNull{body.contains(it.code,true)}?.code.orEmpty()
        // Only a candidate date, category and optional known course code leave the callback.
        prefs.edit().putString("candidate","$kind|$date|$code").apply()
    }
}

@Composable
internal fun AcademicSettings(){
    val ctx=LocalContext.current
    val prefs=remember{ctx.settings()}
    var group by remember{mutableStateOf(prefs.getString("group","").orEmpty())}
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
    Text("Academic alerts",style=MaterialTheme.typography.titleLarge)
    Text("Daily summary and approaching deadlines, 07–20h. Quiet for 60 minutes per class slot.")
    OutlinedButton(onClick={
        if(!alerts&&Build.VERSION.SDK_INT>=33)permission.launch(android.Manifest.permission.POST_NOTIFICATIONS)
        else enable(!alerts)
    }){Text(if(alerts)"Turn off reminders" else "Enable reminders")}
    Text("Optional WhatsApp suggestions. Android grants broad notification access. Phoenix filters on-device for one exact chat title and keeps only the latest matching date, category and course code. Review in + before saving.")
    OutlinedTextField(group,{group=it.take(100)},label={Text("Exact academic chat title")},singleLine=true)
    OutlinedButton(enabled=group.isNotBlank(),onClick={
        prefs.edit().putString("group",group.trim()).remove("candidate").apply()
        runCatching{ctx.startActivity(Intent(android.provider.Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))}
    }){Text("Save chat and open notification access")}
    TextButton(onClick={
        group=""
        prefs.edit().remove("group").remove("candidate").apply()
    }){Text("Stop filtering and clear suggestion")}
}

@Composable
internal fun Candidate(use:(String,LocalDate,String)->Unit){
    val prefs=LocalContext.current.settings()
    var raw by remember{mutableStateOf(prefs.getString("candidate",null))}
    val values=raw?.split('|')?:return
    fun clear(){prefs.edit().remove("candidate").apply();raw=null}
    Text("WhatsApp suggestion   ·   ${values[0]}   ${values[1]}   ${values[2]}")
    TextButton(onClick={use(values[0],LocalDate.parse(values[1]),values[2]);clear()}){Text("Use date and type · check time")}
    TextButton(onClick={clear()}){Text("Dismiss")}
}

class AgendaWorker(ctx:Context,params:WorkerParameters):CoroutineWorker(ctx,params){
    override suspend fun doWork():Result{
        val ctx=applicationContext
        val prefs=ctx.settings()
        val now=LocalDateTime.now()
        if(!prefs.getBoolean("alerts",false)||now.hour !in 7..19)return Result.success()
        val rows=Link.snapshot(ctx).visible().filterNot{it.kind in listOf("confirmed","holiday")}
        val day=now.toLocalDate().toString()
        val today=rows.filter{it.date==day}
        if(today.any{it.kind=="class"&&Duration.between(LocalTime.parse(it.time),now.toLocalTime()).toMinutes() in 0L..59L})return Result.success()
        val due=rows.filter{it.due&&!it.done&&Duration.between(now,LocalDateTime.parse(it.date+"T"+it.time)).toMinutes() in 0L..120L}
        val key=due.joinToString{it.stamp}
        if(prefs.getString("day",null)==day&&(due.isEmpty()||prefs.getString("due",null)==key))return Result.success()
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

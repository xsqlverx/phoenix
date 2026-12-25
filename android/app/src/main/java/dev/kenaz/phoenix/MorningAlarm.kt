package dev.kenaz.phoenix

import android.app.*
import android.content.*
import java.time.*

internal fun Context.morningPrefs()=getSharedPreferences("morning",Context.MODE_PRIVATE)
internal const val DEFAULT_WAKE=420
internal const val BRIEF_CHANNEL="morning"
private const val SHOW="dev.kenaz.phoenix.MORNING"
private const val ID=306

internal fun Context.scheduleMorning() {
    val prefs=morningPrefs()
    val alarm=getSystemService(AlarmManager::class.java)
    val token=PendingIntent.getBroadcast(this,ID,Intent(this,MorningAlarm::class.java).setAction(SHOW),PendingIntent.FLAG_IMMUTABLE)
    if(!prefs.getBoolean("enabled",false)){
        alarm.cancel(token)
        getSystemService(NotificationManager::class.java).cancel(ID)
        return
    }
    val next=nextMorning(ZonedDateTime.now(),prefs.getInt("minute",DEFAULT_WAKE))
    alarm.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP,next.toInstant().toEpochMilli(),token)
}

class MorningAlarm:BroadcastReceiver(){
    override fun onReceive(ctx:Context,intent:Intent){
        val prefs=ctx.morningPrefs()
        if(!prefs.getBoolean("enabled",false))return
        ctx.scheduleMorning()
        val now=LocalDateTime.now()
        if(!morningDue(now,prefs.getInt("minute",DEFAULT_WAKE),prefs.getString("last",null)))return
        val manager=ctx.getSystemService(NotificationManager::class.java)
        if(!manager.areNotificationsEnabled())return
        manager.createNotificationChannel(NotificationChannel(BRIEF_CHANNEL,"Morning briefing",NotificationManager.IMPORTANCE_DEFAULT))
        if(manager.getNotificationChannel(BRIEF_CHANNEL)?.importance==NotificationManager.IMPORTANCE_NONE)return
        val tap=PendingIntent.getActivity(ctx,ID,Intent(ctx,MainActivity::class.java)
            .putExtra("phoenix_tab","briefing")
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),PendingIntent.FLAG_IMMUTABLE)
        val note=Notification.Builder(ctx,BRIEF_CHANNEL)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle("Good morning")
            .setContentText("Open your Phoenix briefing to read or listen.")
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setTimeoutAfter(Duration.between(now,now.toLocalDate().atTime(12,0)).toMillis().coerceAtLeast(1))
            .setContentIntent(tap).setAutoCancel(true).build()
        try{
            manager.notify(ID,note)
            prefs.edit().putString("last",now.toLocalDate().toString()).apply()
        }catch(_:SecurityException){ /* Permission changed after the check. */ }
    }
}

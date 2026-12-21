package dev.kenaz.phoenix

import android.app.NotificationManager
import android.app.TimePickerDialog
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.time.*
import java.time.format.DateTimeFormatter
import java.util.Locale

class BriefActivity:ComponentActivity(){
    override fun onCreate(savedInstanceState:Bundle?){
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme(colorScheme=darkColorScheme(primary=Color(0xffd6baff),onPrimary=Color(0xff240049))){
                var failed by remember{mutableStateOf(false)}
                val study by Link.current.collectAsState()
                var now by remember{mutableStateOf(LocalDateTime.now())}
                LifecycleResumeEffect(Unit){
                    now=LocalDateTime.now()
                    onPauseOrDispose {}
                }
                LaunchedEffect(Unit){
                    try {Link.load(applicationContext)} catch(_:Exception){failed=true}
                }
                Surface(color=Color.Black,modifier=Modifier.fillMaxSize()){
                    val data=study
                    when {
                        failed->Text("Couldn’t read your saved planner.",Modifier.safeDrawingPadding().padding(24.dp))
                        data==null->LinearProgressIndicator(Modifier.safeDrawingPadding())
                        else->{
                            val plan=remember(data.agenda,now){
                                morningPlan(data.agenda,now,getSharedPreferences("now",0).getInt("minutes",15))
                            }
                            Transcript(plan,now,data.motion){finish()}
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Transcript(plan:List<BriefSection>, now:LocalDateTime, motion:Boolean, close:()->Unit){
    val context=LocalContext.current
    val date=now.format(DateTimeFormatter.ofPattern("EEEE, MMMM d",Locale.ENGLISH))
    val lines=remember(plan,date){listOf(date)+plan.flatMap{listOf(it.heading)+it.lines}}
    val headings=remember(plan){plan.map{it.heading}.toSet()}
    val voice=remember(lines){BriefVoice(lines)}
    val scroll=rememberLazyListState()
    LifecycleResumeEffect(voice){
        onPauseOrDispose {voice.pause();voice.release()}
    }
    LaunchedEffect(voice.position,voice.playing){
        if(voice.playing && scroll.layoutInfo.visibleItemsInfo.none{it.index==voice.position})
            scroll.scrollToItem(voice.position)
    }
    Box(Modifier.fillMaxSize().safeDrawingPadding()){
        Waves(280.dp,20.dp,motion)
        Column(Modifier.fillMaxSize().background(Color.Black.copy(alpha=.68f)).padding(horizontal=22.dp)){
            Row(verticalAlignment=Alignment.CenterVertically){
                Text("PHOENIX",Modifier.weight(1f),letterSpacing=2.sp,color=Color(0xffc198ff))
                TextButton(onClick=close){Text("Close")}
            }
            Text("Morning briefing",fontSize=32.sp,lineHeight=38.sp,fontWeight=FontWeight.Light)
            Row(verticalAlignment=Alignment.CenterVertically,modifier=Modifier.padding(vertical=12.dp)){
                Button(onClick={if(voice.playing)voice.pause() else voice.play(context)},
                    colors=ButtonDefaults.buttonColors(containerColor=Color(0xff6f17e2),contentColor=Color.White)){
                    Text(if(voice.playing)"Pause" else if(voice.position>0)"Resume" else "Play")
                }
                TextButton(onClick={voice.stop();voice.play(context)}){Text("Replay")}
                TextButton(onClick={voice.stop()}){Text("Stop")}
            }
            LazyColumn(Modifier.weight(1f),state=scroll,contentPadding=PaddingValues(bottom=24.dp)){
                itemsIndexed(lines){i,line->
                    val heading=line in headings
                    val current=voice.playing && i==voice.position
                    Text(line,Modifier.fillMaxWidth().padding(top=if(heading)20.dp else 6.dp)
                        .background(if(current)Color(0x886f17e2) else Color.Transparent,MaterialTheme.shapes.small)
                        .padding(6.dp),color=if(heading || i==0)Color(0xffd8baff) else Color.White,
                        fontSize=if(heading)15.sp else 18.sp,lineHeight=26.sp,
                        fontWeight=if(heading)FontWeight.SemiBold else FontWeight.Normal)
                }
            }
            if(voice.status.isNotEmpty())Text(voice.status,fontSize=14.sp)
            MorningControls()
        }
    }
}

@Composable
private fun MorningControls(){
    val ctx=LocalContext.current
    val prefs=ctx.morningPrefs()
    val manager=ctx.getSystemService(NotificationManager::class.java)
    var enabled by remember{mutableStateOf(prefs.getBoolean("enabled",false))}
    var minute by remember{mutableIntStateOf(prefs.getInt("minute",DEFAULT_WAKE))}
    var blocked by remember{mutableStateOf(false)}
    fun update(on:Boolean){
        enabled=on
        prefs.edit().putBoolean("enabled",on).putInt("minute",minute).apply()
        ctx.scheduleMorning()
        blocked=!manager.areNotificationsEnabled() || manager.getNotificationChannel(BRIEF_CHANNEL)?.importance==NotificationManager.IMPORTANCE_NONE
    }
    LifecycleResumeEffect(Unit){
        blocked=!manager.areNotificationsEnabled() || manager.getNotificationChannel(BRIEF_CHANNEL)?.importance==NotificationManager.IMPORTANCE_NONE
        onPauseOrDispose {}
    }
    val ask=rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()){update(it)}
    Row(verticalAlignment=Alignment.CenterVertically){
        Text("Daily reminder",Modifier.weight(1f))
        TextButton(onClick={
            TimePickerDialog(ctx,{_,hour,min->
                if(hour<12){minute=60*hour+min;update(enabled)}
                else android.widget.Toast.makeText(ctx,"Choose a time before noon.",android.widget.Toast.LENGTH_SHORT).show()
            },minute/60,minute%60,false).show()
        }){Text(LocalTime.of(minute/60,minute%60).format(DateTimeFormatter.ofPattern("h:mm a",Locale.ENGLISH)))}
        Switch(enabled,onCheckedChange={on->
            if(on && Build.VERSION.SDK_INT>=33 && !manager.areNotificationsEnabled())
                ask.launch(android.Manifest.permission.POST_NOTIFICATIONS)
            else update(on)
        })
    }
    if(blocked)TextButton(onClick={
        ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE,ctx.packageName))
    }){Text("Allow notifications in Android settings")}
    else Text("Android may deliver a little later to save battery.",Modifier.padding(bottom=12.dp),fontSize=13.sp,color=Color(0xffcdc6d9))
}

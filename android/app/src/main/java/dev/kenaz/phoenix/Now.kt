package dev.kenaz.phoenix

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.*
import java.time.*

internal fun pickNow(rows:List<Entry>, now:LocalDateTime, budget:Int):Pair<Int,List<Entry>> {
    var gap=budget
    for(e in rows.filter { it.kind=="class" || it.kind=="exam" }) {
        val start=LocalDateTime.parse(e.date+"T"+e.time)
        if(now>=start.plusMinutes(e.minutes.toLong())) continue
        gap=minOf(gap,Duration.between(now,start).toMinutes().coerceAtLeast(0).toInt())
    }
    val day=now.toLocalDate().toString()
    return gap to rows.filter {
        gap>=5 && !it.done && (it.due || it.kind.isEmpty() && it.date<=day) &&
            (it.kind!="exam" || it.date+"T"+it.time>now.toString())
    }.sortedWith(compareBy<Entry>({if(it.due && it.date<=day)0 else if(it.date==day)1 else if(it.due)2 else 3},
        {it.minutes>gap},{it.date},{it.time},{it.id}))
}

@Composable
internal fun NowCard(rows:List<Entry>, now:LocalDateTime, open:(Entry)->Unit){
    val prefs=LocalContext.current.getSharedPreferences("now",0)
    var budget by remember { mutableIntStateOf(prefs.getInt("minutes",15)) }
    var index by remember(rows,budget){mutableIntStateOf(0)}
    var paused by rememberSaveable {mutableStateOf(true)}
    val (gap,choices)=remember(rows,now.withSecond(0).withNano(0),budget){pickNow(rows,now,budget)}
    val task=choices.getOrNull(index%choices.size.coerceAtLeast(1))
    Column(Modifier.fillMaxWidth().background(Color(0xe52a104e),RoundedCornerShape(24.dp)).padding(16.dp)){
        Text("What should I do now?",fontSize=21.sp)
        Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(8.dp)){
            for(n in listOf(5,15,30,60)) FilterChip(budget==n,{
                prefs.edit().putInt("minutes",n).apply()
                budget=n
                paused=false
            },{Text("$n min")})
        }
        when {
            paused->Text("Your time is yours. Pick a window when you’re ready.")
            gap<5->Text("Class or exam time. Leave this for later.")
            task==null->Text(if(rows.isEmpty()) "Add a session or sync from Devices." else "Nothing needs your time right now.")
            else->{
                Text(task.title,fontSize=19.sp)
                Text(listOf(task.subject,if(task.due)"Due ${task.date} · ${task.time}" else task.time,
                    if(task.minutes>gap)"Start with $gap min" else "${task.minutes} min").filter{it.isNotBlank()}.joinToString("  ·  "),color=Color(0xffd8c2fc))
                Row {
                    Button({open(task)}){Text("Open task")}
                    if(choices.size>1) TextButton({index++}){Text("Something else")}
                }
            }
        }
        TextButton({paused=!paused}){Text(if(paused)"Show suggestion" else "Take a break")}
    }
}

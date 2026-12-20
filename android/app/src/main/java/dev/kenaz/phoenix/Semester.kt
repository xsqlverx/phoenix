package dev.kenaz.phoenix

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.util.Locale

internal data class Course(val code:String,val name:String,val weight:Int,val cia:Int)
internal val semester=listOf(
    Course("A205MAT01", "Mathematics for Information Science-2", 3, 40),
    Course("A205PHT02", "Physics for Information Science", 4, 40),
    Course("A205EST03", "Foundations of Computing: From Hardware Essentials to Web Design", 3, 40),
    Course("A205EST04", "Programming in C", 4, 40),
    Course("A205PCT05", "Discrete Mathematics", 4, 40),
    Course("A205EST06", "Engineering Entrepreneurship & IPR", 3, 60),
    Course("A205HWT07", "Health and Wellness", 0, 50),
    Course("A205ESL08", "IT Workshop", 1, 50),

)
internal val Entry.due get()=kind in setOf("deadline","assignment","lab","submission","exam")
internal fun Agenda.visible():List<Entry>{
    val holidays=entries.filter{it.kind=="holiday"&&!it.done}.map{it.date}.toSet()
    return entries.filterNot{it.kind=="academic"||it.kind in listOf("class","predicted")&&it.date in holidays}
}

internal fun Course.record(rows:List<Entry>)=rows.find{it.kind=="academic"&&it.subject==code}
internal fun fields(row:Entry?)=row?.title.orEmpty().split('|').let{parts->List(6){parts.getOrNull(it).orEmpty()}}
internal fun Course.valid(v:List<String>):Boolean {
    val limits=listOf(0,9999,9999,9999,cia,if(weight==0)0 else 100-cia)
    if((1..5).any{v[it].isNotEmpty() && (v[it].toIntOrNull()?:-1) !in 0..limits[it]}) return false
    val attended=v[1].toIntOrNull()?:0
    return v[1].isBlank()==v[2].isBlank() && attended<=(v[2].toIntOrNull()?:0) && (v[3].toIntOrNull()?:0)<=attended
}
internal fun Course.points(v:List<String>):Double? {
    if(weight==0||!valid(v))return null
    val exam=v[5].toIntOrNull()?:return null
    val total=(v[4].toIntOrNull()?:return null)+exam
    return when {
        exam*5<2*(100-cia)||total<50 -> 0.0
        total>=90 -> 10.0
        else -> 5.5+(total-50)/5*0.5
    }
}
// Linways PRINT table: serial, subject, attended (includes duty), held, duty, two percentages.
internal fun Course.reportHours(line:String):List<String>?{
    val cells=line.trim().split('\t').map{it.trim()}
    if(cells.size!=7 || cells[0].toIntOrNull()==null)return null
    if(!cells[1].contains(code,true)&&!cells[1].equals(name,true))return null
    val hours=cells.subList(2,5)
    if(hours.any{it.toIntOrNull()==null})return null
    return hours.takeIf{valid(listOf("")+it+listOf("",""))}
}

internal fun Agenda.forecast(code:String,topics:List<String>,now:java.time.LocalDateTime):List<Entry>{
    val slots=visible().filter{e->
        e.kind=="class"&&!e.done&&e.subject==code&&java.time.LocalDateTime.parse(e.date+"T"+e.time)>now&&
        entries.none{it.subject==code&&it.date==e.date&&it.time==e.time&&it.kind in listOf("predicted","confirmed")}
    }.distinctBy{it.date to it.time}
    return slots.zip(topics){slot,topic->Entry(topic,slot.date,slot.time,kind="predicted",subject=code)}
}

internal fun attendance(v:List<String>):String {
    val n=v[2].toIntOrNull()?:0
    val p=v[1].toIntOrNull()?:0
    if(n<=0)return "Attendance pending"
    val gap=3*n-4*p
    return String.format(Locale.ROOT,"%.1f%%   ·   ",100.0*p/n)+
        if(gap>0)"Attend next $gap h to reach 75%" else "75% buffer  ${-gap/3} h"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Semester(data:Study,close:()->Unit,commit:Commit) {
    var index by remember{mutableIntStateOf(0)}
    val c=semester[index]
    val rows=data.agenda.entries
    ModalBottomSheet(onDismissRequest=close,sheetState=rememberModalBottomSheetState(skipPartiallyExpanded=true)){
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(20.dp),
            verticalArrangement=Arrangement.spacedBy(10.dp)){
            Text("AISAT   /   CSE 2026   ·   S2",style=MaterialTheme.typography.titleLarge)
            Row(Modifier.horizontalScroll(rememberScrollState())){
                semester.forEachIndexed{i,s->FilterChip(i==index,{index=i},{Text(s.code)},Modifier.padding(end=6.dp))}
            }
            key(index){
                val old=remember{c.record(rows)}
                var v by remember{mutableStateOf(fields(old))}
                Text(c.name,style=MaterialTheme.typography.titleMedium)
                Text("${maxOf(1,c.weight)} credits   ·   "+if(c.weight==0)"Outside SGPA" else "Projected GP  ${c.points(v)?:"—"}")
                val grades=semester.mapNotNull{s->s.points(if(s==c)v else fields(s.record(rows)))?.times(s.weight)}
                Text(if(grades.size==7)String.format(Locale.ROOT,"Projected SGPA   %.2f / 10",grades.sum()/22) else "SGPA   ·   ${grades.size}/7 graded courses entered")
                Text("Assumes exam eligibility. Enter credited hours including duty leave once.")
                var importing by remember{mutableStateOf(false)}
                TextButton(onClick={importing=!importing}){Text("Paste a Linways attendance row")}
                if(importing){
                    var report by remember{mutableStateOf("")}
                    OutlinedTextField(report,{report=it.take(800)},label={Text("7 tab-separated cells including course")})
                    val hours=c.reportHours(report)
                    if(hours==null)Text("Match the selected subject and include the serial number and both percentages.")
                    else OutlinedButton(onClick={
                        v=listOf(v.first())+hours+v.drop(4)
                        importing=false
                    }){Text("Use ${hours[0]} of ${hours[1]} h · ${hours[2]} duty")}
                }
                val labels=listOf("Faculty","Attended","Held","Duty leave","CIA / ${c.cia}","Expected ESE / ${100-c.cia}")
                for(group in listOf(listOf(0),listOf(1,2,3),if(c.weight==0)listOf(4) else listOf(4,5))){
                    Row(horizontalArrangement=Arrangement.spacedBy(6.dp)){
                        group.forEach{i->OutlinedTextField(v[i],{raw->
                            v=v.toMutableList().apply{set(i,if(i==0)raw.filterNot{it=='|'||it.isISOControl()}.take(48) else raw.filter{it in '0'..'9'}.take(4))}
                        },Modifier.weight(1f),singleLine=true,label={Text(labels[i])})}
                    }
                }
                Text(if(c.valid(v))attendance(v) else "Check hours and mark limits.")
                Row(horizontalArrangement=Arrangement.spacedBy(8.dp)){
                    for(present in listOf(true,false))OutlinedButton(onClick={
                        v=v.toMutableList().apply{
                            set(2,((v[2].toIntOrNull()?:0)+1).toString())
                            set(1,((v[1].toIntOrNull()?:0)+if(present)1 else 0).toString())
                        }
                    }){Text(if(present)"+ Attended" else "+ Missed")}
                }
                Button(enabled=c.valid(v)&&old==c.record(rows),onClick={
                    val row=Entry(v.joinToString("|"),LocalDate.now().toString(),"00:00",
                        id="2050000000000000000000000000000$index",rev=(old?.rev?:0L)+1,kind="academic",subject=c.code,done=true)
                    commit("Course saved"){s->
                        check(c.record(s.agenda.entries)==old)
                        s.copy(agenda=s.agenda.merge(Agenda(listOf(row))))
                    }
                    close()
                }){Text("Save course")}
                if(old!=c.record(rows))Text("Updated elsewhere. Reopen this course.")
                Materials(c)
                var plan by remember{mutableStateOf("")}
                Text("Predict coverage from a subject planner")
                OutlinedTextField(plan,{plan=it.take(2000)},label={Text("Next topics, one per class")},minLines=2)
                val topics=plan.lines().map{it.trim()}.filter{it.isNotEmpty()}
                if(topics.isNotEmpty()){
                    if(topics.any{it.length>80||it.any{ch->ch.isISOControl()}})Text("Use 1–80 characters per topic.")
                    else{
                        val predicted=remember(topics,rows){data.agenda.forecast(c.code,topics,java.time.LocalDateTime.now())}
                        predicted.forEach{Text("Estimate  ·  "+it.date+"  "+it.time+"  "+it.title)}
                        if(predicted.size!=topics.size)Text("Add enough upcoming S2 classes first.")
                        else Button(enabled=fields(old)==v,onClick={
                            commit("Predictions added"){s->
                                check(s.agenda==data.agenda)
                                s.copy(agenda=s.agenda.merge(Agenda(predicted)))
                            }
                            close()
                        }){Text("Add predictions")}
                        if(fields(old)!=v)Text("Save course edits before adding predictions.")
                        Text("Edit a prediction to Confirmed topic after the lecture.")
                    }
                }
                Text("Next classes   ·   Syllabus modules pending")
                data.agenda.visible().filter{it.kind=="class"&&it.subject==c.code&&it.date>=LocalDate.now().toString()}.take(5).forEach{Text("${it.date}   ${it.time}   ${it.title}")}
            }
        }
    }
}

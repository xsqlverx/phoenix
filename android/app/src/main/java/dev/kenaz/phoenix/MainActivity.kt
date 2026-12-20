package dev.kenaz.phoenix

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.*
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.*
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import java.util.Locale
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import androidx.activity.compose.BackHandler
import androidx.compose.ui.platform.LocalContext
import android.app.DatePickerDialog
import androidx.compose.animation.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.abs
import kotlin.math.sin

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val report = (application as PhoenixApplication).report
        val details = runCatching { report.readText() }.getOrNull()
        if (!details.isNullOrBlank()) {
            val panel = android.widget.LinearLayout(this).apply {
                orientation = android.widget.LinearLayout.VERTICAL
                setPadding(48, 96, 48, 96)
            }
            panel.addView(android.widget.TextView(this).apply {
                text = "Phoenix 0.4.3 closed unexpectedly\n\n$details\n\nThis report stays on your device."
                textSize = 17f
                setTextIsSelectable(true)
            })
            panel.addView(android.widget.Button(this).apply {
                text = "Retry calendar"
                setOnClickListener { if (report.delete()) recreate() }
            })
            setContentView(android.widget.ScrollView(this).apply { addView(panel) })
            return
        }
        enableEdgeToEdge(SystemBarStyle.dark(0), SystemBarStyle.dark(0))
        setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = Color(0xffc69aff),onPrimary=Color(0xff29054d),secondaryContainer=Color(0xff5714b1),surface=Color(0xff141019))) {
                CompositionLocalProvider(LocalContentColor provides Color.White) { StudyApp() }
            }
        }
    }
}

private data class Page(val name:String,val icon:String)
private val pages = listOf(
    Page("Today", "M3 10 12 3l9 7v9a2 2 0 0 1-2 2h-5v-7h-4v7H5a2 2 0 0 1-2-2Z"),
    Page("Calendar", "M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2ZM7 3v4m10-4v4M3 10h18M8 15h2m4 0h2"),
    Page("Library", "M4 4v16M8 4v16m4-15 4-1 3 15-4 1z"),
    Page("Review", "M4 11a8 8 0 1 1 2 6M4 5v6h6m-1 1 2 2 4-4")
)
private val muted = Color(0xffcdc6d9)
private val capsule = RoundedCornerShape(50)
private val rim = Brush.linearGradient(listOf(Color(0x98ffffff), Color(0x18ffffff), Color(0x60e5d2ff)))

@Composable
internal fun Phoenix(data:Study,now:LocalDateTime,busy:Boolean,commit:Commit,editorCommit:EditorCommit) {
    var active by rememberSaveable { mutableIntStateOf(1) }
    var selected by rememberSaveable { mutableStateOf(now.toLocalDate().toEpochDay()) }
    var devices by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }
    var edit by remember { mutableStateOf<Entry?>(null) }
    val status by Link.status.collectAsState()
    val date=LocalDate.ofEpochDay(selected)
    var semesterOpen by rememberSaveable { mutableStateOf(false) }
    if(semesterOpen){
        Semester(data,now,busy,{semesterOpen=false},commit)
        return
    }
    val rows=remember(data.agenda){data.agenda.visible()}
    val today=now.toLocalDate()
    val pending=remember(rows){rows.filterNot{it.done||it.kind in listOf("confirmed","holiday")}}
    val context=LocalContext.current
    BackHandler(enabled=active!=0){active=0}
    BoxWithConstraints(Modifier.fillMaxSize().background(Color.Black).safeDrawingPadding()){
        val bottom=if(maxHeight<590.dp)12.dp else 26.dp
        val width=minOf(308.dp,maxWidth*if(maxWidth<350.dp).86f else .76f)
        Waves(width,bottom,data.motion)
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Transparent,Color.Black.copy(alpha=if(active==0).13f else .72f),Color.Transparent))))
        Column(Modifier.fillMaxSize().padding(horizontal=20.dp).padding(bottom=bottom+78.dp)){
            Row(Modifier.fillMaxWidth().padding(top=10.dp),verticalAlignment=Alignment.CenterVertically){
                Glyph("M1 4l12 8 3 8 3-8 12-8-5 10-10 14L6 14zM16 3l3 5-3 7-3-7z",Color(0xffc198ff),true)
                Text("PHOENIX",Modifier.weight(1f).padding(start=8.dp),fontSize=12.sp,fontWeight=FontWeight.SemiBold,letterSpacing=1.7.sp)
                TextButton(onClick={semesterOpen=true}){Text("S2")}
                TextButton(onClick={devices=true}){
                    Text(if(data.host.isEmpty()) "Devices" else status.substringBefore(" ·"),maxLines=1,color=Color(0xffd5baff))
                }
            }
            AnimatedContent(active,Modifier.fillMaxSize(),transitionSpec={
                (fadeIn(tween(225))+slideInHorizontally(tween(250)){if(targetState>initialState)it/7 else -it/7}) togetherWith fadeOut(tween(120))
            }, label="Pages"){page->
                val focus=if(page==0)today else date
                val title=when(page){
                    0->when(now.hour){in 0..11->"Good morning";in 12..16->"Good afternoon";else->"Good evening"}
                    1->focus.format(DateTimeFormatter.ofPattern("MMMM d"))
                    2->"Library"
                    else->"Review"
                }
                Column(Modifier.fillMaxSize()){
                    Row(Modifier.fillMaxWidth().padding(top=12.dp),verticalAlignment=Alignment.CenterVertically){
                        Text(title,Modifier.weight(1f).clickable(enabled=page==1) {
                            DatePickerDialog(context,{_,y,m,d->selected=LocalDate.of(y,m+1,d).toEpochDay()},date.year,date.monthValue-1,date.dayOfMonth).show()
                        },fontSize=if(page==0)36.sp else 38.sp,lineHeight=42.sp,letterSpacing=(-1.5).sp,fontWeight=FontWeight.Light)
                        if(page==1){
                            TextButton(onClick={selected-=7},modifier=Modifier.width(44.dp),contentPadding=PaddingValues(0.dp)){Text("‹",fontSize=26.sp)}
                            TextButton(onClick={selected+=7},modifier=Modifier.width(44.dp),contentPadding=PaddingValues(0.dp)){Text("›",fontSize=26.sp)}
                        }
                    }
                    if(page==1) {
                        val monday=selected-date.dayOfWeek.value+1
                        var drag by remember{mutableFloatStateOf(0f)}
                        AnimatedContent(monday,Modifier.fillMaxWidth().pointerInput(Unit){
                            detectHorizontalDragGestures(onDragStart={drag=0f},onDragEnd={
                                if(abs(drag)>44.dp.toPx())selected+=if(drag<0)7 else -7
                            }){change,dx->change.consume();drag+=dx}
                        },transitionSpec={
                            (slideInHorizontally(tween(240)){if(targetState>initialState)it else -it}+fadeIn()) togetherWith fadeOut(tween(140))
                        },label="Week"){start->
                            Row(Modifier.fillMaxWidth().padding(vertical=18.dp)){
                                repeat(7){i->
                                    val d=LocalDate.ofEpochDay(start+i)
                                    val pick=d==date
                                    val bg by animateColorAsState(if(pick) Color(0xff6f17e2) else Color.Transparent,label="Day")
                                    Column(Modifier.weight(1f).clip(RoundedCornerShape(20.dp)).background(bg).clickable{selected=d.toEpochDay()}.padding(vertical=11.dp),horizontalAlignment=Alignment.CenterHorizontally){
                                        Text(d.dayOfWeek.name.take(3),fontSize=10.sp,color=if(pick)Color.White else muted)
                                        Text(d.dayOfMonth.toString(),fontSize=18.sp,color=if(!pick&&d==today)Color(0xffccacff) else Color.White)
                                    }
                                }
                            }
                        }
                    } else {
                        Text(when(page){
                            0->today.format(DateTimeFormatter.ofPattern("EEEE, MMMM d"))+"  ·  "+now.format(hm)
                            2->"${rows.map{it.subject}.filter{it.isNotEmpty()}.distinct().size} subjects  ·  ${rows.size} sessions"
                            else->"${pending.count{it.due}} deadlines  ·  ${pending.size} remaining"
                        },Modifier.padding(top=8.dp,bottom=24.dp),color=muted)
                    }
                    val list=when(page){
                        0->rows.filter{it.date==today.toString()}
                        1->rows.filter{it.date==focus.toString()}
                        2->rows.sortedBy{it.subject.ifEmpty{"~"}}
                        else->pending.sortedBy{!it.due}
                    }
                    val marker=if(page<2&&focus==today)list.indexOfFirst{it.time>=now.format(hm)}.let{if(it<0)list.size else it} else -1
                    Row(Modifier.fillMaxWidth().padding(bottom=10.dp),horizontalArrangement=Arrangement.SpaceBetween,verticalAlignment=Alignment.CenterVertically){
                        Caption(when(page){0->"Today";1->focus.dayOfWeek.name;2->"By subject";else->"Due first"})
                        if(page==1) Text("Today",Modifier.clickable{selected=today.toEpochDay()}.padding(6.dp),color=Color(0xffe3cdff))
                        else Text("${list.count{!it.done}} left",color=muted,fontSize=13.sp)
                    }
                    key(page,focus){
                        LazyColumn(verticalArrangement=Arrangement.spacedBy(11.dp),contentPadding=PaddingValues(bottom=84.dp)){
                            if(page==0 || page==3){
                                pending.filter{it.due}.take(if(page==0)2 else 5).forEach{e->
                                    item{
                                        val days=LocalDate.parse(e.date).toEpochDay()-today.toEpochDay()
                                        Text("${e.kind.uppercase()}  ·  ${e.title}  /  "+when{
                                            days<0->"${-days}d overdue"
                                            days==0L->"Today ${e.time}"
                                            else->"In ${days}d"
                                        },Modifier.clickable{selected=LocalDate.parse(e.date).toEpochDay();active=1}.padding(6.dp),color=Color(0xffd5baff))
                                    }
                                }
                            }
                            if(page==0){
                                val next=pending.firstOrNull{it.date>today.toString()||it.date==today.toString()&&it.time>=now.format(hm)}
                                if(next!=null) item{
                                    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(Brush.linearGradient(listOf(Color(0xb96f17e2),Color(0xe21f102f)))).clickable{selected=LocalDate.parse(next.date).toEpochDay();active=1}.padding(21.dp)){
                                        Caption("Up next   /   "+next.time)
                                        Text(next.title,Modifier.padding(top=10.dp),fontSize=23.sp,fontWeight=FontWeight.Medium)
                                        Text(next.date+"   ·   "+next.subject+"   →",Modifier.padding(top=6.dp),color=muted)
                                    }
                                }
                            }
                            itemsIndexed(list,key={_,e->e.id}){i,e->
                                if(i==marker) NowLine(now)
                                if(page==2&&(i==0||list[i-1].subject!=e.subject))Caption(e.subject.ifBlank{"Personal"})
                                Session(e,page>=2,busy,{edit=e;adding=true}){
                                    commit(""){old->
                                        val current=old.agenda.entries.first{it.id==e.id}
                                        old.copy(agenda=old.agenda.merge(Agenda(listOf(current.toggle()))))
                                    }
                                }
                            }
                            if(marker==list.size)item{NowLine(now)}
                            if(list.isEmpty())item{
                                Text(if(page==3)"You're caught up." else "No sessions yet",Modifier.padding(top=24.dp),fontSize=24.sp,fontWeight=FontWeight.Light)
                                TextButton(onClick={adding=true}){Text("Add a study session  →")}
                            }
                        }
                    }
                }
            }
        }
        FloatingActionButton(onClick={edit=null;adding=true},modifier=Modifier.align(Alignment.BottomEnd).padding(end=20.dp,bottom=bottom+82.dp),
            shape=CircleShape,containerColor=Color(0xff6f17e2),contentColor=Color.White){
            Text("+",fontSize=30.sp,fontWeight=FontWeight.Light)
        }
        Dock(active,Modifier.align(Alignment.BottomCenter).padding(bottom=bottom).width(width)){active=it}
    }
    if(devices) Devices(data,busy,{devices=false},commit)
    if(adding) Editor(data,if(active==1)date else today,edit,{adding=false;edit=null},editorCommit)
}

@Composable
private fun NowLine(now:LocalDateTime) {
    Row(Modifier.padding(vertical=7.dp),verticalAlignment=Alignment.CenterVertically){
        Caption(now.format(hm)+" · Now")
        HorizontalDivider(Modifier.padding(start=10.dp),color=Color(0xffac6fff))
    }
}

@Composable
private fun Session(e:Entry,showDate:Boolean,busy:Boolean,edit:()->Unit,toggle:()->Unit){
    var expanded by remember(e.id){mutableStateOf(false)}
    val tint=when(e.kind){"class"->Color(0xffc3a0ff);"deadline"->Color(0xffffab97);else->Color(0xff73dfc4)}
    val opacity by animateFloatAsState(if(e.done).6f else 1f,label="Complete")
    Row(Modifier.fillMaxWidth().alpha(opacity),verticalAlignment=Alignment.CenterVertically){
        Column(Modifier.width(57.dp)){
            if(showDate)Text(e.date.takeLast(5),fontSize=12.sp,color=muted)
            Text(e.time,fontSize=13.sp,fontFamily=FontFamily.Monospace,color=muted)
        }
        val shape=RoundedCornerShape(21.dp)
        Row(Modifier.weight(1f).clip(shape).background(Color(0xee100e16))
            .background(Brush.linearGradient(listOf(tint.copy(alpha=.16f),Color.Transparent)))
            .border(1.dp,tint.copy(alpha=.18f),shape).clickable{expanded=!expanded}.animateContentSize().padding(vertical=13.dp),
            verticalAlignment=Alignment.CenterVertically){
            Box(Modifier.size(3.dp,30.dp).background(tint))
            Column(Modifier.weight(1f).padding(start=14.dp)){
                Text(listOf(e.kind.ifBlank{"Task"},e.subject).filter{it.isNotBlank()}.joinToString(" · ").uppercase(),fontSize=11.sp,color=tint)
                Text(e.title,fontSize=17.sp,modifier=Modifier.padding(top=4.dp),
                    textDecoration=if(e.done)androidx.compose.ui.text.style.TextDecoration.LineThrough else null)
                if(expanded){
                    Text(e.date+"  ·  "+e.time+(if(e.kind=="class")"   ·   ${e.minutes} min" else ""),color=muted,fontSize=13.sp)
                    TextButton(onClick=edit){Text("Edit session  →")}
                }
            }
            val check by animateColorAsState(if(e.done)Color(0xff6f17e2) else Color.Transparent,label="Checked")
            Box(Modifier.size(48.dp).toggleable(e.done,enabled=!busy,role=Role.Checkbox){toggle()},contentAlignment=Alignment.Center){
                Box(Modifier.size(25.dp).background(check,CircleShape).border(1.dp,Color(0x66ffffff),CircleShape),contentAlignment=Alignment.Center){
                    androidx.compose.animation.AnimatedVisibility(visible=e.done,enter=scaleIn()+fadeIn(),exit=scaleOut()+fadeOut()){Text("✓")}
                }
            }
        }
    }
}

@Composable
private fun Caption(value: String, tint: Color = Color(0xffddc6ff)) {
    Text(value.uppercase(Locale.ENGLISH), fontSize = 12.sp, letterSpacing = 1.sp,
        fontFamily = FontFamily.Monospace, color = tint)
}

@Composable
internal fun Glyph(data: String, tint: Color, logo: Boolean = false) {
    val path = remember(data) { PathParser().parsePathString(data).toPath() }
    Canvas(Modifier.size(if (logo) 25.dp else 22.dp)) {
        scale(size.width / (if (logo) 32f else 24f), pivot = Offset.Zero) {
            drawPath(path, tint, style = if (logo) Fill else Stroke(1.65f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

@Composable
private fun Dock(active: Int, modifier: Modifier, select: (Int) -> Unit) {
    val position by animateFloatAsState(active.toFloat(), tween(420, easing = CubicBezierEasing(.2f,.72f,.24f,1f)), label = "Lens")
    Box(modifier.clip(capsule).background(Brush.linearGradient(listOf(Color(0x22ffffff),
        Color.Transparent, Color(0x20e7d3ff)))).border(1.dp, rim, capsule).padding(5.dp)) {
        Box(Modifier.fillMaxWidth(.25f).height(54.dp).graphicsLayer {
            translationX = position * size.width
            val stretch = sin(abs(position - active).coerceAtMost(1f) * Math.PI).toFloat()
            scaleX = 1f + .23f * stretch
            scaleY = 1f - .13f * stretch
        }.clip(capsule).background(Brush.linearGradient(listOf(Color(0x48ffffff),
            Color(0x10ffffff), Color(0x28ffffff)))).drawBehind {
            drawRect(Brush.radialGradient(listOf(Color(0x99bb85ff), Color.Transparent),
                Offset(size.width / 2, size.height * 1.25f), size.height * .74f))
        }.border(1.dp, rim, capsule))
        Row(Modifier.fillMaxWidth().selectableGroup()) {
            pages.forEachIndexed { index, page ->
                val selected = active == index
                val tint = if (selected) Color.White else Color(0xffd3cae1)
                val zoom by animateFloatAsState(if (selected) 1.07f else 1f, spring(.42f, 450f), label = "Icon")
                Column(Modifier.weight(1f).height(54.dp).clip(capsule)
                    .selectable(selected, role = Role.Tab) { select(index) },
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    Box(Modifier.graphicsLayer { scaleX = zoom; scaleY = zoom }) { Glyph(page.icon, tint) }
                    Text(page.name, Modifier.padding(top = 4.dp), fontSize = 11.sp, lineHeight = 13.sp,
                        fontWeight = FontWeight.Medium, color = tint, maxLines = 1)
                }
            }
        }
    }
}

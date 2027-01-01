package dev.kenaz.phoenix

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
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
    val activeRows=entries.filterNot{it.deleted}
    val holidays=activeRows.filter{it.kind=="holiday"&&!it.done}.map{it.date}.toSet()
    return activeRows.filterNot{it.kind=="academic"||it.kind in listOf("class","predicted")&&it.date in holidays}
}

internal fun Course.record(rows:List<Entry>)=rows.find{!it.deleted&&it.kind=="academic"&&it.subject==code}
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
private val courseId=Regex("""(?i)\bA\d{3}[A-Z]{3}\d{2}\b""")
private val percentage=Regex("""(?:100(?:\.0+)?|\d{1,2}(?:\.\d+)?)\s*%?""")
private fun compactName(s:String)=s.lowercase().filter{it.isLetterOrDigit()}

internal fun Course.reportHours(line:String):List<String>?{
    val text=line.trim().replace('\u00a0',' ')
    val cells=when{
        '\t' in text->text.split('\t')
        ';' in text->text.split(';')
        ',' in text->text.split(',')
        else->{
            val parts=text.split(Regex("""\s+"""))
            if(parts.size<7)return null
            listOf(parts.first(),parts.drop(1).dropLast(5).joinToString(" "))+parts.takeLast(5)
        }
    }.map{it.trim().removeSurrounding("\"").trim()}
    if(cells.size!=7 || cells[0].toIntOrNull()==null)return null
    val codes=courseId.findAll(cells[1]).map{it.value.uppercase()}.toSet()
    if(codes.isNotEmpty()){
        if(codes!=setOf(code))return null
    }else if(compactName(cells[1])!=compactName(name))return null
    if(cells.takeLast(2).any{!percentage.matches(it)&&it !in listOf("-","—","N/A")})return null
    val hours=cells.subList(2,5).map{it.toIntOrNull()?.toString()?:return null}
    return hours.takeIf{valid(listOf("")+it+listOf("",""))}
}

internal fun attendanceRows(text:String):Map<Int,List<String>>{
    val lines=text.lineSequence().filter{it.isNotBlank()}.toList()
    return semester.mapIndexedNotNull{i,c->
        lines.mapNotNull(c::reportHours).distinct().singleOrNull()?.let{i to it}
    }.toMap()
}

internal fun orderedTopics(text:String)=text.lineSequence()
    .map{it.trim().replaceFirst(Regex("""^(?:[•●▪*-]|\d{1,3}[.)])\s+"""),"").replace(Regex("""\s+""")," ")}
    .filter{it.isNotBlank()}.toList()

internal fun Agenda.forecast(code:String,topics:List<String>,now:LocalDateTime):List<Entry>{
    val slots=visible().filter{e->
        e.kind=="class"&&!e.done&&e.subject==code&&LocalDateTime.parse(e.date+"T"+e.time)>now&&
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

private val soft = PhoenixPalette.TextSecondary
private val sky = PhoenixPalette.Sky
private val amber = PhoenixPalette.Amber
private val amberCream = PhoenixPalette.AmberCream
private val skyDeep = PhoenixPalette.SkyDeep
private val panel = PhoenixPalette.CardShape
private val pill = PhoenixPalette.PillShape
private val glass = PhoenixPalette.CardGlass
private val edge = PhoenixPalette.Line
private val names = listOf("Mathematics II", "Physics", "Foundations of Computing", "Programming in C",
    "Discrete Mathematics", "Entrepreneurship & IPR", "Health and Wellness", "IT Workshop")
private val symbols = listOf("∫", "λ", "⌘", "{ }", "∩", "↗", "♡", "⌁")
private val order = listOf(3,4,1,0,2,5,7,6)

internal data class Hours(val present:Int, val held:Int) {
    val gap get() = 3*held - 4*present
    val ratio get() = if(held==0) 0f else present.toFloat()/held
    val hint get() = when {
        held==0 -> "No hours logged"
        gap>0 -> "Attend next ${gap} h to reach 75%"
        else -> "$present of $held hours"
    }
    fun logged(v:List<String>,attended:Boolean) = v.toMutableList().apply {
        require(held<9999)
        set(1,(present+if(attended)1 else 0).toString())
        set(2,(held+1).toString())
    }.toList()
}

internal fun hoursOf(v:List<String>) = Hours(v[1].toIntOrNull()?:0,v[2].toIntOrNull()?:0)

internal fun Study.saveAcademic(index:Int,old:Entry?,v:List<String>,stamp:String=java.util.UUID.randomUUID().toString().replace("-","")):Study {
    val course=semester[index]
    require(course.valid(v) && course.record(agenda.entries)==old)
    val row=Entry(v.joinToString("|"),LocalDate.now().toString(),"00:00",
        id="2050000000000000000000000000000$index",stamp=stamp,rev=(old?.rev?:0L)+1,
        kind="academic",subject=course.code,done=true)
    return copy(agenda=agenda.merge(Agenda(listOf(row))))
}

private fun Modifier.reveal(progress:State<Float>, delay:Float=0f)=graphicsLayer {
    val t=((progress.value-delay)/.62f).coerceIn(0f,1f)
    val remaining=(1f-t)*(1f-t)*(1f-t)
    alpha=1f-remaining
    translationY=18.dp.toPx()*remaining
}

@Composable
private fun Meter(h:Hours,height:Int,motion:Boolean) {
    val fraction=animateFloatAsState(h.ratio.coerceIn(0f,1f),tween(if(motion)380 else 0),label="Hours")
    val tint=animateColorAsState(if(h.gap>0)amber else sky,tween(if(motion)260 else 0),label="Attendance threshold")
    Canvas(Modifier.fillMaxWidth().height(height.dp).clip(pill).background(Color(0x1AEBF0F8))){
        val width=size.width*fraction.value
        if(width>0f)drawRoundRect(tint.value,size=Size(width,size.height),cornerRadius=CornerRadius(size.height/2))
    }
}

@Composable
private fun WaveLayer(modifier:Modifier,active:Boolean){
    val drift=if(active){
        rememberInfiniteTransition(label="S2 wave").animateFloat(
            initialValue=0f,targetValue=1f,
            animationSpec=infiniteRepeatable(tween(4600,easing=FastOutSlowInEasing),RepeatMode.Reverse),
            label="Wave drift")
    }else null
    Box(modifier.graphicsLayer {
        val t=drift?.value?:0f
        transformOrigin=TransformOrigin(.75f,.55f)
        scaleX=1f+.10f*t
        scaleY=1f+.14f*t
        rotationZ=-3f*t
        translationY=-8.dp.toPx()*t
    }.semesterWave())
}

@Composable
private fun Score(value:String,motion:Boolean,size:Int,modifier:Modifier=Modifier,tint:Color=PhoenixPalette.TextPrimary){
    AnimatedContent(value,modifier,transitionSpec={
        if(!motion) (EnterTransition.None togetherWith ExitTransition.None).using(null)
        else (fadeIn(tween(190))+slideInVertically(tween(240)){it/4}) togetherWith
            (fadeOut(tween(110))+slideOutVertically(tween(160)){-it/4})
    },label="Academic value"){number->
        Text(number,fontSize=size.sp,fontWeight=FontWeight.Light,color=tint,
            letterSpacing=if(size==48)(-2).sp else 0.sp)
    }
}

private fun Modifier.semesterWave()=drawWithCache {
    val x=size.width/392f
    val y=size.height/185f
    val lines=List(48){i->Path().apply{
        moveTo(40*x,(132+i*.66f)*y)
        cubicTo(168*x,(101+i*2.1f)*y,198*x,(230-i*2.5f)*y,263*x,(100+i*.83f)*y)
        cubicTo(328*x,(-30+i*4.16f)*y,351*x,(34+i*3.5f)*y,426*x,(90-i*1.3f)*y)
    }}
    val glow=Brush.radialGradient(listOf(skyDeep.copy(alpha=.30f),Color.Transparent),
        Offset(size.width*.92f,size.height*.45f),size.width*.56f)
    val ink=Brush.horizontalGradient(0f to Color.Transparent,.42f to skyDeep,
        .74f to sky,1f to amberCream,startX=40*x,endX=426*x)
    val pen=Stroke(width=1.1f*x)
    onDrawBehind {
        drawRect(glow)
        lines.forEachIndexed{i,path->
            drawPath(path,ink,alpha=.16f+.46f*kotlin.math.sin(i*.065f),style=pen)
        }
    }
}

@Composable
internal fun Semester(
    data:Study,
    now:LocalDateTime,
    busy:Boolean,
    selectedCourse:Int,
    onSelectCourse:(Int)->Unit,
    close:()->Unit,
    commit:Commit
){
    val scroll=rememberLazyListState()
    val motion=data.motion && android.animation.ValueAnimator.areAnimatorsEnabled()
    val entry=remember{Animatable(if(motion)0f else 1f)}
    LaunchedEffect(motion){
        if(motion)entry.animateTo(1f,tween(530,easing=LinearEasing)) else entry.snapTo(1f)
    }
    val intro=entry.asState()
    val headerVisible by remember{derivedStateOf{scroll.firstVisibleItemIndex==0}}
    val rows=data.agenda.entries
    val records=remember(rows){semester.map{fields(it.record(rows))}}
    val grades=remember(records){semester.mapIndexedNotNull{i,c->c.points(records[i])?.times(c.weight)}}
    fun back(){if(selectedCourse<0)close() else onSelectCourse(-1)}
    BackHandler{back()}

    AnimatedContent(selectedCourse,Modifier.fillMaxSize(),transitionSpec={
        if(!motion) (EnterTransition.None togetherWith ExitTransition.None).using(null)
        else {
            val direction=if(targetState<0)-1 else 1
            (fadeIn(tween(220))+slideInHorizontally(tween(310)){direction*it/6}) togetherWith
                (fadeOut(tween(160))+slideOutHorizontally(tween(230)){-direction*it/10})
        }
    },label="Subject"){index->
        if(index<0){
            LazyColumn(state=scroll,contentPadding=PaddingValues(bottom=112.dp)){
                item{
                    Box(Modifier.fillMaxWidth().clip(panel).reveal(intro)){
                        WaveLayer(Modifier.matchParentSize(),motion && headerVisible && selectedCourse<0)
                        Column(Modifier.fillMaxWidth().padding(20.dp,16.dp)){
                            Text("S2 Pulse",fontSize=30.sp,fontWeight=FontWeight.Light,letterSpacing=(-1.2).sp,color=PhoenixPalette.TextPrimary)
                            Text("AISAT · CSE 2026",color=soft,fontSize=12.sp,fontFamily=FontFamily.Monospace)
                            Spacer(Modifier.height(18.dp))
                            Row(verticalAlignment=Alignment.Bottom){
                                Score(if(grades.size==7)String.format(Locale.ROOT,"%.2f",grades.sum()/22) else "—",motion,48)
                                Text("  / 10",Modifier.padding(bottom=8.dp),color=soft)
                            }
                            Text(if(grades.size==7)"Projected SGPA" else "Projected SGPA · ${grades.size}/7 graded",
                                color=soft,fontSize=12.sp)
                        }
                    }
                }
                item{
                    Row(Modifier.fillMaxWidth().reveal(intro,.07f).padding(vertical=12.dp),verticalAlignment=Alignment.CenterVertically){
                        Text("Subjects",Modifier.weight(1f),fontSize=17.sp,fontWeight=FontWeight.Medium,color=PhoenixPalette.TextPrimary)
                        Text("75% RULE",color=sky,fontSize=10.5.sp,fontFamily=FontFamily.Monospace)
                    }
                }
                items(order.size){n->
                    val i=order[n]
                    val h=hoursOf(records[i])
                    Row(Modifier.fillMaxWidth().reveal(intro,.1f+n*.04f).clickable{onSelectCourse(i)}.padding(vertical=12.dp),
                        horizontalArrangement=Arrangement.spacedBy(12.dp),verticalAlignment=Alignment.CenterVertically){
                        val shape=RoundedCornerShape(14.dp)
                        Box(Modifier.size(40.dp).background(glass,shape).border(1.dp,edge,shape),contentAlignment=Alignment.Center){
                            Text(symbols[i],fontSize=18.sp,color=sky)
                        }
                        Column(Modifier.weight(1f)){
                            Text(names[i],fontSize=15.sp,fontWeight=FontWeight.Medium,color=PhoenixPalette.TextPrimary)
                            Text(h.hint,color=if(h.gap>0)amber else soft,fontSize=12.sp)
                        }
                        Column(Modifier.widthIn(min=48.dp),horizontalAlignment=Alignment.End){
                            Text(if(h.held==0)"—" else String.format(Locale.ROOT,"%.1f%%",100*h.ratio),
                                color=if(h.gap>0)amber else PhoenixPalette.TextPrimary,fontSize=14.sp,fontFamily=FontFamily.Monospace)
                            Spacer(Modifier.height(5.dp))
                            Box(Modifier.width(48.dp)){Meter(h,3,motion)}
                        }
                        Text("›",color=soft,fontSize=20.sp)
                    }
                    if(n<order.lastIndex)HorizontalDivider(color=PhoenixPalette.Line)
                }
            }
        }else CoursePage(index,data,now,busy,motion,{onSelectCourse(-1)},commit)
    }
}

@Composable
private fun Fact(label:String,value:String){
    Row(Modifier.fillMaxWidth().padding(vertical=14.dp),verticalAlignment=Alignment.CenterVertically){
        Text(label,Modifier.weight(1f),color=soft)
        Text(value,fontSize=16.sp,fontFamily=FontFamily.Monospace,color=PhoenixPalette.TextPrimary)
    }
    HorizontalDivider(color=edge)
}

@Composable
private fun Highlight(content:@Composable ColumnScope.()->Unit){
    Column(Modifier.fillMaxWidth().clip(panel).background(glass).border(1.dp,edge,panel).padding(18.dp),
        verticalArrangement=Arrangement.spacedBy(10.dp),content=content)
}

@Composable
private fun CoursePage(i:Int,data:Study,now:LocalDateTime,busy:Boolean,motion:Boolean,back:()->Unit,commit:Commit){
    val c=semester[i]
    val row=c.record(data.agenda.entries)
    val v=fields(row)
    val h=hoursOf(v)
    var tab by rememberSaveable{mutableIntStateOf(0)}
    var edit by remember{mutableStateOf(false)}
    var undo by remember{mutableStateOf<Pair<List<String>,String>?>(null)}
    val previous=undo

    Box(Modifier.fillMaxSize()){
        Column(Modifier.fillMaxSize()){
            Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically){
                TextButton(onClick=back){Text("‹ All subjects",color=sky)}
                Spacer(Modifier.weight(1f))
                TextButton(onClick={edit=true},enabled=!busy){Text("Edit course",color=amberCream)}
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).imePadding().padding(bottom=32.dp)){
                Text(names[i],fontSize=30.sp,lineHeight=35.sp,letterSpacing=(-1.0).sp,fontWeight=FontWeight.Light,color=PhoenixPalette.TextPrimary)
                Text("${c.code} · ${maxOf(c.weight,1)} cr"+if(v[0].isBlank())"" else " · ${v[0]}",
                    Modifier.padding(top=5.dp,bottom=18.dp),color=soft,fontSize=12.5.sp,fontFamily=FontFamily.Monospace)
                val position=animateFloatAsState(tab.toFloat(),tween(if(motion)300 else 0),label="Glass selector")
                Row(Modifier.fillMaxWidth().clip(pill).background(glass).border(1.dp,edge,pill).padding(4.dp)
                    .drawBehind {
                        val unit=size.width/3.35f
                        val progress=position.value
                        val leading=(progress+.35f*progress.coerceAtMost(1f))*unit
                        val width=(1f+.35f*(1f-progress).coerceAtLeast(0f))*unit
                        val left=if(layoutDirection==androidx.compose.ui.unit.LayoutDirection.Ltr)leading else size.width-leading-width
                        drawRoundRect(Color(0x287CC6FF),Offset(left,0f),Size(width,size.height),CornerRadius(size.height/2))
                    }){
                    listOf("Attendance","Marks","Planner").forEachIndexed{n,label->
                        Box(Modifier.weight(if(n==0)1.35f else 1f).heightIn(min=42.dp).clip(pill)
                            .clickable{tab=n}.padding(3.dp),contentAlignment=Alignment.Center){
                            Text(label,fontSize=13.sp,color=if(tab==n)PhoenixPalette.TextPrimary else soft)
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
                AnimatedContent(tab,transitionSpec={
                    if(!motion) (EnterTransition.None togetherWith ExitTransition.None).using(null)
                    else {
                        val direction=if(targetState>initialState)1 else -1
                        ((fadeIn(tween(180))+slideInHorizontally(tween(260)){direction*it/9}) togetherWith
                            (fadeOut(tween(110))+slideOutHorizontally(tween(150)){-direction*it/12}))
                            .using(SizeTransform{_,_->tween(260)})
                    }
                },label="Course section"){section->
                    Column(Modifier.fillMaxWidth()){
                        when(section){
                            0->{
                                Row(Modifier.fillMaxWidth().heightIn(min=44.dp),verticalAlignment=Alignment.CenterVertically){
                                    Text("Attendance",Modifier.weight(1f),fontSize=17.sp,color=PhoenixPalette.TextPrimary)
                                    if(previous!=null&&row?.stamp==previous.second)TextButton(enabled=!busy,onClick={
                                        commit("Hour undone"){it.saveAcademic(i,row,previous.first)}
                                    }){Text("Undo last hour",color=amberCream)}
                                }
                                Highlight{
                                    Row(verticalAlignment=Alignment.CenterVertically){
                                        Score(if(h.held==0)"—" else String.format(Locale.ROOT,"%.1f%%",100*h.ratio),
                                            motion,38,Modifier.weight(1f),if(h.gap>0)amber else PhoenixPalette.TextPrimary)
                                        Text("${h.present} / ${h.held} h",color=soft,fontFamily=FontFamily.Monospace)
                                    }
                                    Meter(h,6,motion)
                                    Text(when{
                                        h.held==0->"Enter totals in Edit course or log an hour below."
                                        h.gap>0->h.hint
                                        else->"At or above 75% · ${-h.gap/3} h buffer"
                                    },fontSize=13.5.sp,color=if(h.gap>0)amber else sky)
                                }
                                Row(Modifier.padding(vertical=16.dp),horizontalArrangement=Arrangement.spacedBy(10.dp)){
                                    listOf(true,false).forEach{attended->
                                        Box(
                                            Modifier.weight(1f).height(48.dp).clip(pill)
                                                .background(if(attended)PhoenixPalette.ActionGradient else Brush.linearGradient(listOf(PhoenixPalette.Panel2,PhoenixPalette.Panel2)))
                                                .border(1.dp,if(attended)PhoenixPalette.LineStrong else edge,pill)
                                                .clickable(enabled=!busy&&h.held<9999){
                                                    val next=h.logged(v,attended)
                                                    val stamp=java.util.UUID.randomUUID().toString().replace("-","")
                                                    undo=v to stamp
                                                    commit(""){it.saveAcademic(i,row,next,stamp)}
                                                },
                                            contentAlignment=Alignment.Center
                                        ){
                                            Text(if(attended)"+ Attended" else "+ Missed",fontWeight=FontWeight.Medium,color=Color.White)
                                        }
                                    }
                                }
                                Fact("Attended","${h.present} h")
                                Fact("Missed","${h.held-h.present} h")
                                Fact("Duty leave included",if(v[3].isBlank())"—" else "${v[3]} h")
                            }
                            1->{
                                Highlight{
                                    Text(if(c.weight==0)"Internal assessment" else "Projected grade points",color=soft)
                                    Score(if(c.weight==0)v[4].ifBlank{"—"} else c.points(v)?.toString()?:"—",motion,42)
                                }
                                Fact("Internal marks","${v[4].ifBlank{"—"}} / ${c.cia}")
                                if(c.weight>0){
                                    Fact("Expected exam marks","${v[5].ifBlank{"—"}} / ${100-c.cia}")
                                    if(c.points(v)!=null)Fact("Total","${v[4].toInt()+v[5].toInt()} / 100")
                                }
                                Text(if(c.weight==0)"Excluded from SGPA." else "Projection assumes exam eligibility.",
                                    Modifier.padding(top=16.dp),fontSize=13.sp,color=soft)
                                TextButton(onClick={edit=true},enabled=!busy){Text("Edit marks",color=sky)}
                            }
                            else->CoursePlanner(c,data,now,busy,commit)
                        }
                    }
                }
            }
        }
        if(edit)CourseEditor(i,data,busy,{edit=false},commit)
    }
}

@Composable
private fun CourseEditor(i:Int,data:Study,busy:Boolean,close:()->Unit,commit:Commit){
    val c=semester[i]
    val old=remember{c.record(data.agenda.entries)}
    var v by remember{mutableStateOf(fields(old))}
    var importing by remember{mutableStateOf(false)}
    val stale=old!=c.record(data.agenda.entries)
    val fieldColors=OutlinedTextFieldDefaults.colors(
        focusedBorderColor=sky,
        unfocusedBorderColor=edge,
        focusedLabelColor=sky,
        unfocusedLabelColor=PhoenixPalette.TextMuted,
        focusedTextColor=PhoenixPalette.TextPrimary,
        unfocusedTextColor=PhoenixPalette.TextPrimary
    )

    Box(Modifier.fillMaxSize().background(Color(0xF5030407))){
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding().padding(bottom=24.dp),
            verticalArrangement=Arrangement.spacedBy(12.dp)){
            Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.SpaceBetween,verticalAlignment=Alignment.CenterVertically){
                Text("Edit course",fontSize=24.sp,fontWeight=FontWeight.Light,color=PhoenixPalette.TextPrimary)
                TextButton(onClick=close){Text("Close",color=soft)}
            }
            Text(c.name,fontSize=16.sp,color=PhoenixPalette.TextPrimary)
            Text(c.code,color=sky,fontFamily=FontFamily.Monospace,fontSize=12.sp)
            val labels=listOf("Faculty","Attended","Held","Duty leave included","Internal / ${c.cia}","Exam / ${100-c.cia}")
            for(group in listOf(listOf(0),listOf(1,2),listOf(3),if(c.weight==0)listOf(4) else listOf(4,5))){
                Row(horizontalArrangement=Arrangement.spacedBy(10.dp)){
                    group.forEach{j->
                        OutlinedTextField(v[j],{raw->
                            v=v.toMutableList().apply{
                                set(j,if(j==0)raw.filterNot{it=='|'||it.isISOControl()}.take(48)
                                    else raw.filter{it in '0'..'9'}.take(4))
                            }
                        },Modifier.weight(1f),label={Text(labels[j])},singleLine=true,shape=RoundedCornerShape(14.dp),
                            colors=fieldColors,
                            keyboardOptions=KeyboardOptions(keyboardType=if(j==0)KeyboardType.Text else KeyboardType.Number))
                    }
                }
                if(group.first()==3){
                    Text("Include duty leave once in attended hours.",color=soft,fontSize=12.5.sp)
                    TextButton(onClick={importing=!importing}){Text(if(importing)"Close import" else "Paste Linways attendance",color=sky)}
                    if(importing){
                        var report by remember{mutableStateOf("")}
                        OutlinedTextField(report,{report=it.take(16000)},Modifier.fillMaxWidth(),
                            colors=fieldColors,
                            label={Text("Paste attendance rows")},minLines=2,maxLines=5)
                        val matches=remember(report){attendanceRows(report)}
                        Text("Only unambiguous 7-column rows appear. Check credited / held and duty hours before applying.",color=soft,fontSize=12.sp)
                        matches.forEach{(index,values)->
                            Text(names[index]+" · "+values[0]+"/"+values[1]+" h · "+values[2]+" duty",color=PhoenixPalette.TextPrimary)
                        }
                        val hours=matches[i]
                        if(hours!=null)OutlinedButton(onClick={
                            v=listOf(v.first())+hours+v.drop(4)
                            importing=false
                        }){Text("Use this course only",color=sky)}
                        if(matches.isNotEmpty() && (matches.size>1 || hours==null)){
                            val pristine=v==fields(old)
                            Button(enabled=pristine&&!busy&&!stale,onClick={
                                commit("Attendance saved"){latest->
                                    matches.entries.fold(latest){study,(index,values)->
                                        val previous=semester[index].record(data.agenda.entries)
                                        val original=fields(previous)
                                        study.saveAcademic(index,previous,listOf(original.first())+values+original.drop(4))
                                    }
                                }
                                close()
                            }){Text("Save all "+matches.size+" matched courses")}
                            if(!pristine)Text("Save course edits before importing multiple courses.",color=amber)
                        }
                        if(report.isNotBlank()&&matches.isEmpty())Text("No matching rows. Check course names, codes and conflicting totals.",color=amber)
                    }
                }
            }
            when{
                stale->Text("Updated on another device. Reopen to use the latest values.",color=amber)
                !c.valid(v)->Text("Check attended hours, duty leave and mark limits.",color=amber)
                else->{
                    Text(attendance(v),color=sky)
                    c.points(v)?.let{Text("Projected GP   $it",color=amberCream)}
                }
            }
            val canSave=!busy&&!stale&&c.valid(v)
            Box(
                Modifier.fillMaxWidth().height(48.dp).clip(pill)
                    .background(if(canSave)PhoenixPalette.ActionGradient else Brush.linearGradient(listOf(PhoenixPalette.Panel2,PhoenixPalette.Panel2)))
                    .border(1.dp,if(canSave)PhoenixPalette.LineStrong else edge,pill)
                    .clickable(enabled=canSave){
                        commit("Course saved"){it.saveAcademic(i,old,v)}
                        close()
                    },
                contentAlignment=Alignment.Center
            ){
                Text("Save course",fontWeight=FontWeight.SemiBold,color=if(canSave)Color.White else PhoenixPalette.TextMuted)
            }
        }
    }
}

@Composable
private fun CoursePlanner(c:Course,data:Study,now:LocalDateTime,busy:Boolean,commit:Commit){
    val context=LocalContext.current
    val rows=remember(data.agenda,c){data.agenda.visible().filter{it.subject==c.code}}
    val upcoming=rows.filter{it.kind=="class"&&!it.done&&LocalDateTime.parse(it.date+"T"+it.time)>=now}.take(5)
    val next=upcoming.firstOrNull()
    val fmt=DateTimeFormatter.ofPattern("EEE, d MMM",Locale.ENGLISH)
    val confirmed=rows.lastOrNull{it.kind=="confirmed"}
    val predicted=rows.firstOrNull{it.kind=="predicted"&&!it.done}
    var plan by rememberSaveable{mutableStateOf("")}
    var planning by rememberSaveable{mutableStateOf(false)}
    var scheduling by rememberSaveable{mutableStateOf(false)}
    var slotDate by remember{mutableStateOf(now.toLocalDate())}
    var slotTime by remember{mutableStateOf("09:00")}
    var slotTitle by remember{mutableStateOf("")}
    var slotMinutes by remember{mutableStateOf("45")}
    var slotWeeks by remember{mutableStateOf("12")}
    val fieldColors=OutlinedTextFieldDefaults.colors(
        focusedBorderColor=sky,
        unfocusedBorderColor=edge,
        focusedLabelColor=sky,
        unfocusedLabelColor=PhoenixPalette.TextMuted,
        focusedTextColor=PhoenixPalette.TextPrimary,
        unfocusedTextColor=PhoenixPalette.TextPrimary
    )

    Text("Next class",Modifier.padding(bottom=10.dp),fontSize=17.sp,color=PhoenixPalette.TextPrimary)
    Highlight{
        if(next==null)Text("No upcoming slots scheduled yet.",color=soft)
        else{
            Text(LocalDate.parse(next.date).format(fmt),color=soft)
            Text(next.time,fontSize=36.sp,fontWeight=FontWeight.Light,fontFamily=FontFamily.Monospace,color=PhoenixPalette.TextPrimary)
            Text(next.title+" · "+next.minutes+" min",color=sky)
        }
    }
    upcoming.drop(1).forEach{Fact(LocalDate.parse(it.date).format(fmt),it.time)}

    // Weekly S2 class series scheduler lives cleanly inside S2 Academics
    TextButton(onClick={scheduling=!scheduling}){
        Text(if(scheduling)"Hide weekly schedule" else "+ Schedule weekly S2 class series",color=sky)
    }
    if(scheduling){
        Highlight{
            Text("WEEKLY CLASS SERIES (1–24 WEEKS)",fontSize=10.sp,fontFamily=FontFamily.Monospace,color=amberCream)
            OutlinedTextField(slotTitle,{slotTitle=it.take(80)},singleLine=true,modifier=Modifier.fillMaxWidth(),
                label={Text("Session detail / room (optional)")},shape=RoundedCornerShape(14.dp),colors=fieldColors)
            Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(8.dp)){
                OutlinedButton(onClick={
                    DatePickerDialog(context,{_,y,m,d->slotDate=LocalDate.of(y,m+1,d)},
                        slotDate.year,slotDate.monthValue-1,slotDate.dayOfMonth).show()
                },modifier=Modifier.weight(1f)){
                    Text(slotDate.format(DateTimeFormatter.ofPattern("d MMM yyyy",Locale.ENGLISH)),color=PhoenixPalette.TextPrimary)
                }
                OutlinedButton(onClick={
                    val t=LocalTime.parse(slotTime)
                    TimePickerDialog(context,{_,h,min->slotTime=LocalTime.of(h,min).format(hm)},t.hour,t.minute,true).show()
                }){
                    Text(slotTime,fontFamily=FontFamily.Monospace,color=sky)
                }
            }
            Row(horizontalArrangement=Arrangement.spacedBy(8.dp)){
                OutlinedTextField(slotMinutes,{slotMinutes=it.filter{ch->ch in '0'..'9'}.take(3)},
                    singleLine=true,modifier=Modifier.weight(1f),label={Text("Minutes (1–720)")},
                    keyboardOptions=KeyboardOptions(keyboardType=KeyboardType.Number),shape=RoundedCornerShape(14.dp),colors=fieldColors)
                OutlinedTextField(slotWeeks,{slotWeeks=it.filter(Char::isDigit).take(2)},
                    singleLine=true,modifier=Modifier.weight(1f),label={Text("Weeks (1–24)")},
                    keyboardOptions=KeyboardOptions(keyboardType=KeyboardType.Number),shape=RoundedCornerShape(14.dp),colors=fieldColors)
            }
            Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(6.dp)){
                listOf(45,90,135,180).forEach{n->
                    val active=slotMinutes==n.toString()
                    Box(
                        Modifier.clip(pill)
                            .background(if(active)PhoenixPalette.Panel3 else Color.Transparent)
                            .border(1.dp,if(active)PhoenixPalette.LineStrong else edge,pill)
                            .clickable{slotMinutes=n.toString()}
                            .padding(horizontal=11.dp,vertical=6.dp)
                    ){
                        Text("$n min",fontSize=12.sp,fontFamily=FontFamily.Monospace,color=if(active)PhoenixPalette.SkyIce else soft)
                    }
                }
            }
            Button(enabled=!busy,modifier=Modifier.fillMaxWidth(),colors=ButtonDefaults.buttonColors(containerColor=skyDeep,contentColor=Color.White),onClick={
                val n=slotWeeks.toIntOrNull()?:0
                val len=slotMinutes.toIntOrNull()?:0
                if(n !in 1..24 || slotDate.year !in 2000..2099 || slotDate.plusWeeks(n-1L).year>2099){
                    Toast.makeText(context,"Choose 1–24 weeks within 2000–2099.",Toast.LENGTH_LONG).show()
                    return@Button
                }
                if(len !in 1..720){
                    Toast.makeText(context,"Choose a duration of 1–720 minutes.",Toast.LENGTH_LONG).show()
                    return@Button
                }
                val entryRow=Entry(slotTitle.trim().ifBlank{"Lecture"},slotDate.toString(),slotTime,minutes=len,kind="class",subject=c.code)
                commit("S2 class series added"){old->old.copy(agenda=old.agenda.schedule(entryRow,n))}
                scheduling=false
                slotTitle=""
            }){Text("Add weekly series")}
        }
    }

    Text("Coverage",Modifier.padding(top=18.dp,bottom=6.dp),fontSize=17.sp,color=PhoenixPalette.TextPrimary)
    if(confirmed==null&&predicted==null)Text("No topics added",color=soft)
    listOf("Confirmed" to confirmed,"Predicted" to predicted).forEach{(label,topic)->
        if(topic!=null){
            Text(label+" · "+LocalDate.parse(topic.date).format(fmt),color=sky,fontSize=11.5.sp,fontFamily=FontFamily.Monospace)
            Text(topic.title,Modifier.padding(vertical=6.dp),color=PhoenixPalette.TextPrimary)
        }
    }
    if(predicted!=null)OutlinedButton(enabled=!busy,onClick={
        commit("Coverage confirmed"){s->
            val current=s.agenda.entries.first{it.id==predicted.id}
            check(current.stamp==predicted.stamp)
            val covered=current.toggle().copy(kind="confirmed",done=true)
            s.copy(agenda=s.agenda.merge(Agenda(listOf(covered))))
        }
    }){Text("Confirm predicted topic",color=amberCream)}
    TextButton(onClick={planning=!planning}){Text(if(planning)"Hide topic planner" else "Plan upcoming topics",color=sky)}
    if(planning){
        OutlinedTextField(plan,{plan=it.take(2000)},Modifier.fillMaxWidth(),colors=fieldColors,
            label={Text("Paste topics, one per class")},minLines=2,maxLines=6)
        val topics=remember(plan){orderedTopics(plan)}
        if(topics.isNotEmpty()){
            if(topics.any{it.length>80||it.any{ch->ch.isISOControl()}})Text("Use 1–80 characters per topic.",color=amber)
            else{
                val estimates=remember(topics,rows,now){data.agenda.forecast(c.code,topics,now)}
                estimates.forEach{Text("${it.date} · ${it.time}  ${it.title}",Modifier.padding(vertical=4.dp),color=PhoenixPalette.TextPrimary)}
                if(estimates.size!=topics.size)Text("Add enough upcoming classes first.",color=amber)
                else Button(enabled=!busy,colors=ButtonDefaults.buttonColors(containerColor=skyDeep,contentColor=Color.White),onClick={
                    commit("Predictions added"){s->
                        check(s.agenda==data.agenda)
                        s.copy(agenda=s.agenda.merge(Agenda(estimates)))
                    }
                    plan=""
                    planning=false
                }){Text("Add predictions")}
            }
        }
        Text("Review the dates before saving. Confirm coverage only after class.",fontSize=12.5.sp,color=soft)
    }
    HorizontalDivider(Modifier.padding(vertical=14.dp),color=edge)
    Materials(c)
}

package dev.kenaz.phoenix

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.sp
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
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

// Never guess which of two conflicting rows is more recent.
internal fun attendanceRows(text:String):Map<Int,List<String>>{
    val lines=text.lineSequence().filter{it.isNotBlank()}.toList()
    return semester.mapIndexedNotNull{i,c->
        lines.mapNotNull(c::reportHours).distinct().singleOrNull()?.let{i to it}
    }.toMap()
}

internal fun orderedTopics(text:String)=text.lineSequence()
    .map{it.trim().replaceFirst(Regex("""^(?:[•●▪*-]|\d{1,3}[.)])\s+"""),"").replace(Regex("""\s+""")," ")}
    .filter{it.isNotBlank()}.toList()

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

private val soft = Color(0xffb5afc1)
private val lilac = Color(0xffd4b3ff)
private val peach = Color(0xffffb184)
private val violet = Color(0xff6f17e2)
private val panel = RoundedCornerShape(24.dp)
private val pill = RoundedCornerShape(50)
private val glass = Brush.linearGradient(listOf(Color(0xff21192e), Color(0xff100e15)))
private val edge = Color(0x20ffffff)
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
    val tint=animateColorAsState(if(h.gap>0)peach else lilac,tween(if(motion)260 else 0),label="Attendance threshold")
    Canvas(Modifier.fillMaxWidth().height(height.dp).clip(pill).background(Color(0x1affffff))){
        val width=size.width*fraction.value
        if(width>0f)drawRoundRect(tint.value,size=Size(width,size.height),cornerRadius=CornerRadius(size.height/2))
    }
}

// Keep the paths in a separate layer. Only its transform changes during the drift.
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
private fun Score(value:String,motion:Boolean,size:Int,modifier:Modifier=Modifier,tint:Color=Color.White){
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
    val glow=Brush.radialGradient(listOf(violet.copy(alpha=.34f),Color.Transparent),
        Offset(size.width*.95f,size.height*.47f),size.width*.58f)
    val ink=Brush.horizontalGradient(0f to Color.Transparent,.43f to violet,
        .77f to Color(0xffbe87ff),1f to violet,startX=40*x,endX=426*x)
    val pen=androidx.compose.ui.graphics.drawscope.Stroke(width=1.1f*x)
    onDrawBehind {
        drawRect(glow)
        lines.forEachIndexed{i,path->
            drawPath(path,ink,alpha=.16f+.48f*kotlin.math.sin(i*.065f),style=pen)
        }
    }
}

@Composable
internal fun Semester(data:Study,now:LocalDateTime,busy:Boolean,close:()->Unit,commit:Commit){
    var selected by rememberSaveable{mutableIntStateOf(-1)}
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
    fun back(){if(selected<0)close() else selected=-1}
    BackHandler{back()}
    Surface(Modifier.fillMaxSize(),color=Color(0xff050507),contentColor=Color(0xfffaf9ff)){
        AnimatedContent(selected,Modifier.fillMaxSize().safeDrawingPadding(),transitionSpec={
            if(!motion) (EnterTransition.None togetherWith ExitTransition.None).using(null)
            else {
                val direction=if(targetState<0)-1 else 1
                (fadeIn(tween(220))+slideInHorizontally(tween(310)){direction*it/6}) togetherWith
                    (fadeOut(tween(160))+slideOutHorizontally(tween(230)){-direction*it/10})
            }
        },label="Subject"){index->
            if(index<0){
                Column {
                    Row(Modifier.fillMaxWidth().padding(start=20.dp,end=12.dp,top=6.dp),verticalAlignment=Alignment.CenterVertically){
                        Glyph("M1 4l12 8 3 8 3-8 12-8-5 10-10 14L6 14zM16 3l3 5-3 7-3-7z",lilac,true)
                        Text("PHOENIX",Modifier.weight(1f).padding(start=9.dp),fontSize=11.sp,letterSpacing=2.sp,fontWeight=FontWeight.SemiBold)
                        TextButton(onClick=close){Text("Semester 2   ×",color=lilac)}
                    }
                    LazyColumn(state=scroll,contentPadding=PaddingValues(bottom=26.dp)){
                        item{
                            Box(Modifier.fillMaxWidth().reveal(intro)){
                                WaveLayer(Modifier.matchParentSize(),motion && headerVisible && selected<0)
                                Column(Modifier.fillMaxWidth().padding(22.dp,18.dp)){
                                    Text("Academics",fontSize=34.sp,letterSpacing=(-1.5).sp)
                                    Text("AISAT   /   CSE 2026",color=soft,fontSize=12.sp)
                                    Spacer(Modifier.height(22.dp))
                                    Row(verticalAlignment=Alignment.Bottom){
                                        Score(if(grades.size==7)String.format(Locale.ROOT,"%.2f",grades.sum()/22) else "—",motion,48)
                                        Text("  / 10",Modifier.padding(bottom=8.dp),color=soft)
                                    }
                                    Text(if(grades.size==7)"Projected SGPA" else "Projected SGPA  ·  ${grades.size}/7 graded",
                                        color=soft,fontSize=12.sp)
                                }
                            }
                        }
                        item{
                            Row(Modifier.fillMaxWidth().reveal(intro,.07f).padding(20.dp,10.dp),verticalAlignment=Alignment.CenterVertically){
                                Text("Subjects",Modifier.weight(1f),fontSize=18.sp,fontWeight=FontWeight.Medium)
                                Text("Attendance",color=soft,fontSize=12.sp)
                            }
                        }
                        items(order.size){n->
                            val i=order[n]
                            val h=hoursOf(records[i])
                            Row(Modifier.fillMaxWidth().reveal(intro,.1f+n*.04f).clickable{selected=i}.padding(20.dp,13.dp),
                                horizontalArrangement=Arrangement.spacedBy(12.dp),verticalAlignment=Alignment.CenterVertically){
                                val shape=RoundedCornerShape(14.dp)
                                Box(Modifier.size(40.dp).background(glass,shape).border(1.dp,edge,shape),contentAlignment=Alignment.Center){
                                    Text(symbols[i],fontSize=19.sp,color=lilac)
                                }
                                Column(Modifier.weight(1f)){
                                    Text(names[i],fontSize=15.sp,fontWeight=FontWeight.Medium)
                                    Text(h.hint,color=if(h.gap>0)peach else soft,fontSize=12.sp)
                                }
                                Column(Modifier.widthIn(min=46.dp),horizontalAlignment=Alignment.End){
                                    Text(if(h.held==0)"—" else String.format(Locale.ROOT,"%.1f%%",100*h.ratio),
                                        color=if(h.gap>0)peach else Color.White,fontSize=14.sp)
                                    Spacer(Modifier.height(5.dp))
                                    Box(Modifier.width(46.dp)){Meter(h,3,motion)}
                                }
                                Text("›",color=soft,fontSize=20.sp)
                            }
                            if(n<order.lastIndex)HorizontalDivider(Modifier.padding(horizontal=20.dp),color=Color(0x12ffffff))
                        }
                    }
                }
            }else CoursePage(index,data,now,busy,motion,{selected=-1},commit)
        }
    }
}

@Composable
private fun Fact(label:String,value:String){
    Row(Modifier.fillMaxWidth().padding(vertical=15.dp),verticalAlignment=Alignment.CenterVertically){
        Text(label,Modifier.weight(1f),color=soft)
        Text(value,fontSize=17.sp)
    }
    HorizontalDivider(color=edge)
}

@Composable
private fun Highlight(content:@Composable ColumnScope.()->Unit){
    Column(Modifier.fillMaxWidth().background(glass,panel).border(1.dp,edge,panel).padding(20.dp),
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
    Column(Modifier.fillMaxSize().padding(horizontal=20.dp)){
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically){
            TextButton(onClick=back){Text("‹   All subjects",color=lilac)}
            Spacer(Modifier.weight(1f))
            TextButton(onClick={edit=true},enabled=!busy){Text("Edit course")}
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).imePadding().padding(bottom=32.dp)){
            Text(names[i],fontSize=32.sp,lineHeight=37.sp,letterSpacing=(-1.2).sp)
            Text("${c.code}   ·   ${maxOf(c.weight,1)} cr"+if(v[0].isBlank())"" else "   ·   ${v[0]}",
                Modifier.padding(top=5.dp,bottom=22.dp),color=soft,fontSize=13.sp)
            val position=animateFloatAsState(tab.toFloat(),tween(if(motion)300 else 0),label="Glass selector")
            Row(Modifier.fillMaxWidth().background(glass,pill).border(1.dp,edge,pill).padding(4.dp)
                .clip(pill).drawBehind {
                    val unit=size.width/3.35f
                    val progress=position.value
                    val leading=(progress+.35f*progress.coerceAtMost(1f))*unit
                    val width=(1f+.35f*(1f-progress).coerceAtLeast(0f))*unit
                    val left=if(layoutDirection==androidx.compose.ui.unit.LayoutDirection.Ltr)leading else size.width-leading-width
                    drawRoundRect(Color(0x20ffffff),Offset(left,0f),Size(width,size.height),CornerRadius(size.height/2))
                }){
                listOf("Attendance","Marks","Planner").forEachIndexed{n,label->
                    Box(Modifier.weight(if(n==0)1.35f else 1f).heightIn(min=44.dp).clip(pill)
                        .clickable{tab=n}.padding(3.dp),contentAlignment=Alignment.Center){
                        Text(label,fontSize=13.sp,color=if(tab==n)Color.White else soft)
                    }
                }
            }
            Spacer(Modifier.height(18.dp))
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
                            Row(Modifier.fillMaxWidth().heightIn(min=48.dp),verticalAlignment=Alignment.CenterVertically){
                                Text("Attendance",Modifier.weight(1f),fontSize=18.sp)
                                if(previous!=null&&row?.stamp==previous.second)TextButton(enabled=!busy,onClick={
                                    commit("Hour undone"){it.saveAcademic(i,row,previous.first)}
                                }){Text("Undo last hour")}
                            }
                            Highlight{
                                Row(verticalAlignment=Alignment.CenterVertically){
                                    Score(if(h.held==0)"—" else String.format(Locale.ROOT,"%.1f%%",100*h.ratio),
                                        motion,38,Modifier.weight(1f),if(h.gap>0)peach else Color.White)
                                    Text("${h.present} / ${h.held} h",color=soft)
                                }
                                Meter(h,6,motion)
                                Text(when{
                                    h.held==0->"Enter your totals in Edit course or log an hour below."
                                    h.gap>0->h.hint
                                    else->"At or above 75%   ·   ${-h.gap/3} h buffer"
                                },fontSize=14.sp,color=if(h.gap>0)peach else Color.White)
                            }
                            Row(Modifier.padding(vertical=18.dp),horizontalArrangement=Arrangement.spacedBy(12.dp)){
                                listOf(true,false).forEach{attended->
                                    Button(onClick={
                                        val next=h.logged(v,attended)
                                        val stamp=java.util.UUID.randomUUID().toString().replace("-","")
                                        undo=v to stamp
                                        commit(""){it.saveAcademic(i,row,next,stamp)}
                                    },modifier=Modifier.weight(1f).heightIn(min=50.dp),enabled=!busy&&h.held<9999,
                                        colors=ButtonDefaults.buttonColors(containerColor=if(attended)violet else Color(0xff1c1922),contentColor=Color.White)){
                                        Text(if(attended)"+ Attended" else "+ Missed")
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
                                Modifier.padding(top=18.dp),fontSize=13.sp,color=soft)
                            TextButton(onClick={edit=true},enabled=!busy){Text("Edit marks")}
                        }
                        else->CoursePlanner(c,data,now,busy,commit)
                    }
                }
            }
        }
    }
    if(edit)CourseEditor(i,data,busy,{edit=false},commit)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CourseEditor(i:Int,data:Study,busy:Boolean,close:()->Unit,commit:Commit){
    val c=semester[i]
    val old=remember{c.record(data.agenda.entries)}
    var v by remember{mutableStateOf(fields(old))}
    var importing by remember{mutableStateOf(false)}
    val stale=old!=c.record(data.agenda.entries)
    ModalBottomSheet(onDismissRequest=close,containerColor=Color(0xff110e16),
        sheetState=rememberModalBottomSheetState(skipPartiallyExpanded=true)){
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(20.dp),
            verticalArrangement=Arrangement.spacedBy(14.dp)){
            Text(c.name,fontSize=23.sp,lineHeight=28.sp)
            Text(c.code,color=soft)
            val labels=listOf("Faculty","Attended","Held","Duty leave included","Internal / ${c.cia}","Exam / ${100-c.cia}")
            for(group in listOf(listOf(0),listOf(1,2),listOf(3),if(c.weight==0)listOf(4) else listOf(4,5))){
                Row(horizontalArrangement=Arrangement.spacedBy(10.dp)){
                    group.forEach{j->
                        OutlinedTextField(v[j],{raw->
                            v=v.toMutableList().apply{
                                set(j,if(j==0)raw.filterNot{it=='|'||it.isISOControl()}.take(48)
                                    else raw.filter{it in '0'..'9'}.take(4))
                            }
                        },Modifier.weight(1f),label={Text(labels[j])},singleLine=true,shape=RoundedCornerShape(16.dp),
                            keyboardOptions=KeyboardOptions(keyboardType=if(j==0)KeyboardType.Text else KeyboardType.Number))
                    }
                }
                if(group.first()==3){
                    Text("Include duty leave once in attended hours.",color=soft,fontSize=13.sp)
                    TextButton(onClick={importing=!importing}){Text(if(importing)"Close import" else "Paste Linways attendance")}
                    if(importing){
                        var report by remember{mutableStateOf("")}
                        OutlinedTextField(report,{report=it.take(16000)},Modifier.fillMaxWidth(),
                            label={Text("Paste attendance rows")},minLines=2,maxLines=5)
                        val matches=remember(report){attendanceRows(report)}
                        Text("Only unambiguous 7-column rows appear. Check credited / held and duty hours before applying.",color=soft)
                        matches.forEach{(index,values)->
                            Text(names[index]+"   ·   "+values[0]+"/"+values[1]+" h   ·   "+values[2]+" duty")
                        }
                        val hours=matches[i]
                        if(hours!=null)OutlinedButton(onClick={
                            v=listOf(v.first())+hours+v.drop(4)
                            importing=false
                        }){Text("Use this course only")}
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
                            if(!pristine)Text("Save course edits before importing multiple courses.",color=peach)
                        }
                        if(report.isNotBlank()&&matches.isEmpty())Text("No matching rows. Check course names, codes and conflicting totals.",color=peach)
                    }
                }
            }
            when{
                stale->Text("Updated on another device. Reopen to use the latest values.",color=peach)
                !c.valid(v)->Text("Check attended hours, duty leave and mark limits.",color=peach)
                else->{
                    Text(attendance(v),color=lilac)
                    c.points(v)?.let{Text("Projected GP   $it")}
                }
            }
            Button(enabled=!busy&&!stale&&c.valid(v),onClick={
                commit("Course saved"){it.saveAcademic(i,old,v)}
                close()
            },modifier=Modifier.fillMaxWidth().heightIn(min=52.dp),
                colors=ButtonDefaults.buttonColors(containerColor=violet,contentColor=Color.White)){Text("Save course")}
        }
    }
}

@Composable
private fun CoursePlanner(c:Course,data:Study,now:LocalDateTime,busy:Boolean,commit:Commit){
    val rows=remember(data.agenda,c){data.agenda.visible().filter{it.subject==c.code}}
    val upcoming=rows.filter{it.kind=="class"&&!it.done&&LocalDateTime.parse(it.date+"T"+it.time)>=now}.take(5)
    val next=upcoming.firstOrNull()
    val fmt=DateTimeFormatter.ofPattern("EEE, d MMM",Locale.ENGLISH)
    val confirmed=rows.lastOrNull{it.kind=="confirmed"}
    val predicted=rows.firstOrNull{it.kind=="predicted"&&!it.done}
    var plan by rememberSaveable{mutableStateOf("")}
    var planning by rememberSaveable{mutableStateOf(false)}
    Text("Next class",Modifier.padding(bottom=12.dp),fontSize=18.sp)
    Highlight{
        if(next==null)Text("Add an S2 class in Calendar.",color=soft)
        else{
            Text(LocalDate.parse(next.date).format(fmt),color=soft)
            Text(next.time,fontSize=38.sp,fontWeight=FontWeight.Light)
            Text(next.title+"   ·   "+next.minutes+" min")
        }
    }
    upcoming.drop(1).forEach{Fact(LocalDate.parse(it.date).format(fmt),it.time)}
    Text("Coverage",Modifier.padding(top=22.dp,bottom=6.dp),fontSize=18.sp)
    if(confirmed==null&&predicted==null)Text("No topics added",color=soft)
    listOf("Confirmed" to confirmed,"Predicted" to predicted).forEach{(label,topic)->
        if(topic!=null){
            Text(label+"   ·   "+LocalDate.parse(topic.date).format(fmt),color=lilac,fontSize=12.sp)
            Text(topic.title,Modifier.padding(vertical=6.dp))
        }
    }
    if(predicted!=null)OutlinedButton(enabled=!busy,onClick={
        commit("Coverage confirmed"){s->
            val current=s.agenda.entries.first{it.id==predicted.id}
            check(current.stamp==predicted.stamp)
            val covered=current.toggle().copy(kind="confirmed",done=true)
            s.copy(agenda=s.agenda.merge(Agenda(listOf(covered))))
        }
    }){Text("Confirm predicted topic")}
    TextButton(onClick={planning=!planning}){Text(if(planning)"Hide planner" else "Plan upcoming topics")}
    if(planning){
        OutlinedTextField(plan,{plan=it.take(2000)},Modifier.fillMaxWidth(),label={Text("Paste topics, one per class")},minLines=2,maxLines=6)
        val topics=remember(plan){orderedTopics(plan)}
        if(topics.isNotEmpty()){
            if(topics.any{it.length>80||it.any{ch->ch.isISOControl()}})Text("Use 1–80 characters per topic.",color=peach)
            else{
                val estimates=remember(topics,rows,now){data.agenda.forecast(c.code,topics,now)}
                estimates.forEach{Text("${it.date}  ·  ${it.time}   ${it.title}",Modifier.padding(vertical=6.dp))}
                if(estimates.size!=topics.size)Text("Add enough upcoming classes first.",color=peach)
                else Button(enabled=!busy,onClick={
                    commit("Predictions added"){s->
                        check(s.agenda==data.agenda)
                        s.copy(agenda=s.agenda.merge(Agenda(estimates)))
                    }
                    plan=""
                    planning=false
                }){Text("Add predictions")}
            }
        }
        Text("Review the dates before saving. Confirm coverage only after class.",fontSize=13.sp,color=soft)
    }
    HorizontalDivider(Modifier.padding(vertical=14.dp),color=edge)
    Materials(c)
}

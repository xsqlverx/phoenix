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
import kotlin.math.abs
import kotlin.math.sin

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(SystemBarStyle.dark(0), SystemBarStyle.dark(0))
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                CompositionLocalProvider(LocalContentColor provides Color.White) { StudyApp() }
            }
        }
    }
}

private data class Page(
    val name: String, val icon: String, val intro: String, val title: String,
    val summary: String, val label: String, val value: String, val topic: String, val detail: String
)

// Fictional preview data until the local calendar and library are connected.
private val pages = listOf(
    Page("Today", "M3 10 12 3l9 7v9a2 2 0 0 1-2 2h-5v-7h-4v7H5a2 2 0 0 1-2-2Z",
        "Good morning,", "there.", "25 minutes until your next class", "Up next", "09:10",
        "Discrete Mathematics", "Module 1 · Propositional logic"),
    Page("Calendar", "M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2ZM7 3v4m10-4v4M3 10h18M8 15h2m4 0h2",
        "Your day,", "Monday.", "One of six periods complete", "Next break", "20 minutes",
        "Free time", "Classes resume at 11:55"),
    Page("Library", "M4 4v16M8 4v16m4-15 4-1 3 15-4 1z",
        "Your", "library.", "Semester 2 · 8 subjects", "Recently opened", "PDF",
        "Physics for Information Science", "Module 1 · Page 12"),
    Page("Review", "M4 11a8 8 0 1 1 2 6M4 5v6h6m-1 1 2 2 4-4",
        "Ready for", "a recap?", "Five questions due today", "Quick recall", "5 min",
        "Programming in C", "Operators and expressions")
)
private val muted = Color(0xffcdc6d9)
private val capsule = RoundedCornerShape(50)
private val rim = Brush.linearGradient(listOf(Color(0x98ffffff), Color(0x18ffffff), Color(0x60e5d2ff)))

@Composable
internal fun Phoenix(data: Study, now: java.time.LocalDateTime, plan: () -> Unit) {
    val date = now.toLocalDate().toString()
    val today = data.agenda.entries.filter { it.date == date }
    val pending = data.agenda.entries.filterNot { it.done }
    val next = pending.firstOrNull { it.date >= date } ?: pending.firstOrNull()
    val greeting = when (now.hour) {
        in 0..11 -> "Good morning,"
        in 12..16 -> "Good afternoon,"
        else -> "Good evening,"
    }
    val day = now.dayOfWeek.getDisplayName(java.time.format.TextStyle.FULL, Locale.ENGLISH)
    val live = listOf(
        pages[0].copy(intro = greeting, summary = "${today.count { !it.done }} tasks left today"),
        pages[1].copy(title = day + ".", summary = "${today.count { it.done }} of ${today.size} tasks complete"),
        pages[2].copy(summary = "${data.agenda.entries.map { it.subject }.filter { it.isNotBlank() }.distinct().size} S2 subjects"),
        pages[3].copy(summary = "${pending.size} tasks remaining")
    )
    var active by rememberSaveable { mutableIntStateOf(0) }
    BoxWithConstraints(Modifier.fillMaxSize().background(Color.Black).safeDrawingPadding()) {
        val screenWidth = maxWidth
        val screenHeight = maxHeight
        val short = screenHeight < 590.dp
        val bottom = if (short) 12.dp else 30.dp
        val width = minOf(308.dp, screenWidth * if (screenWidth < 350.dp) .86f else .76f)
        Waves(width, bottom, data.motion)
        Column(Modifier.fillMaxSize().padding(bottom = bottom + 76.dp)) {
            Row(Modifier.fillMaxWidth().padding(horizontal = screenWidth * .076f)
                .padding(top = if (short) 10.dp else screenWidth.coerceAtMost(410.dp) * .08f),
                verticalAlignment = Alignment.CenterVertically) {
                Glyph("M1 4l12 8 3 8 3-8 12-8-5 10-10 14L6 14zM16 3l3 5-3 7-3-7z",
                    Color(0xffc198ff), true)
                Text("PHOENIX", Modifier.padding(start = 9.dp).weight(1f), fontSize = 12.sp,
                    letterSpacing = 1.8.sp, fontWeight = FontWeight.SemiBold)
                TextButton(onClick = plan) { Text("Plan", color = Color(0xffddc6ff)) }
                Caption(day.take(3) + " · " + now.format(hm), Color(0xffc0b9cb))
            }
            val heading = (screenHeight.value * .059f).coerceIn(32f, 52f)
            val space = if (short) 16.dp else screenHeight * .06f
            val gap = (screenHeight * .19f - bottom - 76.dp).coerceAtLeast(0.dp)
            AnimatedContent(active, Modifier.fillMaxSize(), transitionSpec = {
                (fadeIn(tween(260), .35f) + slideInHorizontally(tween(260)) {
                    if (targetState > initialState) it / 32 else -it / 32
                }) togetherWith fadeOut(tween(100))
            }, label = "Page") { index ->
                val item = when (index) {
                    1 -> today.firstOrNull { !it.done } ?: today.firstOrNull()
                    2 -> data.agenda.entries.lastOrNull()
                    3 -> pending.firstOrNull { it.kind == "deadline" } ?: pending.firstOrNull()
                    else -> next
                }
                val page = live[index].copy(
                    label = listOf("Up next", "Today", "Last scheduled", "To review")[index],
                    value = item?.time ?: "",
                    topic = item?.label ?: if (index == 1) "Today is clear" else "Plan a study session",
                    detail = item?.let { it.date + if (it.done) " · Completed" else " · Open planner" }
                        ?: "Tap to open your planner")
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    val available = maxHeight
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())
                        .heightIn(min = available).padding(horizontal = screenWidth * .06f, vertical = 1.dp)) {
                        Column(Modifier.padding(start = screenWidth * .016f, top = space)) {
                            Text(androidx.compose.ui.text.buildAnnotatedString {
                                pushStyle(androidx.compose.ui.text.SpanStyle(color = Color(0xffaca7b4)))
                                append(page.intro)
                                pop()
                                append("\n" + page.title)
                            }, fontSize = heading.sp,
                                lineHeight = (heading * 1.08f).sp, fontWeight = FontWeight(350),
                                letterSpacing = (-.055).em, color = Color.White.copy(alpha = .95f))
                            Text(page.summary, Modifier.padding(top = 16.dp), color = muted, fontSize = 15.sp)
                        }
                        Spacer(Modifier.height(24.dp))
                        Spacer(Modifier.weight(1f))
                        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(25.dp)).clickable(onClick = plan)
                            .background(Brush.linearGradient(listOf(Color(0xa6362c45), Color(0xcf110d19))))
                            .border(1.dp, Color(0x28ffffff), RoundedCornerShape(25.dp)).padding(21.dp)) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                Caption(page.label)
                                Caption(page.value)
                            }
                            Text(page.topic, Modifier.padding(top = 12.dp), maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis, fontSize = 22.sp,
                                lineHeight = 25.sp, letterSpacing = (-.035).em, fontWeight = FontWeight.Medium)
                            Text(page.detail, Modifier.padding(top = 6.dp), fontSize = 15.sp, color = muted)
                        }
                        Spacer(Modifier.height(gap))
                    }
                }
            }
        }
        Dock(active, Modifier.align(Alignment.BottomCenter).padding(bottom = bottom).width(width)) { active = it }
    }
}

@Composable
private fun Caption(value: String, tint: Color = Color(0xffddc6ff)) {
    Text(value.uppercase(Locale.ENGLISH), fontSize = 12.sp, letterSpacing = 1.sp,
        fontFamily = FontFamily.Monospace, color = tint)
}

@Composable
private fun Glyph(data: String, tint: Color, logo: Boolean = false) {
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

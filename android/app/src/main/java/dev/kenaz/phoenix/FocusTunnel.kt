package dev.kenaz.phoenix

import android.app.Activity
import android.app.NotificationManager
import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.util.Locale
import kotlinx.coroutines.delay

@Composable
internal fun FocusTunnelView(
    target: Entry?,
    initialMinutes: Int,
    pinOnLockIn: Boolean,
    dndOnLockIn: Boolean,
    onComplete: (Entry?, Int) -> Unit,
    onAbandon: () -> Unit
) {
    val context = LocalContext.current
    val view = LocalView.current
    val activity = context as? Activity

    var durationMin by remember(target?.id, initialMinutes) { mutableIntStateOf(initialMinutes.coerceIn(5, 180)) }
    var totalSeconds by remember(target?.id, initialMinutes) { mutableIntStateOf(durationMin * 60) }
    var remainingSeconds by remember(target?.id, initialMinutes) { mutableIntStateOf(durationMin * 60) }
    var running by remember { mutableStateOf(true) }
    var hasStarted by remember { mutableStateOf(true) }
    var abandonHold by remember { mutableFloatStateOf(0f) }

    // Keep screen awake & apply optional system pinning / DND / immersive bars while tunnel runs
    DisposableEffect(running, pinOnLockIn, dndOnLockIn) {
        view.keepScreenOn = running
        val window = activity?.window
        val controller = window?.let { WindowCompat.getInsetsController(it, view) }
        if (running && controller != null) {
            controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        }
        val nm = context.getSystemService(NotificationManager::class.java)
        val previousFilter = nm?.currentInterruptionFilter
        if (running && dndOnLockIn && nm?.isNotificationPolicyAccessGranted == true) {
            runCatching { nm.setInterruptionFilter(NotificationManager.INTERRUPTION_FILTER_PRIORITY) }
        }
        if (running && pinOnLockIn && activity != null) {
            runCatching { activity.startLockTask() }
        }
        onDispose {
            view.keepScreenOn = false
            controller?.show(WindowInsetsCompat.Type.systemBars())
            if (dndOnLockIn && previousFilter != null && nm?.isNotificationPolicyAccessGranted == true) {
                runCatching { nm.setInterruptionFilter(previousFilter) }
            }
            if (pinOnLockIn && activity != null) {
                runCatching { activity.stopLockTask() }
            }
        }
    }

    // Accurate monotonic countdown
    LaunchedEffect(running) {
        if (!running) return@LaunchedEffect
        var lastTick = SystemClock.elapsedRealtime()
        while (running && remainingSeconds > 0) {
            delay(250L)
            val nowMs = SystemClock.elapsedRealtime()
            val elapsedSec = ((nowMs - lastTick) / 1000L).toInt()
            if (elapsedSec >= 1) {
                lastTick += elapsedSec * 1000L
                remainingSeconds = (remainingSeconds - elapsedSec).coerceAtLeast(0)
                if (remainingSeconds == 0) {
                    running = false
                    onComplete(target, durationMin)
                    break
                }
            }
        }
    }

    // Block accidental back presses while locked in
    BackHandler(enabled = true) {
        if (!running && remainingSeconds == totalSeconds) onAbandon()
    }

    val progress = ((totalSeconds - remainingSeconds).toFloat() / totalSeconds.coerceAtLeast(1)).coerceIn(0f, 1f)
    val elapsedMinutes = ((totalSeconds - remainingSeconds) / 60).coerceAtLeast(1)

    Column(
        Modifier
            .fillMaxSize()
            .padding(top = 12.dp, bottom = 26.dp),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "FOCUS TUNNEL",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    letterSpacing = 1.2.sp,
                    color = PhoenixPalette.Sky
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (pinOnLockIn) {
                        Text("PINNED", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.AmberCream)
                    }
                    if (dndOnLockIn) {
                        Text("DND", fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.AmberCream)
                    }
                    Text(
                        if (running) "LOCKED" else "PAUSED",
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace,
                        color = if (running) PhoenixPalette.AmberCream else PhoenixPalette.TextMuted
                    )
                }
            }
            Spacer(Modifier.height(14.dp))
            Text(
                target?.title ?: "Deep Work Block",
                fontSize = 27.sp,
                lineHeight = 32.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = (-0.8).sp,
                color = PhoenixPalette.TextPrimary
            )
            Spacer(Modifier.height(6.dp))
            Text(
                listOfNotNull(
                    target?.subject?.takeIf { it.isNotBlank() },
                    "No tabs · Stay in the window"
                ).joinToString(" · "),
                fontSize = 13.sp,
                color = PhoenixPalette.TextSecondary
            )

            if ((totalSeconds - remainingSeconds) < 15) {
                Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (m in listOf(15, 25, 45, 60)) {
                        val active = durationMin == m
                        Box(
                            Modifier
                                .clip(PhoenixPalette.PillShape)
                                .background(if (active) PhoenixPalette.Panel3 else Color.Transparent)
                                .border(1.dp, if (active) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
                                .clickable {
                                    durationMin = m
                                    totalSeconds = m * 60
                                    remainingSeconds = m * 60
                                }
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text("${m}m", fontSize = 12.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextPrimary)
                        }
                    }
                }
            }

            Spacer(Modifier.height(28.dp))
            val mm = remainingSeconds / 60
            val ss = remainingSeconds % 60
            Text(
                String.format(Locale.ROOT, "%02d:%02d", mm, ss),
                fontSize = 66.sp,
                fontWeight = FontWeight.Light,
                fontFamily = FontFamily.Monospace,
                letterSpacing = (-2).sp,
                color = PhoenixPalette.TextPrimary
            )
            Spacer(Modifier.height(14.dp))
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(4.dp)
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x18FFFFFF))
            ) {
                Box(
                    Modifier
                        .fillMaxHeight()
                        .fillMaxWidth(progress)
                        .background(Brush.horizontalGradient(listOf(PhoenixPalette.SkyDeep, PhoenixPalette.AmberCream)))
                )
            }
        }

        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(50.dp)
                    .clip(PhoenixPalette.PillShape)
                    .background(PhoenixPalette.ActionGradient)
                    .border(1.dp, Color(0x45FFF3DC), PhoenixPalette.PillShape)
                    .clickable {
                        hasStarted = true
                        running = !running
                    },
                contentAlignment = Alignment.Center
            ) {
                Text(
                    if (running) "Pause tunnel" else "Resume tunnel",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = Color.White
                )
            }

            Box(
                Modifier
                    .fillMaxWidth()
                    .height(46.dp)
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x14FFDFB4))
                    .border(1.dp, PhoenixPalette.AmberCream.copy(alpha = 0.35f), PhoenixPalette.PillShape)
                    .clickable {
                        running = false
                        onComplete(target, elapsedMinutes)
                    },
                contentAlignment = Alignment.Center
            ) {
                Text(
                    "Complete & light grid",
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                    color = PhoenixPalette.AmberCream
                )
            }

            // Hold 1.5s to abandon so quitting early takes deliberate intent
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x0AFFFFFF))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .pointerInput(Unit) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            if (!running && remainingSeconds == totalSeconds) {
                                down.consume()
                                onAbandon()
                                return@awaitEachGesture
                            }
                            val startMs = SystemClock.elapsedRealtime()
                            var aborted = false
                            while (!aborted) {
                                val ev = withTimeoutOrNull(40L) { awaitPointerEvent() }
                                val ch = ev?.changes?.firstOrNull { it.id == down.id }
                                if (ch != null && !ch.pressed) {
                                    abandonHold = 0f
                                    aborted = true
                                } else {
                                    val frac = ((SystemClock.elapsedRealtime() - startMs) / 1500f).coerceIn(0f, 1f)
                                    abandonHold = frac
                                    if (frac >= 1f) {
                                        abandonHold = 0f
                                        aborted = true
                                        running = false
                                        onAbandon()
                                    }
                                }
                            }
                        }
                    },
                contentAlignment = Alignment.Center
            ) {
                if (abandonHold > 0f) {
                    Box(
                        Modifier
                            .align(Alignment.CenterStart)
                            .fillMaxHeight()
                            .fillMaxWidth(abandonHold)
                            .background(PhoenixPalette.Amber.copy(alpha = 0.25f))
                    )
                }
                Text(
                    if (!running && remainingSeconds == totalSeconds) "Exit"
                    else if (abandonHold > 0f) "Keep holding to abandon…"
                    else "Hold 1.5s to abandon",
                    fontSize = 12.5.sp,
                    color = PhoenixPalette.TextMuted
                )
            }
        }
    }
}

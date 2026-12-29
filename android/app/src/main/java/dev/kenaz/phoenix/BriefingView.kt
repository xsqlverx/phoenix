package dev.kenaz.phoenix

import android.app.NotificationManager
import android.app.TimePickerDialog
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale

@Composable
internal fun BriefingView(
    data: Study,
    now: LocalDateTime,
    budget: Int,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val plan = remember(data.agenda, now, budget) { morningPlan(data.agenda, now, budget) }
    val date = now.format(DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.ENGLISH))
    val lines = remember(plan, date) { listOf(date) + plan.flatMap { listOf(it.heading) + it.lines } }
    val headings = remember(plan) { plan.map { it.heading }.toSet() }
    val voice = remember(lines) { BriefVoice(lines) }
    val scroll = rememberLazyListState()

    LifecycleResumeEffect(voice) {
        onPauseOrDispose {
            voice.pause()
            voice.release()
        }
    }
    LaunchedEffect(voice.position, voice.playing) {
        if (voice.playing && scroll.layoutInfo.visibleItemsInfo.none { it.index == voice.position }) {
            scroll.scrollToItem(voice.position)
        }
    }

    Column(Modifier.fillMaxSize().padding(bottom = 104.dp)) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                "Morning briefing",
                fontSize = 27.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = (-0.8).sp,
                color = PhoenixPalette.TextPrimary
            )
            Box(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x0DFFFFFF))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .clickable(onClick = onClose)
                    .padding(horizontal = 12.dp, vertical = 6.dp)
            ) {
                Text("Done", fontSize = 12.sp, color = PhoenixPalette.TextSecondary)
            }
        }

        Row(
            Modifier.fillMaxWidth().padding(vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(PhoenixPalette.ActionGradient)
                    .border(1.dp, Color(0x40FFF3DC), PhoenixPalette.PillShape)
                    .clickable { if (voice.playing) voice.pause() else voice.play(context) }
                    .padding(horizontal = 18.dp, vertical = 10.dp)
            ) {
                Text(
                    if (voice.playing) "Pause" else if (voice.position > 0) "Resume" else "Play voice",
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = Color.White
                )
            }
            Box(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x0DFFFFFF))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .clickable { voice.stop(); voice.play(context) }
                    .padding(horizontal = 14.dp, vertical = 10.dp)
            ) {
                Text("Replay", fontSize = 13.sp, color = PhoenixPalette.Cream)
            }
            Box(
                Modifier
                    .clip(PhoenixPalette.PillShape)
                    .background(Color(0x08FFFFFF))
                    .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                    .clickable { voice.stop() }
                    .padding(horizontal = 14.dp, vertical = 10.dp)
            ) {
                Text("Stop", fontSize = 13.sp, color = PhoenixPalette.TextSecondary)
            }
        }

        LazyColumn(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .clip(PhoenixPalette.CardShape)
                .background(Color(0xDC0A0D13))
                .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
                .padding(horizontal = 14.dp, vertical = 10.dp),
            state = scroll,
            contentPadding = PaddingValues(bottom = 14.dp)
        ) {
            itemsIndexed(lines) { i, line ->
                val heading = line in headings
                val current = voice.playing && i == voice.position
                val mod = Modifier
                    .fillMaxWidth()
                    .padding(top = if (heading) 14.dp else 4.dp)
                    .clip(PhoenixPalette.InnerShape)
                    .background(if (current) Color(0x363DA4FF) else Color.Transparent)
                    .then(
                        if (current) Modifier.border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.InnerShape)
                        else Modifier
                    )
                    .padding(horizontal = 10.dp, vertical = 7.dp)
                Text(
                    line,
                    modifier = mod,
                    color = when {
                        heading -> PhoenixPalette.AmberCream
                        i == 0 -> PhoenixPalette.Sky
                        current -> Color.White
                        else -> PhoenixPalette.TextSecondary
                    },
                    fontFamily = if (heading) FontFamily.Monospace else FontFamily.Default,
                    fontSize = if (heading) 11.sp else 15.sp,
                    lineHeight = if (heading) 16.sp else 22.sp,
                    letterSpacing = if (heading) 0.8.sp else 0.sp,
                    fontWeight = if (heading) FontWeight.SemiBold else FontWeight.Normal
                )
            }
        }

        if (voice.status.isNotEmpty()) {
            Text(voice.status, Modifier.padding(top = 8.dp), fontSize = 12.5.sp, color = PhoenixPalette.Amber)
        }
        Spacer(Modifier.height(10.dp))
        BriefMorningControls()
    }
}

@Composable
private fun BriefMorningControls() {
    val ctx = LocalContext.current
    val prefs = ctx.morningPrefs()
    val manager = ctx.getSystemService(NotificationManager::class.java)
    var enabled by remember { mutableStateOf(prefs.getBoolean("enabled", false)) }
    var minute by remember { mutableIntStateOf(prefs.getInt("minute", DEFAULT_WAKE)) }
    var blocked by remember { mutableStateOf(false) }

    fun update(on: Boolean) {
        enabled = on
        prefs.edit().putBoolean("enabled", on).putInt("minute", minute).apply()
        ctx.scheduleMorning()
        blocked = !manager.areNotificationsEnabled() ||
            manager.getNotificationChannel(BRIEF_CHANNEL)?.importance == NotificationManager.IMPORTANCE_NONE
    }

    LifecycleResumeEffect(Unit) {
        blocked = !manager.areNotificationsEnabled() ||
            manager.getNotificationChannel(BRIEF_CHANNEL)?.importance == NotificationManager.IMPORTANCE_NONE
        onPauseOrDispose {}
    }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { update(it) }

    Column(
        Modifier
            .fillMaxWidth()
            .clip(PhoenixPalette.CardShape)
            .background(Color(0xDC0A0D13))
            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.CardShape)
            .padding(horizontal = 14.dp, vertical = 10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Daily morning pulse", fontSize = 14.sp, color = PhoenixPalette.TextPrimary)
                Text(
                    if (blocked) "Allow notifications in Android settings" else "Offline summary delivered at wake time",
                    fontSize = 11.5.sp,
                    color = if (blocked) PhoenixPalette.Amber else PhoenixPalette.TextMuted
                )
            }
            TextButton(onClick = {
                TimePickerDialog(ctx, { _, hour, min ->
                    if (hour < 12) {
                        minute = 60 * hour + min
                        update(enabled)
                    } else {
                        android.widget.Toast.makeText(ctx, "Choose a time before noon.", android.widget.Toast.LENGTH_SHORT).show()
                    }
                }, minute / 60, minute % 60, false).show()
            }) {
                Text(
                    LocalTime.of(minute / 60, minute % 60).format(DateTimeFormatter.ofPattern("h:mm a", Locale.ENGLISH)),
                    fontFamily = FontFamily.Monospace,
                    fontSize = 12.sp,
                    color = PhoenixPalette.Sky
                )
            }
            Switch(
                checked = enabled,
                onCheckedChange = { on ->
                    if (on && Build.VERSION.SDK_INT >= 33 && !manager.areNotificationsEnabled()) {
                        ask.launch(android.Manifest.permission.POST_NOTIFICATIONS)
                    } else update(on)
                },
                colors = SwitchDefaults.colors(
                    checkedThumbColor = Color.White,
                    checkedTrackColor = PhoenixPalette.SkyDeep,
                    uncheckedThumbColor = PhoenixPalette.TextSecondary,
                    uncheckedTrackColor = PhoenixPalette.Panel2
                )
            )
        }
        if (blocked) {
            TextButton(onClick = {
                ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName))
            }) {
                Text("Open notification settings", color = PhoenixPalette.AmberCream)
            }
        }
    }
}

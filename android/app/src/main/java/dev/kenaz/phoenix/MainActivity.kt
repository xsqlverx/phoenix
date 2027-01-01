package dev.kenaz.phoenix

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDateTime

class MainActivity : ComponentActivity() {
    private var requestedTab by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestedTab = intent?.getStringExtra("phoenix_tab")
        val report = (application as PhoenixApplication).report
        val details = runCatching { report.readText() }.getOrNull()
        if (!details.isNullOrBlank()) {
            val panel = android.widget.LinearLayout(this).apply {
                orientation = android.widget.LinearLayout.VERTICAL
                setPadding(48, 96, 48, 96)
            }
            panel.addView(android.widget.TextView(this).apply {
                text = "Phoenix ${BuildConfig.VERSION_NAME} closed unexpectedly\n\n$details\n\nThis report stays on your device."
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
            MaterialTheme(colorScheme = PhoenixColorScheme) {
                CompositionLocalProvider(LocalContentColor provides PhoenixPalette.TextPrimary) {
                    StudyApp(openTab = requestedTab) { requestedTab = null }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        requestedTab = intent.getStringExtra("phoenix_tab")
    }
}

@Composable
internal fun Phoenix(
    data: Study,
    now: LocalDateTime,
    busy: Boolean,
    openTab: String? = null,
    onConsumedTab: () -> Unit = {},
    commit: Commit,
    restoreCommit: Commit = commit,
    editorCommit: EditorCommit
) {
    val context = LocalContext.current
    val nowPrefs = remember { context.getSharedPreferences("now", 0) }
    var budget by remember { mutableIntStateOf(nowPrefs.getInt("minutes", 25)) }

    var surface by rememberSaveable { mutableStateOf(PhoenixSurface.Cockpit) }
    var selectedDayEpoch by rememberSaveable { mutableLongStateOf(now.toLocalDate().toEpochDay()) }
    var selectedCourse by rememberSaveable { mutableIntStateOf(-1) }
    var devicesOpen by remember { mutableStateOf(false) }
    var wheelOpen by remember { mutableStateOf(false) }
    var hoveredAction by remember { mutableStateOf<WheelAction?>(null) }

    var editEntry by remember { mutableStateOf<Entry?>(null) }
    var prefillSuggestion by remember { mutableStateOf<Suggestion?>(null) }
    var captureDate by remember { mutableStateOf(now.toLocalDate()) }
    var lockTarget by remember { mutableStateOf<Entry?>(null) }
    var lockMinutes by remember { mutableIntStateOf(budget) }

    val status by Link.status.collectAsState()
    val alerts = rememberPendingAlerts()
    val today = now.toLocalDate()
    val rows = remember(data.agenda) { data.agenda.visible() }

    LaunchedEffect(openTab) {
        if (openTab == "briefing") {
            surface = PhoenixSurface.Briefing
            onConsumedTab()
        }
    }

    fun launchLockIn(target: Entry?, minutes: Int) {
        val (gap, picks) = pickNow(rows, now, budget)
        lockTarget = target ?: picks.firstOrNull()
        lockMinutes = minutes.coerceIn(5, 180).let { m -> if (gap in 5 until m && target == null) gap else m }
        surface = PhoenixSurface.LockIn
    }

    BackHandler(enabled = surface != PhoenixSurface.Cockpit || wheelOpen || devicesOpen) {
        when {
            wheelOpen -> wheelOpen = false
            devicesOpen -> devicesOpen = false
            surface == PhoenixSurface.S2 && selectedCourse >= 0 -> selectedCourse = -1
            surface != PhoenixSurface.LockIn -> surface = PhoenixSurface.Cockpit
        }
    }

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(PhoenixPalette.Bg)
            .safeDrawingPadding()
    ) {
        val bottom = if (maxHeight < 590.dp) 10.dp else 18.dp
        val dockWidth = minOf(336.dp, maxWidth - 28.dp)
        val inTunnel = surface == PhoenixSurface.LockIn
        val inCourseDetail = surface == PhoenixSurface.S2 && selectedCourse >= 0

        Waves(dockWidth, bottom, data.motion, boost = inTunnel)

        Box(
            Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        listOf(
                            Color(0x28020305),
                            Color(if (inTunnel) 0x55020305 else 0x80020305),
                            Color(0xDD020305)
                        )
                    )
                )
        )

        Column(
            Modifier
                .fillMaxSize()
                .padding(horizontal = 20.dp)
        ) {
            if (!inTunnel && !inCourseDetail) {
                // Minimal top status bar: left status/sync pill opens Devices; right quick chips jump to S2 / Day
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp, bottom = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    val alertsCount = alerts.size
                    val pillText = when {
                        alertsCount > 0 -> "${now.format(hm)} · $alertsCount ALERT"
                        data.host.isEmpty() -> "${now.format(hm)} · LOCAL"
                        else -> "${now.format(hm)} · ${status.substringBefore(" ·").uppercase()}"
                    }
                    val dotColor = when {
                        alertsCount > 0 -> PhoenixPalette.Amber
                        data.host.isNotEmpty() && status.startsWith("Synced") -> PhoenixPalette.Sky
                        else -> PhoenixPalette.Cream
                    }
                    Row(
                        Modifier
                            .clip(PhoenixPalette.PillShape)
                            .background(Color(0x14FFFFFF))
                            .border(1.dp, PhoenixPalette.Line, PhoenixPalette.PillShape)
                            .clickable { devicesOpen = true }
                            .padding(horizontal = 11.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp)
                    ) {
                        Image(
                            painter = painterResource(R.drawable.phoenix_logo),
                            contentDescription = "Phoenix",
                            modifier = Modifier.size(18.dp)
                        )
                        Box(Modifier.size(6.dp).background(dotColor, CircleShape))
                        Text(
                            pillText,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            color = PhoenixPalette.TextPrimary,
                            maxLines = 1
                        )
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        TopQuickPill("S2", surface == PhoenixSurface.S2) {
                            selectedCourse = -1
                            surface = if (surface == PhoenixSurface.S2) PhoenixSurface.Cockpit else PhoenixSurface.S2
                        }
                        TopQuickPill("Day", surface == PhoenixSurface.Runway) {
                            surface = if (surface == PhoenixSurface.Runway) PhoenixSurface.Cockpit else PhoenixSurface.Runway
                        }
                    }
                }
            } else if (inCourseDetail) {
                Spacer(Modifier.height(8.dp))
            }

            AnimatedContent(
                targetState = surface,
                modifier = Modifier.fillMaxSize(),
                transitionSpec = {
                    (fadeIn(tween(190)) + slideInHorizontally(tween(220)) { it / 16 }) togetherWith fadeOut(tween(120))
                },
                label = "PhoenixSurface"
            ) { target ->
                when (target) {
                    PhoenixSurface.Cockpit -> CockpitView(
                        busy = busy,
                        commit = commit,
                        data = data,
                        now = now,
                        budget = budget,
                        onBudgetChange = { mins ->
                            nowPrefs.edit().putInt("minutes", mins).apply()
                            budget = mins
                        },
                        onStartLockIn = { entry, mins -> launchLockIn(entry, mins) },
                        onOpenCapture = { suggestion ->
                            editEntry = null
                            prefillSuggestion = suggestion
                            captureDate = today
                            surface = PhoenixSurface.Capture
                        },
                        onOpenBriefing = { surface = PhoenixSurface.Briefing },
                        onOpenS2 = { selectedCourse = -1; surface = PhoenixSurface.S2 },
                        onDismissSuggestion = { id -> context.reviewed(id) }
                    )

                    PhoenixSurface.Runway -> RunwayView(
                        data = data,
                        now = now,
                        selectedDayEpoch = selectedDayEpoch,
                        busy = busy,
                        onSelectDay = { selectedDayEpoch = it },
                        onLockIn = { entry -> launchLockIn(entry, entry.minutes) },
                        onEdit = { entry ->
                            editEntry = entry
                            prefillSuggestion = null
                            captureDate = java.time.LocalDate.parse(entry.date)
                            surface = PhoenixSurface.Capture
                        },
                        onCapture = {
                            editEntry = null
                            prefillSuggestion = null
                            captureDate = java.time.LocalDate.ofEpochDay(selectedDayEpoch)
                            surface = PhoenixSurface.Capture
                        },
                        onToggle = { entry ->
                            commit("") { old ->
                                val current = old.agenda.entries.first { it.id == entry.id }
                                old.copy(agenda = old.agenda.merge(Agenda(listOf(current.toggle()))))
                            }
                        }
                    )

                    PhoenixSurface.S2 -> Semester(
                        data = data,
                        now = now,
                        busy = busy,
                        selectedCourse = selectedCourse,
                        onSelectCourse = { selectedCourse = it },
                        close = { selectedCourse = -1; surface = PhoenixSurface.Cockpit },
                        commit = commit
                    )

                    PhoenixSurface.LockIn -> FocusTunnelView(
                        target = lockTarget,
                        initialMinutes = lockMinutes,
                        pinOnLockIn = data.pinOnLockIn,
                        dndOnLockIn = data.dndOnLockIn,
                        onComplete = { completed, spentMin ->
                            commit("Block locked in · grid updated") { old ->
                                val subj = completed?.subject.orEmpty()
                                val entryId = completed?.id.orEmpty()
                                val area = if (subj.isNotEmpty()) "academic" else ""
                                var next = old.recordFocus(today, spentMin, subj, entryId, area)
                                if (completed != null) {
                                    val curr = next.agenda.entries.firstOrNull { it.id == completed.id && !it.deleted }
                                    if (curr != null && !curr.done) {
                                        next = next.copy(agenda = next.agenda.merge(Agenda(listOf(curr.toggle()))))
                                    }
                                }
                                next
                            }
                            surface = PhoenixSurface.Cockpit
                        },
                        onAbandon = { surface = PhoenixSurface.Cockpit }
                    )

                    PhoenixSurface.Capture -> CaptureView(
                        data = data,
                        now = now,
                        initialDate = captureDate,
                        edit = editEntry,
                        prefillSuggestion = prefillSuggestion,
                        onClose = {
                            editEntry = null
                            prefillSuggestion = null
                            surface = PhoenixSurface.Cockpit
                        },
                        onSave = editorCommit
                    )

                    PhoenixSurface.Briefing -> BriefingView(
                        data = data,
                        now = now,
                        budget = budget,
                        onClose = { surface = PhoenixSurface.Cockpit }
                    )
                }
            }
        }

        if (!inTunnel && !inCourseDetail) {
            Box(Modifier.align(Alignment.BottomCenter)) {
                MinimalEmblemDock(
                    surface = surface,
                    dockWidth = dockWidth,
                    bottomPadding = bottom,
                    wheelOpen = wheelOpen,
                    hoveredAction = hoveredAction,
                    motion = data.motion,
                    onSelectSurface = { next ->
                        selectedCourse = -1
                        surface = next
                    },
                    onWheelOpenChange = { wheelOpen = it },
                    onHoverChange = { hoveredAction = it },
                    onTriggerAction = { action ->
                        when (action) {
                            WheelAction.LockIn -> launchLockIn(null, budget)
                            WheelAction.Capture -> {
                                editEntry = null
                                prefillSuggestion = null
                                captureDate = if (surface == PhoenixSurface.Runway) java.time.LocalDate.ofEpochDay(selectedDayEpoch) else today
                                surface = PhoenixSurface.Capture
                            }
                            WheelAction.Briefing -> surface = PhoenixSurface.Briefing
                            WheelAction.S2 -> {
                                selectedCourse = -1
                                surface = if (surface == PhoenixSurface.S2) PhoenixSurface.Runway else PhoenixSurface.S2
                            }
                        }
                    }
                )
            }
        }

        RadialCommandWheelOverlay(
            open = wheelOpen,
            hovered = hoveredAction,
            motion = data.motion,
            bottomPadding = bottom,
            onHover = { hoveredAction = it },
            onDismiss = { wheelOpen = false; hoveredAction = null },
            onSelect = { action ->
                wheelOpen = false
                hoveredAction = null
                when (action) {
                    WheelAction.LockIn -> launchLockIn(null, budget)
                    WheelAction.Capture -> {
                        editEntry = null
                        prefillSuggestion = null
                        captureDate = if (surface == PhoenixSurface.Runway) java.time.LocalDate.ofEpochDay(selectedDayEpoch) else today
                        surface = PhoenixSurface.Capture
                    }
                    WheelAction.Briefing -> surface = PhoenixSurface.Briefing
                    WheelAction.S2 -> {
                        selectedCourse = -1
                        surface = if (surface == PhoenixSurface.S2) PhoenixSurface.Runway else PhoenixSurface.S2
                    }
                }
            }
        )

        if (devicesOpen) {
            DevicesPanel(
                data = data,
                busy = busy,
                close = { devicesOpen = false },
                commit = commit,
                restoreCommit = restoreCommit
            )
        }
    }
}

@Composable
private fun TopQuickPill(label: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .clip(PhoenixPalette.PillShape)
            .background(if (selected) Color(0x28389EF8) else Color(0x0DFFFFFF))
            .border(1.dp, if (selected) PhoenixPalette.LineStrong else PhoenixPalette.Line, PhoenixPalette.PillShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 6.dp)
    ) {
        Text(
            label,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            color = if (selected) PhoenixPalette.SkyIce else PhoenixPalette.TextSecondary
        )
    }
}

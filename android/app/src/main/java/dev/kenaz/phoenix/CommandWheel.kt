package dev.kenaz.phoenix

import android.animation.ValueAnimator
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

internal enum class PhoenixSurface { Cockpit, Runway, S2, LockIn, Capture, Briefing }
internal enum class WheelAction { LockIn, Capture, Briefing, S2 }

private data class SectorDef(
    val action: WheelAction,
    val label: String,
    val hint: String,
    val startAngle: Float,
    val iconPath: String
)

private val wheelSectors = listOf(
    SectorDef(WheelAction.LockIn, "Lock In", "12:00 · Enter Lock-In", -132f, "M12 19V5m0 0l-5 5m5-5l5 5"),
    SectorDef(WheelAction.Capture, "Capture", "03:00 · Quick Capture", -42f, "M12 5v14M5 12h14"),
    SectorDef(WheelAction.Briefing, "Briefing", "06:00 · Voice Briefing", 48f, "M5 10v4m4-7v10m4-8v6m4-4v2"),
    SectorDef(WheelAction.S2, "S2 & Day", "09:00 · S2 Academics", 138f, "M4 6h16v12H4zM8 3v3m8-3v3M4 10h16")
)

private const val EMBLEM_PATH = "M1 4l12 8 3 8 3-8 12-8-5 10-10 14L6 14zM16 3l3 5-3 7-3-7z"

@Composable
internal fun MinimalEmblemDock(
    surface: PhoenixSurface,
    dockWidth: Dp,
    bottomPadding: Dp,
    wheelOpen: Boolean,
    hoveredAction: WheelAction?,
    motion: Boolean,
    onSelectSurface: (PhoenixSurface) -> Unit,
    onWheelOpenChange: (Boolean) -> Unit,
    onHoverChange: (WheelAction?) -> Unit,
    onTriggerAction: (WheelAction) -> Unit
) {
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val animated = motion && ValueAnimator.areAnimatorsEnabled()
    val deadzonePx = with(density) { 28.dp.toPx() }
    val dragOpenPx = with(density) { 16.dp.toPx() }
    val outerLimitPx = with(density) { 150.dp.toPx() }

    fun classifyOffset(offsetFromCenter: Offset): WheelAction? {
        val dist = hypot(offsetFromCenter.x, offsetFromCenter.y)
        if (dist < deadzonePx || dist > outerLimitPx) return null
        val deg = ((atan2(offsetFromCenter.y, offsetFromCenter.x) * 180.0 / PI) + 360.0) % 360.0
        return when {
            deg >= 225.0 && deg < 315.0 -> WheelAction.LockIn
            deg >= 315.0 || deg < 45.0 -> WheelAction.Capture
            deg >= 45.0 && deg < 135.0 -> WheelAction.Briefing
            else -> WheelAction.S2
        }
    }

    val cockpitActive = surface == PhoenixSurface.Cockpit
    val secondaryActive = surface == PhoenixSurface.Runway || surface == PhoenixSurface.S2

    Box(
        Modifier
            .fillMaxWidth()
            .padding(bottom = bottomPadding),
        contentAlignment = Alignment.BottomCenter
    ) {
        // Minimal 2-button glass dock
        Row(
            Modifier
                .width(dockWidth)
                .height(60.dp)
                .clip(PhoenixPalette.PillShape)
                .background(
                    Brush.linearGradient(
                        listOf(Color(0x28CCE9FF), Color(0x0A080B10), Color(0x1FFFDFB4))
                    )
                )
                .border(1.dp, PhoenixPalette.DockRim, PhoenixPalette.PillShape)
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            DockSideTab(
                label = "Cockpit",
                iconPath = "M3 10 12 3l9 7v9a2 2 0 0 1-2 2h-5v-7h-4v7H5a2 2 0 0 1-2-2Z",
                selected = cockpitActive,
                modifier = Modifier.weight(1f)
            ) { onSelectSurface(PhoenixSurface.Cockpit) }

            Spacer(Modifier.width(68.dp))

            DockSideTab(
                label = if (surface == PhoenixSurface.S2) "S2" else "Day",
                iconPath = "M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2ZM7 3v4m10-4v4M3 10h18",
                selected = secondaryActive,
                modifier = Modifier.weight(1f)
            ) {
                onSelectSurface(if (surface == PhoenixSurface.Runway) PhoenixSurface.S2 else PhoenixSurface.Runway)
            }
        }

        // Anchored Phoenix Emblem Hub
        val orbScale by animateFloatAsState(
            targetValue = if (wheelOpen) 0.90f else 1f,
            animationSpec = if (animated) spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium) else tween(0),
            label = "EmblemScale"
        )
        var localCenter by remember { mutableStateOf(Offset.Zero) }
        val currentWheelOpen by rememberUpdatedState(wheelOpen)
        val currentOnWheelOpenChange by rememberUpdatedState(onWheelOpenChange)
        val currentOnHoverChange by rememberUpdatedState(onHoverChange)
        val currentOnTriggerAction by rememberUpdatedState(onTriggerAction)
        val orbAlpha by animateFloatAsState(
            targetValue = if (wheelOpen) 0f else 1f,
            animationSpec = tween(if (animated) 140 else 0),
            label = "EmblemAlpha"
        )
        Box(
            Modifier
                .padding(bottom = 4.dp)
                .size(62.dp)
                .graphicsLayer { scaleX = orbScale; scaleY = orbScale; alpha = orbAlpha }
                .onGloballyPositioned { coords ->
                    localCenter = Offset(coords.size.width / 2f, coords.size.height / 2f)
                }
                .clip(CircleShape)
                .background(
                    Brush.radialGradient(
                        listOf(Color(0x36CCE9FF), Color(0xFF0E1520), Color(0xFF070A10))
                    )
                )
                .border(
                    width = if (wheelOpen) 1.5.dp else 1.dp,
                    brush = Brush.linearGradient(
                        if (wheelOpen) listOf(PhoenixPalette.AmberCream, PhoenixPalette.Sky)
                        else listOf(PhoenixPalette.Sky, PhoenixPalette.AmberCream.copy(alpha = 0.45f))
                    ),
                    shape = CircleShape
                )
                .semantics { contentDescription = "Phoenix Command Wheel" }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val startPos = down.position
                        val wasOpen = currentWheelOpen
                        var openedByHold = false
                        var lastSector: WheelAction? = null

                        val holdJob = scope.launch {
                            delay(175L)
                            if (!wasOpen) {
                                openedByHold = true
                                currentOnWheelOpenChange(true)
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            }
                        }

                        var pointerUp = false
                        var endOffset = startPos - localCenter
                        while (!pointerUp) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull { it.id == down.id } ?: break
                            endOffset = change.position - localCenter
                            if (!change.pressed) {
                                pointerUp = true
                                change.consume()
                            } else {
                                val dragDist = hypot(change.position.x - startPos.x, change.position.y - startPos.y)
                                if (!openedByHold && !wasOpen && dragDist > dragOpenPx) {
                                    holdJob.cancel()
                                    openedByHold = true
                                    currentOnWheelOpenChange(true)
                                }
                                if (openedByHold || wasOpen) {
                                    val next = classifyOffset(endOffset)
                                    if (next != lastSector) {
                                        lastSector = next
                                        currentOnHoverChange(next)
                                        if (next != null) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    }
                                    change.consume()
                                }
                            }
                        }
                        holdJob.cancel()

                        if (openedByHold) {
                            val chosen = classifyOffset(endOffset)
                            currentOnHoverChange(null)
                            currentOnWheelOpenChange(false)
                            if (chosen != null) currentOnTriggerAction(chosen)
                        } else {
                            // Short tap toggles the wheel cleanly
                            currentOnHoverChange(null)
                            currentOnWheelOpenChange(!wasOpen)
                        }
                    }
                },
            contentAlignment = Alignment.Center
        ) {
            Glyph(EMBLEM_PATH, PhoenixPalette.AmberCream, logo = true)
        }
    }
}

@Composable
private fun DockSideTab(
    label: String,
    iconPath: String,
    selected: Boolean,
    modifier: Modifier,
    onClick: () -> Unit
) {
    val tint = if (selected) PhoenixPalette.TextPrimary else PhoenixPalette.TextSecondary
    Box(
        modifier
            .height(48.dp)
            .clip(PhoenixPalette.PillShape)
            .background(
                if (selected) Brush.linearGradient(listOf(Color(0x363DA4FF), Color(0x181B72E8)))
                else Brush.linearGradient(listOf(Color.Transparent, Color.Transparent))
            )
            .then(
                if (selected) Modifier.border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.PillShape)
                else Modifier
            )
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Tab,
                onClick = onClick
            ),
        contentAlignment = Alignment.Center
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Glyph(iconPath, if (selected) PhoenixPalette.Sky else tint)
            Text(
                label,
                fontSize = 12.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                color = tint
            )
        }
    }
}

@Composable
internal fun RadialCommandWheelOverlay(
    open: Boolean,
    hovered: WheelAction?,
    motion: Boolean,
    bottomPadding: Dp,
    onHover: (WheelAction?) -> Unit,
    onDismiss: () -> Unit,
    onSelect: (WheelAction) -> Unit
) {
    if (!open) return
    val animated = motion && ValueAnimator.areAnimatorsEnabled()
    val progress = remember { List(4) { Animatable(if (animated) 0f else 1f) } }
    LaunchedEffect(open, animated) {
        if (!animated) {
            progress.forEach { it.snapTo(1f) }
        } else {
            progress.forEachIndexed { i, anim ->
                launch {
                    delay(i * 42L)
                    anim.animateTo(1f, spring(dampingRatio = 0.68f, stiffness = 420f))
                }
            }
        }
    }

    val parsedIcons = remember { wheelSectors.map { PathParser().parsePathString(it.iconPath).toPath() } }
    val density = LocalDensity.current
    val wheelSize = 236.dp
    val wheelCenterOffsetFromBottom = bottomPadding + 132.dp

    Box(
        Modifier
            .fillMaxSize()
            .background(Color(0xCC020408))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss
            )
    ) {
        // Floating label pill above the wheel (kept readable above thumb)
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = wheelCenterOffsetFromBottom + wheelSize / 2 + 14.dp)
                .clip(PhoenixPalette.PillShape)
                .background(PhoenixPalette.Panel2)
                .border(1.dp, PhoenixPalette.LineStrong, PhoenixPalette.PillShape)
                .padding(horizontal = 14.dp, vertical = 6.dp)
        ) {
            val readout = wheelSectors.firstOrNull { it.action == hovered }?.hint ?: "Tap or drag · Center cancels"
            Text(readout, fontSize = 11.sp, fontFamily = FontFamily.Monospace, color = PhoenixPalette.TextPrimary)
        }

        // Radial 4-sector ring
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = wheelCenterOffsetFromBottom - wheelSize / 2)
                .size(wheelSize)
                .pointerInput(Unit) {
                    val half = with(density) { (wheelSize / 2).toPx() }
                    val dead = with(density) { 30.dp.toPx() }
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val offset = down.position - Offset(half, half)
                        val dist = hypot(offset.x, offset.y)
                        val sector = if (dist < dead || dist > half + 18f) null else {
                            val deg = ((atan2(offset.y, offset.x) * 180.0 / PI) + 360.0) % 360.0
                            when {
                                deg >= 225.0 && deg < 315.0 -> WheelAction.LockIn
                                deg >= 315.0 || deg < 45.0 -> WheelAction.Capture
                                deg >= 45.0 && deg < 135.0 -> WheelAction.Briefing
                                else -> WheelAction.S2
                            }
                        }
                        onHover(sector)
                        down.consume()
                        var up = false
                        var finalSector = sector
                        while (!up) {
                            val ev = awaitPointerEvent()
                            val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                            val d2 = ch.position - Offset(half, half)
                            val dist2 = hypot(d2.x, d2.y)
                            finalSector = if (dist2 < dead || dist2 > half + 18f) null else {
                                val deg2 = ((atan2(d2.y, d2.x) * 180.0 / PI) + 360.0) % 360.0
                                when {
                                    deg2 >= 225.0 && deg2 < 315.0 -> WheelAction.LockIn
                                    deg2 >= 315.0 || deg2 < 45.0 -> WheelAction.Capture
                                    deg2 >= 45.0 && deg2 < 135.0 -> WheelAction.Briefing
                                    else -> WheelAction.S2
                                }
                            }
                            onHover(finalSector)
                            if (!ch.pressed) {
                                up = true
                                ch.consume()
                            }
                        }
                        if (finalSector != null) onSelect(finalSector) else onDismiss()
                    }
                }
        ) {
            Canvas(Modifier.fillMaxSize()) {
                val cx = size.width / 2f
                val cy = size.height / 2f
                val outerR = size.minDimension * 0.45f
                val innerR = size.minDimension * 0.23f
                val innerBandOuter = size.minDimension * 0.21f
                val innerBandInner = size.minDimension * 0.145f

                wheelSectors.forEachIndexed { idx, sector ->
                    val p = progress[idx].value
                    if (p <= 0.02f) return@forEachIndexed
                    val active = hovered == sector.action
                    val sweep = 84f
                    val sR = outerR * (0.55f + 0.45f * p)
                    val sInner = innerR * (0.55f + 0.45f * p)

                    val startRad = Math.toRadians(sector.startAngle.toDouble())
                    val endRad = Math.toRadians((sector.startAngle + sweep).toDouble())

                    val wedge = Path().apply {
                        moveTo(cx + (sInner * cos(startRad)).toFloat(), cy + (sInner * sin(startRad)).toFloat())
                        lineTo(cx + (sR * cos(startRad)).toFloat(), cy + (sR * sin(startRad)).toFloat())
                        arcTo(
                            rect = androidx.compose.ui.geometry.Rect(cx - sR, cy - sR, cx + sR, cy + sR),
                            startAngleDegrees = sector.startAngle,
                            sweepAngleDegrees = sweep,
                            forceMoveTo = false
                        )
                        lineTo(cx + (sInner * cos(endRad)).toFloat(), cy + (sInner * sin(endRad)).toFloat())
                        arcTo(
                            rect = androidx.compose.ui.geometry.Rect(cx - sInner, cy - sInner, cx + sInner, cy + sInner),
                            startAngleDegrees = sector.startAngle + sweep,
                            sweepAngleDegrees = -sweep,
                            forceMoveTo = false
                        )
                        close()
                    }
                    drawPath(wedge, if (active) Color(0xFFF5EFE2) else Color(0xFF141923))
                    drawPath(
                        wedge,
                        color = if (active) Color.White else Color(0x26EBF0F8),
                        style = Stroke(width = 1.2.dp.toPx())
                    )

                    // Inner illuminated petal band (matches b991839e mp4 reference)
                    val petalOuter = innerBandOuter * (if (active) 1.05f else 1f) * (0.6f + 0.4f * p)
                    val petalInner = innerBandInner * (0.6f + 0.4f * p)
                    val petal = Path().apply {
                        moveTo(cx + (petalInner * cos(startRad)).toFloat(), cy + (petalInner * sin(startRad)).toFloat())
                        lineTo(cx + (petalOuter * cos(startRad)).toFloat(), cy + (petalOuter * sin(startRad)).toFloat())
                        arcTo(
                            rect = androidx.compose.ui.geometry.Rect(cx - petalOuter, cy - petalOuter, cx + petalOuter, cy + petalOuter),
                            startAngleDegrees = sector.startAngle,
                            sweepAngleDegrees = sweep,
                            forceMoveTo = false
                        )
                        lineTo(cx + (petalInner * cos(endRad)).toFloat(), cy + (petalInner * sin(endRad)).toFloat())
                        arcTo(
                            rect = androidx.compose.ui.geometry.Rect(cx - petalInner, cy - petalInner, cx + petalInner, cy + petalInner),
                            startAngleDegrees = sector.startAngle + sweep,
                            sweepAngleDegrees = -sweep,
                            forceMoveTo = false
                        )
                        close()
                    }
                    drawPath(petal, if (active) Color.White else Color(0x2DF5E6CC))

                    // Icon at sector midpoint
                    val midAngle = Math.toRadians((sector.startAngle + sweep / 2f).toDouble())
                    val iconR = (sInner + sR) * 0.48f
                    val ix = cx + (iconR * cos(midAngle)).toFloat()
                    val iy = cy + (iconR * sin(midAngle)).toFloat() - 6.dp.toPx()
                    val iconScale = 0.78f * this.density
                    val iconColor = if (active) Color(0xFF0C111A) else PhoenixPalette.Sky
                    scale(scaleX = iconScale, scaleY = iconScale, pivot = Offset(ix, iy)) {
                        translate(left = ix - 12f, top = iy - 12f) {
                            drawPath(
                                parsedIcons[idx],
                                color = iconColor,
                                style = Stroke(width = 1.85f, cap = StrokeCap.Round, join = StrokeJoin.Round)
                            )
                        }
                    }
                }

                // Center cancel anchor ring
                drawCircle(
                    color = Color(0xFF0A0D14),
                    radius = size.minDimension * 0.13f,
                    center = Offset(cx, cy)
                )
                drawCircle(
                    color = if (hovered == null) PhoenixPalette.AmberCream else PhoenixPalette.Line,
                    radius = size.minDimension * 0.13f,
                    center = Offset(cx, cy),
                    style = Stroke(width = 1.4.dp.toPx())
                )
            }

            // Crisp sector labels rendered via Compose Text for clean readability
            wheelSectors.forEachIndexed { idx, sector ->
                val p = progress[idx].value
                if (p > 0.35f) {
                    val active = hovered == sector.action
                    val offset = when (sector.action) {
                        WheelAction.LockIn -> Modifier.align(Alignment.TopCenter).padding(top = 48.dp)
                        WheelAction.Capture -> Modifier.align(Alignment.CenterEnd).padding(end = 26.dp, top = 20.dp)
                        WheelAction.Briefing -> Modifier.align(Alignment.BottomCenter).padding(bottom = 26.dp)
                        WheelAction.S2 -> Modifier.align(Alignment.CenterStart).padding(start = 24.dp, top = 20.dp)
                    }
                    Text(
                        sector.label,
                        modifier = offset.graphicsLayer { alpha = p },
                        fontSize = 10.sp,
                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                        color = if (active) Color(0xFF0C111A) else PhoenixPalette.TextPrimary
                    )
                }
            }

            // Center Phoenix glyph
            Box(Modifier.align(Alignment.Center)) {
                Glyph(EMBLEM_PATH, PhoenixPalette.AmberCream, logo = true)
            }
        }
    }
}

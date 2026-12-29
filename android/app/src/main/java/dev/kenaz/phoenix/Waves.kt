package dev.kenaz.phoenix

import android.animation.ValueAnimator
import android.graphics.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.unit.Dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlin.math.*

private const val STEPS = 48

@Composable
internal fun Waves(width: Dp, bottom: Dp, animate: Boolean, boost: Boolean = false) {
    val seconds = remember { mutableFloatStateOf(0f) }
    val boostState by rememberUpdatedState(boost)
    LaunchedEffect(animate) {
        if (animate && ValueAnimator.areAnimatorsEnabled()) {
            val start = withFrameNanos { it }
            var previous = 0L
            while (true) {
                withFrameNanos { now ->
                    val tick = (now - start) * 30 / 1_000_000_000L
                    if (tick > previous) {
                        val dt = (tick - previous) / 30f
                        previous = tick
                        seconds.floatValue += dt * (if (boostState) 1.3f else 1f)
                    }
                }
            }
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val w = maxWidth.value
        val h = maxHeight.value
        if (w <= 0 || h <= 0) return@BoxWithConstraints
        val dock = width.value.roundToInt().coerceAtLeast(1)
        val x = (w - dock) / 2
        val y = h - bottom.value - 60f
        val frames = remember(w, h, dock, y) { mutableStateOf<List<Bitmap>>(emptyList()) }
        LaunchedEffect(frames) {
            frames.value = withContext(Dispatchers.Default) {
                val glass = Refraction(dock)
                val scene = Scene(w, h)
                List(STEPS + 1) { i ->
                    ensureActive()
                    glass.render(scene, x, y, i * 2f / STEPS - 1f)
                }
            }
        }
        Spacer(Modifier.fillMaxSize().drawWithCache {
            val scene = Scene(w, h)
            onDrawBehind {
                val c = drawContext.canvas.nativeCanvas
                c.save()
                c.scale(density, density)
                scene.background(c)
                c.restore()
            }
        })
        Spacer(Modifier.fillMaxSize().graphicsLayer().drawWithCache {
            val scene = Scene(w, h)
            val lens = Path().apply {
                addRoundRect(x, y, x + dock, y + 60f, 30f, 30f, Path.Direction.CW)
            }
            val filter = Paint(Paint.FILTER_BITMAP_FLAG).apply {
                colorFilter = ColorMatrixColorFilter(ColorMatrix().apply {
                    setSaturation(1.22f)
                    postConcat(ColorMatrix().apply { setScale(1.12f, 1.12f, 1.12f, 1f) })
                })
            }
            onDrawBehind {
                val time = seconds.floatValue
                val drift = sin(time * .58f)
                val swell = sin(time * .86f)
                val phase = .5f * (drift + swell)
                val c = drawContext.canvas.nativeCanvas
                c.save()
                c.scale(density, density)
                scene.waves(c, drift, swell)
                scene.tail(c, phase)
                val cache = frames.value
                if (cache.isNotEmpty()) {
                    c.clipPath(lens)
                    val pos = (phase + 1f) * (STEPS / 2)
                    val i = pos.toInt()
                    filter.alpha = 255
                    c.drawBitmap(cache[i], x, y, filter)
                    if (i < STEPS) {
                        filter.alpha = ((pos - i) * 255).roundToInt()
                        c.drawBitmap(cache[i + 1], x, y, filter)
                    }
                }
                c.restore()
            }
        })
    }
}

private class Ribbon(val count: Int, val stops: IntArray, val opacity: (Float) -> Float) {
    private val segments = 40
    private val points = FloatArray(count * segments * 4)
    private val alpha = IntArray(stops.size) { group ->
        val first = if (group == 0) 0 else stops[group - 1]
        (255 * opacity((first + stops[group] - 1) * .5f / count)).roundToInt()
    }

    fun draw(
        c: Canvas, p: Paint,
        crestColor: Int, bodyColor: Int, crestStops: Int,
        x0: Float, x1: Float, x2: Float, x3: Float,
        y0: Float, y1: Float, y2: Float, y3: Float,
        d0: Float, d1: Float, d2: Float, d3: Float
    ) {
        var lastX = x0
        var lastY = y0
        var lastDelta = d0
        for (s in 1..segments) {
            val t = s.toFloat() / segments
            val u = 1f - t
            val a = u * u * u
            val b = 3 * u * u * t
            val k = 3 * u * t * t
            val l = t * t * t
            val x = a * x0 + b * x1 + k * x2 + l * x3
            val y = a * y0 + b * y1 + k * y2 + l * y3
            val delta = a * d0 + b * d1 + k * d2 + l * d3
            var offset = (s - 1) * 4
            for (i in 0 until count) {
                points[offset] = lastX
                points[offset + 1] = lastY + lastDelta * i
                points[offset + 2] = x
                points[offset + 3] = y + delta * i
                offset += segments * 4
            }
            lastX = x
            lastY = y
            lastDelta = delta
        }
        var start = 0
        for (i in stops.indices) {
            val end = stops[i] * segments * 4
            p.color = if (i < crestStops) crestColor else bodyColor
            p.alpha = alpha[i]
            c.drawLines(points, start, end - start, p)
            start = end
        }
    }
}

private class Scene(val w: Float, val h: Float) {
    private fun glow(x: Float, y: Float, radius: Float, color: Int) = Paint().apply {
        shader = RadialGradient(w * x, h * y, w * radius, color, color and 0xffffff, Shader.TileMode.CLAMP)
    }
    private val lights = listOf(
        glow(.78f, .22f, .64f, 0x421b72e8),
        glow(.20f, .72f, .52f, 0x26f2aa52),
        glow(.68f, .90f, .48f, 0x303da4ff)
    )
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = .72f
    }
    private val main = Ribbon(115, intArrayOf(2, 5, 9, 14, 21, 30, 42, 60, 84, 115)) { .03f + .34f * (1 - it).pow(7f) }
    private val lower = Ribbon(26, intArrayOf(5, 10, 15, 20, 26)) { .12f * (1 - it) }

    fun background(c: Canvas) {
        c.drawColor(Color.rgb(3, 4, 7))
        for (light in lights) c.drawPaint(light)
    }

    fun waves(c: Canvas, drift: Float, swell: Float) {
        main.draw(
            c, stroke,
            Color.rgb(255, 223, 180), Color.rgb(124, 198, 255), 3,
            -5f, w * (.35f + .07f * swell), w * (.68f - .06f * drift), w + 6,
            h * (.56f + .023f * drift), h * (.58f + .077f * swell), h * (.30f - .081f * drift), h * (.39f + .035f * swell),
            h * .18f / 115, -h * .23f / 115, h * .48f / 115, h * .10f / 115
        )
    }

    fun tail(c: Canvas, phase: Float) {
        lower.draw(
            c, stroke,
            Color.rgb(255, 223, 180), Color.rgb(124, 198, 255), 1,
            0f, w * .45f, w * .54f, w,
            h - 23, h - 130 + phase * 45, h - 20 + phase * 45, h - 99,
            -.8f, 0f, 0f, 1f
        )
    }
}

private class Refraction(val width: Int) {
    private val source = Bitmap.createBitmap(width * 2, 120, Bitmap.Config.ARGB_8888)
    private val canvas = Canvas(source)
    private val pixels = IntArray(width * 240)
    private val output = IntArray(width * 60)
    private val samples = IntArray(output.size) { index ->
        val x = index % width
        val y = index / width
        val radius = min(30, width / 2)
        val dx = x - x.coerceIn(radius, width - radius)
        val dy = y - 30
        val bend = .1f + .67f * (hypot(dx.toFloat(), dy.toFloat()) / 30).coerceAtMost(1f).pow(5)
        val u = ((x - dx * bend) * 2).roundToInt().coerceIn(0, width * 2 - 1)
        val v = ((y - dy * bend) * 2).roundToInt().coerceIn(0, 119)
        v * width * 2 + u
    }

    fun render(scene: Scene, x: Float, y: Float, phase: Float): Bitmap {
        canvas.save()
        canvas.scale(2f, 2f)
        canvas.translate(-x, -y)
        scene.background(canvas)
        scene.tail(canvas, phase)
        canvas.restore()
        source.getPixels(pixels, 0, width * 2, 0, 0, width * 2, 120)
        for (i in samples.indices) output[i] = pixels[samples[i]]
        return Bitmap.createBitmap(output, width, 60, Bitmap.Config.ARGB_8888).apply {
            density = Bitmap.DENSITY_NONE
        }
    }
}

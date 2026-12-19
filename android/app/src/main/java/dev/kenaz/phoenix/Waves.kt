package dev.kenaz.phoenix

import android.animation.ValueAnimator
import android.graphics.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.unit.Dp
import kotlin.math.*

@Composable
internal fun Waves(width: Dp, bottom: Dp) {
    val seconds = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        if (ValueAnimator.areAnimatorsEnabled()) {
            val start = withFrameNanos { it }
            var last = start
            while (true) {
                withFrameNanos { now ->
                    if (now - last >= 32_000_000L) {
                        seconds.floatValue = (now - start) / 1e9f
                        last = now
                    }
                }
            }
        }
    }
    Spacer(Modifier.fillMaxSize().drawWithCache {
        val w = size.width / density
        val h = size.height / density
        val glass = Refraction(width.value.roundToInt().coerceAtLeast(1))
        val x = (w - glass.width) / 2
        val y = h - bottom.value - 64
        val lens = Path().apply {
            addRoundRect(x, y, x + glass.width, y + 64, 32f, 32f, Path.Direction.CW)
        }
        val scene = Scene(w, h)
        onDrawBehind {
            val time = seconds.floatValue
            val canvas = drawContext.canvas.nativeCanvas
            canvas.save()
            canvas.scale(density, density)
            scene.paint(canvas, time, false)
            glass.render(scene, x, y, time)
            canvas.clipPath(lens)
            canvas.drawBitmap(glass.image, x, y, glass.filter)
            canvas.restore()
        }
    })
}

private class Scene(val w: Float, val h: Float) {
    private fun glow(x: Float, y: Float, radius: Float, color: Int) = Paint().apply {
        shader = RadialGradient(w*x, h*y, w*radius, color, color and 0xffffff, Shader.TileMode.CLAMP)
    }
    private val lights = listOf(
        glow(.76f,.48f,.68f,0xff6f17e2.toInt()),
        glow(.16f,.61f,.5f,0xff350c68.toInt()),
        glow(.7f,.95f,.44f,0xff401482.toInt())
    )
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = .72f
    }
    private val path = Path()
    private val alphas = IntArray(115) { ((.04f + .44f * (1f - it / 115f).pow(8)) * 255).roundToInt() }

    fun paint(c: Canvas, seconds: Float, dockOnly: Boolean) {
        c.drawColor(Color.BLACK)
        for (light in lights) c.drawPaint(light)
        val drift = sin(seconds * .65f)
        val swell = sin(seconds * .93f)
        if (!dockOnly || h < 480f) {
            stroke.color = Color.rgb(217,185,255)
            for (i in alphas.indices) {
                val t = i / 115f
                path.rewind()
                path.moveTo(-5f, h*(.56f + t*.18f + .023f*drift))
                path.cubicTo(w*(.35f + .07f*swell), h*(.58f - t*.23f + .077f*swell),
                    w*(.68f - .06f*drift), h*(.3f + t*.48f - .081f*drift),
                    w+6, h*(.39f + t*.1f + .035f*swell))
                stroke.alpha = alphas[i]
                c.drawPath(path, stroke)
            }
        }
        stroke.color = Color.rgb(196,148,255)
        for (i in 0 until 26) {
            path.rewind()
            path.moveTo(0f, h-23-i*.8f)
            path.cubicTo(w*.45f,h-130+drift*45,w*.54f,h-20+swell*45,w,h-99+i)
            stroke.alpha = (31 * (1f - i / 26f)).roundToInt()
            c.drawPath(path, stroke)
        }
    }
}

// Repaint only the narrow strip behind the dock at 2x. Reuse the convex
// sample map and buffers for every frame until the window changes size.
private class Refraction(val width: Int) {
    private val source = Bitmap.createBitmap(width*2, 128, Bitmap.Config.ARGB_8888)
    private val canvas = Canvas(source)
    val image = Bitmap.createBitmap(width, 64, Bitmap.Config.ARGB_8888).apply { density = Bitmap.DENSITY_NONE }
    val filter = Paint(Paint.FILTER_BITMAP_FLAG).apply {
        colorFilter = ColorMatrixColorFilter(ColorMatrix().apply {
            setSaturation(1.3f)
            postConcat(ColorMatrix().apply { setScale(1.18f, 1.18f, 1.18f, 1f) })
        })
    }
    private val pixels = IntArray(width * 256)
    private val output = IntArray(width * 64)
    private val samples = IntArray(output.size) { index ->
        val x = index % width
        val y = index / width
        val radius = min(32, width / 2)
        val dx = x - x.coerceIn(radius, width - radius)
        val dy = y - 32
        val bend = .1f + .67f * (hypot(dx.toFloat(), dy.toFloat()) / 32).coerceAtMost(1f).pow(5)
        val u = ((x - dx*bend)*2).roundToInt().coerceIn(0,width*2-1)
        val v = ((y - dy*bend)*2).roundToInt().coerceIn(0,127)
        v * width * 2 + u
    }

    fun render(scene: Scene, x: Float, y: Float, time: Float) {
        canvas.save()
        canvas.scale(2f,2f)
        canvas.translate(-x,-y)
        scene.paint(canvas, time, true)
        canvas.restore()
        source.getPixels(pixels, 0, width*2, 0, 0, width*2, 128)
        for (i in samples.indices) output[i] = pixels[samples[i]]
        image.setPixels(output, 0, width, 0, 0, width, 64)
    }
}

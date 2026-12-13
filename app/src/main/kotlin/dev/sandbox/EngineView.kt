package dev.sandbox

import android.content.Context
import android.os.Build
import android.util.AttributeSet
import android.util.Log
import android.view.Choreographer
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import java.util.Locale

/**
 * EngineView: SurfaceView с vsync-циклом через Choreographer.
 *
 * В движок передаётся размер СЕТКИ СИМУЛЯЦИИ (tier), а не пиксели экрана.
 * Касания мапятся в клетки по той же letterbox-формуле, что и рендер.
 * В режиме отладки рендер рисует границы клеток, а сюда собирается статистика.
 */
class EngineView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : SurfaceView(context, attrs, defStyle), SurfaceHolder.Callback, Choreographer.FrameCallback {

    private var engineHandle: Long = 0L
    private var isRunning: Boolean = false
    private var frameCount: Int = 0
    private var lastStatsLine: String = ""

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

    /** Режим отладки: границы клеток в рендере + тайминги в logcat и в UI. */
    var debugMode: Boolean = false
        set(value) {
            field = value
            if (nativeLoadError == null) {
                nativeSetDebug(value)
            }
        }

    /** Последняя строка статистики — для DebugBar в Compose. */
    fun lastStats(): String = lastStatsLine

    override fun surfaceCreated(holder: SurfaceHolder) {
        if (nativeLoadError != null) {
            Log.e(TAG, "нативные библиотеки не загрузились: $nativeLoadError")
            return
        }

        engineHandle = nativeCreate(holder.surface, GRID_W, GRID_H)

        if (engineHandle == 0L) {
            Log.e(
                TAG,
                "engine_create вернул null для сетки ${GRID_W}x${GRID_H} " +
                    "(MAX_CELLS=${nativeMaxCells()})"
            )
            return
        }

        Log.i(
            TAG,
            "engine-core ${nativeVersion()} created: grid=${GRID_W}x${GRID_H} " +
                "surface=${width}x${height} abis=${Build.SUPPORTED_ABIS.joinToString()}"
        )
        isRunning = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // Ресайз поверхности обрабатывается в рендере (вьюпорт пересчитывается каждый кадр)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        isRunning = false
        Choreographer.getInstance().removeFrameCallback(this)
        if (nativeLoadError == null) {
            nativeDestroy()
        }
        engineHandle = 0L
    }

    override fun doFrame(frameTimeNanos: Long) {
        if (!isRunning) return

        nativeStep()
        nativeRender()

        frameCount++
        if (frameCount % STATS_INTERVAL == 0) {
            val s = nativeStats()
            lastStatsLine = String.format(
                Locale.US,
                "sim %.2f ms  render %.2f ms  frame %.2f ms  tier %d",
                s[0], s[1], s[2], s[3].toInt()
            )
            if (debugMode) {
                Log.d(TAG, lastStatsLine)
            }
        }

        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (engineHandle == 0L || nativeLoadError != null) return true

        val (gx, gy) = toGridCoords(event.x, event.y)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
                nativeInput(gx, gy, currentMaterial, ACTION_DOWN)
            MotionEvent.ACTION_MOVE ->
                nativeInput(gx, gy, currentMaterial, ACTION_MOVE)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP ->
                nativeInput(gx, gy, currentMaterial, ACTION_UP)
        }
        return true
    }

    /**
     * Пиксели экрана -> координаты клетки сетки.
     * Та же формула letterbox, что в EngineBridge.cpp: сетка вписана по ширине
     * и отцентрована по вертикали.
     */
    private fun toGridCoords(sx: Float, sy: Float): Pair<Float, Float> {
        val vw = width.toFloat()
        val vh = height.toFloat()
        if (vw <= 0f || vh <= 0f) return 0f to 0f

        var rw = vw
        var rh = vw * GRID_H / GRID_W
        if (rh > vh) {
            rh = vh
            rw = vh * GRID_W / GRID_H
        }
        val left = (vw - rw) / 2f
        val top = (vh - rh) / 2f

        val gx = ((sx - left) / rw * GRID_W).coerceIn(0f, (GRID_W - 1).toFloat())
        val gy = ((sy - top) / rh * GRID_H).coerceIn(0f, (GRID_H - 1).toFloat())
        return gx to gy
    }

    /** Текущий материал (устанавливается из UI). */
    var currentMaterial: Byte = 1 // Sand

    private external fun nativeCreate(surface: Surface, width: Int, height: Int): Long
    private external fun nativeStep()
    private external fun nativeRender()
    private external fun nativeSetDebug(enabled: Boolean)
    private external fun nativeInput(x: Float, y: Float, mat: Byte, action: Byte)
    private external fun nativeStats(): FloatArray
    private external fun nativeVersion(): String
    private external fun nativeMaxCells(): Long
    private external fun nativeDestroy()

    companion object {
        private const val TAG = "EngineView"
        private const val STATS_INTERVAL = 30

        private const val ACTION_DOWN: Byte = 0
        private const val ACTION_MOVE: Byte = 1
        private const val ACTION_UP: Byte = 2

        /** Balanced tier: 480×270 = 129.6k клеток (см. World::Tier). */
        private const val GRID_W = 480
        private const val GRID_H = 270

        /** Причина, если нативные библиотеки не загрузились. */
        var nativeLoadError: String? = null
            private set

        init {
            nativeLoadError = try {
                // Cargo заменяет дефис на подчёркивание: engine-core -> engine_core
                System.loadLibrary("engine_core")
                System.loadLibrary("native-lib")
                null
            } catch (t: Throwable) {
                val abis = Build.SUPPORTED_ABIS.joinToString()
                Log.e(TAG, "loadLibrary упал: ${t.message}; abis=$abis", t)
                t.message ?: t.toString()
            }
        }
    }
}

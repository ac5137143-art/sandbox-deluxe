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
 * Сетка симуляции подбирается под пропорции области просмотра (а не пиксели
 * экрана): иначе мир рисовался узкой полосой по центру.
 * Касания мапятся в клетки по той же letterbox-формуле, что и рендер.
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

    /** Фактические размеры сетки симуляции (подбираются под пропорции вью). */
    private var gridW: Int = FALLBACK_GRID_W
    private var gridH: Int = FALLBACK_GRID_H

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

    /**
     * Режим отладки: границы клеток в рендере + тайминги.
     * Сеттер идемпотентный: без этого на каждой рекомпозиции
     * вызывался JNI и в logcat шёл мусор.
     */
    var debugMode: Boolean = false
        set(value) {
            if (field == value) return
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

        // Пропорции области просмотра -> размеры сетки в движке
        val vw = if (width > 0) width else FALLBACK_GRID_W
        val vh = if (height > 0) height else FALLBACK_GRID_H
        val aspect = vw.toFloat() / vh.toFloat()
        val packed = nativeSuggestGrid(aspect, TARGET_CELLS)
        if (packed != 0L) {
            gridW = (packed ushr 32).toInt()
            gridH = (packed and 0xFFFFFFFFL).toInt()
        }
        if (gridW < 32 || gridH < 32) {
            gridW = FALLBACK_GRID_W
            gridH = FALLBACK_GRID_H
        }

        engineHandle = nativeCreate(holder.surface, gridW, gridH)

        if (engineHandle == 0L) {
            Log.e(
                TAG,
                "engine_create вернул null для сетки ${gridW}x${gridH} " +
                    "(MAX_CELLS=${nativeMaxCells()})"
            )
            return
        }

        Log.i(
            TAG,
            "engine-core ${nativeVersion()} created: grid=${gridW}x${gridH} " +
                "view=${vw}x${vh} surface=${width}x${height} " +
                "abis=${Build.SUPPORTED_ABIS.joinToString()}"
        )
        isRunning = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // Ресайз обрабатывается в рендере (вьюпорт пересчитывается каждый кадр)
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
                "grid %dx%d  sim %.2f ms  render %.2f ms  frame %.2f ms  tier %d",
                gridW, gridH, s[0], s[1], s[2], s[3].toInt()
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
     * Пиксели вью -> координаты клетки.
     * Та же letterbox-формула, что в EngineBridge.cpp, только в пикселях вью.
     */
    private fun toGridCoords(sx: Float, sy: Float): Pair<Float, Float> {
        val vw = width.toFloat()
        val vh = height.toFloat()
        if (vw <= 0f || vh <= 0f) return 0f to 0f

        var rw = vw
        var rh = vw * gridH / gridW
        if (rh > vh) {
            rh = vh
            rw = vh * gridW / gridH
        }
        val left = (vw - rw) / 2f
        val top = (vh - rh) / 2f

        val gx = ((sx - left) / rw * gridW).coerceIn(0f, (gridW - 1).toFloat())
        val gy = ((sy - top) / rh * gridH).coerceIn(0f, (gridH - 1).toFloat())
        return gx to gy
    }

    /** Текущий материал (устанавливается из UI). */
    var currentMaterial: Byte = 1 // Sand

    private external fun nativeSuggestGrid(aspect: Float, targetCells: Int): Long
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

        /** Целевое число клеток симуляции (Balanced). */
        private const val TARGET_CELLS = 130_000

        private const val FALLBACK_GRID_W = 480
        private const val FALLBACK_GRID_H = 270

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

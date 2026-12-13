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

/**
 * EngineView: SurfaceView с vsync-циклом через Choreographer.
 *
 * ВАЖНО: в движок передаётся размер СЕТКИ СИМУЛЯЦИИ (tier), а не размер
 * экрана в пикселях: 720×1600 = 1.15M клеток — это выше MAX_CELLS.
 */
class EngineView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : SurfaceView(context, attrs, defStyle), SurfaceHolder.Callback, Choreographer.FrameCallback {

    private var engineHandle: Long = 0L
    private var isRunning: Boolean = false
    private var frameCount: Int = 0

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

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
        // Ресайз поверхности обрабатывается в Rust (вьюпорт и data-texture)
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
            Log.d(TAG, "sim=${s[0]}ms render=${s[1]}ms frame=${s[2]}ms tier=${s[3].toInt()}")
        }

        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (engineHandle == 0L || nativeLoadError != null) return true

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
                nativeInput(event.x, event.y, currentMaterial, ACTION_DOWN)
            MotionEvent.ACTION_MOVE ->
                nativeInput(event.x, event.y, currentMaterial, ACTION_MOVE)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP ->
                nativeInput(event.x, event.y, currentMaterial, ACTION_UP)
        }
        return true
    }

    /** Текущий материал (устанавливается из UI). */
    var currentMaterial: Byte = 1 // Sand

    private external fun nativeCreate(surface: Surface, width: Int, height: Int): Long
    private external fun nativeStep()
    private external fun nativeRender()
    private external fun nativeInput(x: Float, y: Float, mat: Byte, action: Byte)
    private external fun nativeStats(): FloatArray
    private external fun nativeVersion(): String
    private external fun nativeMaxCells(): Long
    private external fun nativeDestroy()

    companion object {
        private const val TAG = "EngineView"
        private const val STATS_INTERVAL = 60

        private const val ACTION_DOWN: Byte = 0
        private const val ACTION_MOVE: Byte = 1
        private const val ACTION_UP: Byte = 2

        /** Balanced tier: 480×270 = 129.6k клеток (см. World::Tier). */
        private const val GRID_W = 480
        private const val GRID_H = 270

        /**
         * Если нативные библиотеки не загрузились — не убиваем процесс,
         * а запоминаем причину и пишем её в logcat.
         *
         * Без @JvmField: у свойства есть собственный setter (private set),
         * а @JvmField с ним не совместим.
         */
        var nativeLoadError: String? = null
            private set

        init {
            nativeLoadError = try {
                // Cargo заменяет дефис на подчёркивание: пакет engine-core ->
                // файл libengine_core.so -> loadLibrary("engine_core").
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

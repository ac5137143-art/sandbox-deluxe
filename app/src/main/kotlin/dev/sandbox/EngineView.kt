package dev.sandbox

import android.content.Context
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
 * Нет sleep(16.67ms) — используем vsync-колбэк. Симуляция и рендер — в Rust.
 * Kotlin только вызывает JNI, вся логика игры живёт в engine-core.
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
        engineHandle = nativeCreate(holder.surface, width, height)
        Log.i(TAG, "engine-core ${nativeVersion()} created: ${width}x${height}")
        isRunning = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // Ресайз обрабатывается в Rust (пересчёт data-texture и вьюпорта)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        isRunning = false
        Choreographer.getInstance().removeFrameCallback(this)
        nativeDestroy()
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
    private external fun nativeDestroy()

    companion object {
        private const val TAG = "EngineView"
        private const val STATS_INTERVAL = 60
        private const val ACTION_DOWN: Byte = 0
        private const val ACTION_MOVE: Byte = 1
        private const val ACTION_UP: Byte = 2

        init {
            // Имена — это имена файлов без префикса lib и без расширения.
            // Cargo заменяет дефис на подчёркивание: пакет engine-core ->
            // файл libengine_core.so -> loadLibrary("engine_core").
            System.loadLibrary("engine_core")
            System.loadLibrary("native-lib")
        }
    }
}

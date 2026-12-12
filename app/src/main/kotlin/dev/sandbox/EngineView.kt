package dev.sandbox

import android.content.Context
import android.graphics.Canvas
import android.util.AttributeSet
import android.view.Choreographer
import android.view.SurfaceHolder
import android.view.SurfaceView

/**
 * EngineView: SurfaceView с vsync-циклом через Choreographer.
 *
 * Нет sleep(16.67ms) — используем vsync колбэк Android.
 * Симуляция и рендер вызываются из JNI (nativeStep/nativeRender).
 *
 * Горячий путь: Kotlin только вызывает JNI, вся логика в Rust (engine-core).
 */
class EngineView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : SurfaceView(context, attrs, defStyle), SurfaceHolder.Callback, Choreographer.FrameCallback {

    private var engineHandle: Long = 0L
    private var isRunning: Boolean = false
    private var lastFrameTimeNanos: Long = 0L

    // Статистика для лога (раз в 60 кадров)
    private var frameCount: Int = 0
    private val statsLogInterval: Int = 60

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

    // SurfaceHolder.Callback
    override fun surfaceCreated(holder: SurfaceHolder) {
        engineHandle = nativeCreate(holder.surface, width, height)
        isRunning = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        // Resize handled in Rust via data-texture
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        isRunning = false
        Choreographer.getInstance().removeFrameCallback(this)
        nativeDestroy()
        engineHandle = 0L
    }

    // Choreographer.FrameCallback — vsync-цикл
    override fun doFrame(frameTimeNanos: Long) {
        if (!isRunning) return

        // Фикс-тик симуляции
        nativeStep()

        // Рендер
        nativeRender()

        // Статистика
        frameCount++
        if (frameCount % statsLogInterval == 0) {
            val stats = nativeStats()
            android.util.Log.d("EngineView", "sim=${stats[0]}ms render=${stats[1]}ms frame=${stats[2]}ms tier=${stats[3].toInt()}")
        }

        // Следующий кадр
        Choreographer.getInstance().postFrameCallback(this)
    }

    // Touch input → JNI
    override fun onTouchEvent(event: android.view.MotionEvent): Boolean {
        when (event.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN,
            android.view.MotionEvent.ACTION_POINTER_DOWN -> {
                nativeInput(event.x, event.y, currentMaterial, 0) // down
            }
            android.view.MotionEvent.ACTION_MOVE -> {
                nativeInput(event.x, event.y, currentMaterial, 1) // move
            }
            android.view.MotionEvent.ACTION_UP,
            android.view.MotionEvent.ACTION_POINTER_UP -> {
                nativeInput(event.x, event.y, currentMaterial, 2) // up
            }
        }
        return true
    }

    // Текущий материал (устанавливается из UI)
    var currentMaterial: Byte = 1 // Sand по умолчанию

    // JNI методы (реализация в EngineBridge.cpp)
    private external fun nativeCreate(surface: android.view.Surface, width: Int, height: Int): Long
    private external fun nativeStep()
    private external fun nativeRender()
    private external fun nativeInput(x: Float, y: Float, mat: Byte, action: Byte)
    private external fun nativeStats(): FloatArray
    private external fun nativeDestroy()

    companion object {
        init {
            System.loadLibrary("engine-core")
        }
    }
}

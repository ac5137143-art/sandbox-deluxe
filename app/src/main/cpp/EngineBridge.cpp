// EngineBridge.cpp — JNI glue для engine-core (Rust cdylib).
//
// Только передача вызовов в Rust. Никакой логики.

#include <jni.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>

// C-API из engine-core (rust)
extern "C" {
    const char* engine_version();
    void* engine_create(unsigned long width, unsigned long height);
    void engine_destroy(void* handle);
    void engine_step(void* handle);
    void engine_render(void* handle, void* surface);
    void engine_input(void* handle, float x, float y, unsigned char mat, unsigned char action);
    int engine_stats(void* handle, float* sim_ms, float* render_ms, float* frame_ms, unsigned char* tier);
}

static void* g_engine_handle = nullptr;
static ANativeWindow* g_window = nullptr;

extern "C" JNIEXPORT jlong JNICALL
Java_dev_sandbox_EngineView_nativeCreate(
    JNIEnv* env,
    jobject /* this */,
    jobject surface,
    jint width,
    jint height) {

    if (g_engine_handle) {
        engine_destroy(g_engine_handle);
        g_engine_handle = nullptr;
    }
    if (g_window) {
        ANativeWindow_release(g_window);
        g_window = nullptr;
    }

    g_window = ANativeWindow_fromSurface(env, surface);
    g_engine_handle = engine_create(
        static_cast<unsigned long>(width),
        static_cast<unsigned long>(height));

    return reinterpret_cast<jlong>(g_engine_handle);
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeStep(
    JNIEnv* /* env */,
    jobject /* this */) {

    if (g_engine_handle) {
        engine_step(g_engine_handle);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeRender(
    JNIEnv* /* env */,
    jobject /* this */) {

    if (g_engine_handle && g_window) {
        engine_render(g_engine_handle, g_window);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeInput(
    JNIEnv* /* env */,
    jobject /* this */,
    jfloat x,
    jfloat y,
    jbyte mat,
    jbyte action) {

    if (g_engine_handle) {
        engine_input(g_engine_handle, x, y,
                     static_cast<unsigned char>(mat),
                     static_cast<unsigned char>(action));
    }
}

extern "C" JNIEXPORT jfloatArray JNICALL
Java_dev_sandbox_EngineView_nativeStats(
    JNIEnv* env,
    jobject /* this */) {

    float sim_ms = 0.0f;
    float render_ms = 0.0f;
    float frame_ms = 0.0f;
    unsigned char tier = 0;

    if (g_engine_handle) {
        engine_stats(g_engine_handle, &sim_ms, &render_ms, &frame_ms, &tier);
    }

    jfloatArray result = env->NewFloatArray(4);
    if (result != nullptr) {
        float values[4] = {sim_ms, render_ms, frame_ms, static_cast<float>(tier)};
        env->SetFloatArrayRegion(result, 0, 4, values);
    }
    return result;
}

extern "C" JNIEXPORT jstring JNICALL
Java_dev_sandbox_EngineView_nativeVersion(
    JNIEnv* env,
    jobject /* this */) {

    return env->NewStringUTF(engine_version());
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeDestroy(
    JNIEnv* /* env */,
    jobject /* this */) {

    if (g_engine_handle) {
        engine_destroy(g_engine_handle);
        g_engine_handle = nullptr;
    }
    if (g_window) {
        ANativeWindow_release(g_window);
        g_window = nullptr;
    }
}

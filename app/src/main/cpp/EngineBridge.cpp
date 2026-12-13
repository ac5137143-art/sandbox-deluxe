// EngineBridge.cpp — JNI glue + EGL/GLES3 рендер.
//
// M2a: полный экранный треугольник, текстура GL_R8UI (materialId), палитра,
// нормали из градиента плотности, блики для жидкостей, эмиссия лавы/огня,
// зерно поверхности и режим отладки (сетка + времена кадра).
// M2b: detail-атлас, карта света 1/4 res, bloom, ACES (engine-core/shaders).

#include <jni.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <android/log.h>
#include <EGL/egl.h>
#include <GLES3/gl3.h>

#include <chrono>
#include <cstdint>

#define LOG_TAG "engine-bridge"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

#ifndef EGL_OPENGL_ES3_BIT_KHR
#define EGL_OPENGL_ES3_BIT_KHR 0x00000040
#endif

// ---------------- C-API из engine-core (Rust) ----------------
extern "C" {
    const char* engine_version();
    unsigned long engine_max_cells();
    void* engine_create(unsigned long width, unsigned long height);
    void engine_destroy(void* handle);
    void engine_step(void* handle);
    void engine_input(void* handle, float x, float y, unsigned char mat, unsigned char action);
    int engine_stats(void* handle, float* sim_ms, float* render_ms, float* frame_ms, unsigned char* tier);
    void engine_seed_demo(void* handle);
    const unsigned char* engine_grid_ptr(void* handle);
    int engine_grid_dims(void* handle, unsigned int* w, unsigned int* h);
}

static const char* kVertexShader = R"SHADER(
#version 300 es
out vec2 vUV;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUV = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
)SHADER";

static const char* kFragmentShader = R"SHADER(
#version 300 es
precision mediump float;
precision highp usampler2D;

in vec2 vUV;
out vec4 fragColor;

uniform usampler2D uId;
uniform vec2 uGrid;
uniform float uTime;
uniform float uDebug;

vec3 palette(uint m) {
    if (m == 1u)  return vec3(0.83, 0.68, 0.28); // sand
    if (m == 2u)  return vec3(0.16, 0.42, 0.82); // water
    if (m == 3u)  return vec3(1.00, 0.36, 0.08); // lava
    if (m == 4u)  return vec3(1.00, 0.74, 0.22); // fire
    if (m == 5u)  return vec3(0.80, 0.86, 0.92); // steam
    if (m == 6u)  return vec3(0.34, 0.34, 0.38); // smoke
    if (m == 7u)  return vec3(0.55, 0.92, 0.24); // acid
    if (m == 8u)  return vec3(0.62, 0.64, 0.68); // metal
    if (m == 9u)  return vec3(0.46, 0.44, 0.41); // stone
    if (m == 10u) return vec3(0.46, 0.31, 0.17); // wood
    if (m == 11u) return vec3(0.72, 0.89, 0.96); // ice
    if (m == 12u) return vec3(0.36, 0.29, 0.21); // oil
    if (m == 13u) return vec3(0.26, 0.27, 0.30); // wall
    return vec3(0.07, 0.09, 0.11);
}

// Плотности — те же, что в engine-core/src/sim/motion.rs
float density(uint m) {
    if (m == 1u)  return 1.6;
    if (m == 2u)  return 1.0;
    if (m == 3u)  return 2.7;
    if (m == 4u)  return 0.1;
    if (m == 5u)  return 0.3;
    if (m == 6u)  return 0.2;
    if (m == 7u)  return 1.1;
    if (m == 8u)  return 7.8;
    if (m == 9u)  return 2.5;
    if (m == 10u) return 0.7;
    if (m == 11u) return 0.9;
    if (m == 12u) return 0.8;
    if (m == 13u) return 100.0;
    return 0.0;
}

bool isLiquid(uint m) { return m == 2u || m == 3u || m == 7u || m == 12u; }
bool isEmissive(uint m) { return m == 3u || m == 4u; }

void main() {
    ivec2 texel = clamp(ivec2(vUV * uGrid), ivec2(0), ivec2(uGrid) - 1);
    uint m = texelFetch(uId, texel, 0).r;

    vec3 col = palette(m);

    // нормаль из градиента плотности — поверхность перестаёт быть плоской
    float dC = density(m);
    float dR = dC;
    float dD = dC;
    if (texel.x + 1 < int(uGrid.x)) {
        dR = density(texelFetch(uId, texel + ivec2(1, 0), 0).r);
    }
    if (texel.y + 1 < int(uGrid.y)) {
        dD = density(texelFetch(uId, texel + ivec2(0, 1), 0).r);
    }

    vec2 grad = vec2(dR - dC, dD - dC);
    vec3 n = normalize(vec3(-grad * 2.5, 1.0));
    vec3 lightDir = normalize(vec3(-0.45, -0.60, 0.66));
    float ndl = max(dot(n, lightDir), 0.0);
    col *= 0.55 + 0.55 * ndl;

    // жидкости: узкий блик + светлая кромка
    float liquid = isLiquid(m) ? 1.0 : 0.0;
    col += liquid * 0.35 * pow(ndl, 6.0);
    col += liquid * 0.18 * (1.0 - clamp(n.z, 0.0, 1.0));

    // лава и огонь светятся и слегка пульсируют
    if (isEmissive(m)) {
        float pulse = 0.85 + 0.15 * sin(uTime * 3.0 + float(texel.x) * 0.35 + float(texel.y) * 0.2);
        col *= pulse * 1.35;
        col += vec3(0.35, 0.12, 0.0) * pulse;
    }

    // мелкое зерно вместо плотной заливки
    float grain = fract(sin(float(texel.x) * 12.9898 + float(texel.y) * 78.233) * 43758.5453);
    col *= 0.94 + 0.12 * grain;

    // подсветка верхней кромки материала
    ivec2 below = texel + ivec2(0, 1);
    if (below.y < int(uGrid.y)) {
        uint mb = texelFetch(uId, below, 0).r;
        if (mb != m) col += vec3(0.09);
    }

    if (uDebug > 0.5) {
        vec2 f = fract(vUV * uGrid);
        float line = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
        if (line < 0.04) {
            col = mix(col, vec3(0.10, 1.00, 0.20), 0.50);
        }
        col = mix(col, vec3(0.20, 0.90, 0.40), 0.08);
    }

    fragColor = vec4(col, 1.0);
}
)SHADER";

struct Renderer {
    EGLDisplay display = EGL_NO_DISPLAY;
    EGLSurface surface = EGL_NO_SURFACE;
    EGLContext context = EGL_NO_CONTEXT;
    EGLConfig config = nullptr;

    GLuint program = 0;
    GLuint texture = 0;
    GLuint vao = 0;

    GLint uIdLoc = -1;
    GLint uGridLoc = -1;
    GLint uTimeLoc = -1;
    GLint uDebugLoc = -1;

    int gridW = 0;
    int gridH = 0;
    bool ready = false;

    bool debug = false;
    float time = 0.0f;
    int frameCount = 0;
    double frameAccumMs = 0.0;
};

static Renderer g_r;
static void* g_engine = nullptr;
static ANativeWindow* g_window = nullptr;

static GLuint compileShader(GLenum type, const char* src) {
    GLuint sh = glCreateShader(type);
    if (sh == 0) {
        LOGE("glCreateShader failed");
        return 0;
    }
    glShaderSource(sh, 1, &src, nullptr);
    glCompileShader(sh);

    GLint ok = 0;
    glGetShaderiv(sh, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetShaderInfoLog(sh, sizeof(log) - 1, nullptr, log);
        LOGE("shader compile error: %s", log);
        glDeleteShader(sh);
        return 0;
    }
    return sh;
}

static GLuint buildProgram() {
    GLuint vs = compileShader(GL_VERTEX_SHADER, kVertexShader);
    GLuint fs = compileShader(GL_FRAGMENT_SHADER, kFragmentShader);
    if (vs == 0 || fs == 0) {
        return 0;
    }

    GLuint p = glCreateProgram();
    glAttachShader(p, vs);
    glAttachShader(p, fs);
    glLinkProgram(p);
    glDeleteShader(vs);
    glDeleteShader(fs);

    GLint ok = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetProgramInfoLog(p, sizeof(log) - 1, nullptr, log);
        LOGE("program link error: %s", log);
        glDeleteProgram(p);
        return 0;
    }
    return p;
}

static bool initEgl(ANativeWindow* window, int gridW, int gridH) {
    g_r.display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    if (g_r.display == EGL_NO_DISPLAY) {
        LOGE("eglGetDisplay failed");
        return false;
    }

    EGLint major = 0, minor = 0;
    if (eglInitialize(g_r.display, &major, &minor) != EGL_TRUE) {
        LOGE("eglInitialize failed: 0x%x", eglGetError());
        g_r.display = EGL_NO_DISPLAY;
        return false;
    }
    LOGI("EGL %d.%d", major, minor);

    const EGLint cfgAttribs[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_NONE
    };

    EGLint numConfigs = 0;
    if (eglChooseConfig(g_r.display, cfgAttribs, &g_r.config, 1, &numConfigs) != EGL_TRUE
        || numConfigs < 1) {
        LOGE("eglChooseConfig failed: 0x%x", eglGetError());
        return false;
    }

    const EGLint ctxAttribs[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    g_r.context = eglCreateContext(g_r.display, g_r.config, EGL_NO_CONTEXT, ctxAttribs);
    if (g_r.context == EGL_NO_CONTEXT) {
        LOGE("eglCreateContext failed: 0x%x", eglGetError());
        return false;
    }

    g_r.surface = eglCreateWindowSurface(g_r.display, g_r.config, window, nullptr);
    if (g_r.surface == EGL_NO_SURFACE) {
        LOGE("eglCreateWindowSurface failed: 0x%x", eglGetError());
        return false;
    }

    if (eglMakeCurrent(g_r.display, g_r.surface, g_r.surface, g_r.context) != EGL_TRUE) {
        LOGE("eglMakeCurrent failed: 0x%x", eglGetError());
        return false;
    }

    const GLubyte* version = glGetString(GL_VERSION);
    const GLubyte* glRenderer = glGetString(GL_RENDERER);
    LOGI("GL_VERSION=%s GL_RENDERER=%s",
         version ? reinterpret_cast<const char*>(version) : "?",
         glRenderer ? reinterpret_cast<const char*>(glRenderer) : "?");

    g_r.program = buildProgram();
    if (g_r.program == 0) {
        return false;
    }
    g_r.uIdLoc = glGetUniformLocation(g_r.program, "uId");
    g_r.uGridLoc = glGetUniformLocation(g_r.program, "uGrid");
    g_r.uTimeLoc = glGetUniformLocation(g_r.program, "uTime");
    g_r.uDebugLoc = glGetUniformLocation(g_r.program, "uDebug");

    glGenTextures(1, &g_r.texture);
    glBindTexture(GL_TEXTURE_2D, g_r.texture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_R8UI, gridW, gridH, 0,
                 GL_RED_INTEGER, GL_UNSIGNED_BYTE, nullptr);

    glGenVertexArrays(1, &g_r.vao);
    glBindVertexArray(g_r.vao);

    glDisable(GL_DEPTH_TEST);
    glDisable(GL_BLEND);
    glDisable(GL_CULL_FACE);

    glClearColor(0.05f, 0.06f, 0.08f, 1.0f);
    glClear(GL_COLOR_BUFFER_BIT);
    eglSwapBuffers(g_r.display, g_r.surface);

    g_r.gridW = gridW;
    g_r.gridH = gridH;
    g_r.ready = true;
    LOGI("renderer ready: grid=%dx%d", gridW, gridH);
    return true;
}

static void drawFrame(ANativeWindow* window) {
    if (!g_r.ready || window == nullptr || g_engine == nullptr) {
        return;
    }

    const auto started = std::chrono::steady_clock::now();

    int surfW = ANativeWindow_getWidth(window);
    int surfH = ANativeWindow_getHeight(window);
    if (surfW <= 0 || surfH <= 0) {
        return;
    }

    // Та же letterbox-формула, что в EngineView.kt (иначе кисть мимо пальца)
    int rectW = surfW;
    int rectH = static_cast<int>(static_cast<long long>(surfW) * g_r.gridH / g_r.gridW);
    if (rectH > surfH) {
        rectH = surfH;
        rectW = static_cast<int>(static_cast<long long>(surfH) * g_r.gridW / g_r.gridH);
    }
    const int rectX = (surfW - rectW) / 2;
    const int rectY = (surfH - rectH) / 2;

    unsigned int gw = 0, gh = 0;
    if (engine_grid_dims(g_engine, &gw, &gh) != 0 || gw == 0 || gh == 0) {
        return;
    }
    const unsigned char* cells = engine_grid_ptr(g_engine);

    glViewport(0, 0, surfW, surfH);
    glClear(GL_COLOR_BUFFER_BIT);

    if (cells != nullptr
        && static_cast<int>(gw) == g_r.gridW
        && static_cast<int>(gh) == g_r.gridH) {
        glBindTexture(GL_TEXTURE_2D, g_r.texture);
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0,
                        static_cast<GLsizei>(gw), static_cast<GLsizei>(gh),
                        GL_RED_INTEGER, GL_UNSIGNED_BYTE, cells);
    }

    g_r.time += 1.0f / 60.0f;

    glViewport(rectX, rectY, rectW, rectH);
    glUseProgram(g_r.program);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, g_r.texture);
    if (g_r.uIdLoc >= 0) {
        glUniform1i(g_r.uIdLoc, 0);
    }
    if (g_r.uGridLoc >= 0) {
        glUniform2f(g_r.uGridLoc,
                    static_cast<GLfloat>(g_r.gridW),
                    static_cast<GLfloat>(g_r.gridH));
    }
    if (g_r.uTimeLoc >= 0) {
        glUniform1f(g_r.uTimeLoc, g_r.time);
    }
    if (g_r.uDebugLoc >= 0) {
        glUniform1f(g_r.uDebugLoc, g_r.debug ? 1.0f : 0.0f);
    }
    glBindVertexArray(g_r.vao);
    glDrawArrays(GL_TRIANGLES, 0, 3);

    eglSwapBuffers(g_r.display, g_r.surface);

    if (g_r.debug) {
        const auto done = std::chrono::steady_clock::now();
        const double ms = std::chrono::duration<double, std::milli>(done - started).count();
        g_r.frameAccumMs += ms;
        g_r.frameCount++;
        if (g_r.frameCount % 60 == 0) {
            LOGI("[debug] frame avg %.2f ms over %d frames (grid=%dx%d, surface=%dx%d)",
                 g_r.frameAccumMs / g_r.frameCount, g_r.frameCount,
                 g_r.gridW, g_r.gridH, surfW, surfH);
            g_r.frameCount = 0;
            g_r.frameAccumMs = 0.0;
        }
    }
}

static void shutdownEgl() {
    if (g_r.display == EGL_NO_DISPLAY) {
        return;
    }

    eglMakeCurrent(g_r.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);

    if (g_r.texture != 0) {
        glDeleteTextures(1, &g_r.texture);
        g_r.texture = 0;
    }
    if (g_r.vao != 0) {
        glDeleteVertexArrays(1, &g_r.vao);
        g_r.vao = 0;
    }
    if (g_r.program != 0) {
        glDeleteProgram(g_r.program);
        g_r.program = 0;
    }
    if (g_r.surface != EGL_NO_SURFACE) {
        eglDestroySurface(g_r.display, g_r.surface);
        g_r.surface = EGL_NO_SURFACE;
    }
    if (g_r.context != EGL_NO_CONTEXT) {
        eglDestroyContext(g_r.display, g_r.context);
        g_r.context = EGL_NO_CONTEXT;
    }
    eglTerminate(g_r.display);
    g_r.display = EGL_NO_DISPLAY;
    g_r.ready = false;
}

// ---------------- JNI ----------------

extern "C" JNIEXPORT jlong JNICALL
Java_dev_sandbox_EngineView_nativeCreate(
    JNIEnv* env, jobject /* this */, jobject surface, jint width, jint height) {

    shutdownEgl();
    if (g_engine != nullptr) {
        engine_destroy(g_engine);
        g_engine = nullptr;
    }
    if (g_window != nullptr) {
        ANativeWindow_release(g_window);
        g_window = nullptr;
    }

    g_window = ANativeWindow_fromSurface(env, surface);
    if (g_window == nullptr) {
        LOGE("ANativeWindow_fromSurface вернул null");
        return 0;
    }

    g_engine = engine_create(static_cast<unsigned long>(width),
                             static_cast<unsigned long>(height));
    if (g_engine == nullptr) {
        LOGE("engine_create(%d, %d) вернул null", width, height);
        return 0;
    }

    engine_seed_demo(g_engine);

    if (!initEgl(g_window, width, height)) {
        LOGE("EGL/GLES3 не поднялся — экран останется пустым");
    }

    return reinterpret_cast<jlong>(g_engine);
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeStep(JNIEnv* /* env */, jobject /* this */) {
    if (g_engine != nullptr) {
        engine_step(g_engine);
    }
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeRender(JNIEnv* /* env */, jobject /* this */) {
    drawFrame(g_window);
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeSetDebug(
    JNIEnv* /* env */, jobject /* this */, jboolean enabled) {

    g_r.debug = (enabled == JNI_TRUE);
    LOGI("debug mode: %s", g_r.debug ? "on" : "off");
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeInput(
    JNIEnv* /* env */, jobject /* this */, jfloat x, jfloat y, jbyte mat, jbyte action) {

    if (g_engine != nullptr) {
        engine_input(g_engine, x, y,
                     static_cast<unsigned char>(mat),
                     static_cast<unsigned char>(action));
    }
}

extern "C" JNIEXPORT jfloatArray JNICALL
Java_dev_sandbox_EngineView_nativeStats(JNIEnv* env, jobject /* this */) {
    float sim_ms = 0.0f;
    float render_ms = 0.0f;
    float frame_ms = 0.0f;
    unsigned char tier = 0;

    if (g_engine != nullptr) {
        engine_stats(g_engine, &sim_ms, &render_ms, &frame_ms, &tier);
    }

    jfloatArray result = env->NewFloatArray(4);
    if (result != nullptr) {
        float values[4] = {sim_ms, render_ms, frame_ms, static_cast<float>(tier)};
        env->SetFloatArrayRegion(result, 0, 4, values);
    }
    return result;
}

extern "C" JNIEXPORT jstring JNICALL
Java_dev_sandbox_EngineView_nativeVersion(JNIEnv* env, jobject /* this */) {
    return env->NewStringUTF(engine_version());
}

extern "C" JNIEXPORT jlong JNICALL
Java_dev_sandbox_EngineView_nativeMaxCells(JNIEnv* /* env */, jobject /* this */) {
    return static_cast<jlong>(engine_max_cells());
}

extern "C" JNIEXPORT void JNICALL
Java_dev_sandbox_EngineView_nativeDestroy(JNIEnv* /* env */, jobject /* this */) {
    shutdownEgl();
    if (g_engine != nullptr) {
        engine_destroy(g_engine);
        g_engine = nullptr;
    }
    if (g_window != nullptr) {
        ANativeWindow_release(g_window);
        g_window = nullptr;
    }
}

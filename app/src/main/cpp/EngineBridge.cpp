// EngineBridge.cpp — JNI glue + EGL/GLES3 рендер.
//
// Конвейер: мир -> FBO (render_scale) -> апскейл в экранный rect.
//
// Найденные по логам ошибки и их причины:
//  1) "#version" должен быть в первой строке (Mali: P0005).
//  2) Мир хранится сверху вниз, FBO в GL — снизу вверх: нужен Y-переворот,
//     иначе зеркалятся и картинка, и ввод.
//  3) GL_UNPACK_ALIGNMENT по умолчанию 4, а ширина сетки может быть не кратна 4
//     (278) — драйвер читал строки с неверным шагом и падал.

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
#ifndef EGL_OPENGL_ES2_BIT
#define EGL_OPENGL_ES2_BIT 0x00000004
#endif

static const float kRenderScale = 0.8f;

extern "C" {
    const char* engine_version();
    unsigned long engine_max_cells();
    int engine_suggest_grid(float aspect, unsigned long target_cells,
                            unsigned int* out_w, unsigned int* out_h);
    void* engine_create(unsigned long width, unsigned long height);
    void engine_destroy(void* handle);
    void engine_step(void* handle);
    void engine_input(void* handle, float x, float y, unsigned char mat, unsigned char action);
    int engine_stats(void* handle, float* sim_ms, float* render_ms, float* frame_ms, unsigned char* tier);
    void engine_report_render_ms(void* handle, float render_ms, float frame_ms);
    unsigned int engine_active_cells(void* handle);
    void engine_seed_demo(void* handle);
    const unsigned char* engine_grid_ptr(void* handle);
    int engine_grid_dims(void* handle, unsigned int* w, unsigned int* h);
}

static const char* kVertexShader = R"SHADER(#version 300 es
out vec2 vUV;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUV = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
)SHADER";

static const char* kWorldFragmentShader = R"SHADER(#version 300 es
precision mediump float;
precision highp usampler2D;

in vec2 vUV;
out vec4 fragColor;

uniform usampler2D uId;
uniform vec2 uGrid;
uniform float uTime;
uniform float uDebug;

vec3 palette(uint m) {
    if (m == 1u)  return vec3(0.85, 0.70, 0.30);
    if (m == 2u)  return vec3(0.20, 0.50, 0.92);
    if (m == 3u)  return vec3(1.00, 0.38, 0.08);
    if (m == 4u)  return vec3(1.00, 0.76, 0.24);
    if (m == 5u)  return vec3(0.85, 0.90, 0.95);
    if (m == 6u)  return vec3(0.40, 0.40, 0.44);
    if (m == 7u)  return vec3(0.60, 0.95, 0.28);
    if (m == 8u)  return vec3(0.68, 0.70, 0.74);
    if (m == 9u)  return vec3(0.52, 0.50, 0.46);
    if (m == 10u) return vec3(0.52, 0.35, 0.19);
    if (m == 11u) return vec3(0.76, 0.92, 0.98);
    if (m == 12u) return vec3(0.40, 0.32, 0.23);
    if (m == 13u) return vec3(0.30, 0.31, 0.34);
    return vec3(0.07, 0.09, 0.11);
}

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

float detailScale(uint m) {
    if (m == 1u)  return 1.10;
    if (m == 9u)  return 0.55;
    if (m == 10u) return 0.35;
    if (m == 11u) return 0.80;
    if (m == 8u)  return 1.30;
    return 0.70;
}

bool isLiquid(uint m) { return m == 2u || m == 3u || m == 7u || m == 12u; }
bool isEmissive(uint m) { return m == 3u || m == 4u; }

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float valueNoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

void main() {
    // Y-переворот: мир сверху вниз, FBO снизу вверх
    vec2 gridUv = vec2(vUV.x, 1.0 - vUV.y);
    ivec2 texel = clamp(ivec2(gridUv * uGrid), ivec2(0), ivec2(uGrid) - 1);
    uint m = texelFetch(uId, texel, 0).r;
    vec3 col = palette(m);

    float dC = density(m);
    float dR = dC;
    float dD = dC;
    if (texel.x + 1 < int(uGrid.x)) {
        dR = density(texelFetch(uId, texel + ivec2(1, 0), 0).r);
    }
    if (texel.y + 1 < int(uGrid.y)) {
        dD = density(texelFetch(uId, texel + ivec2(0, 1), 0).r);
    }
    vec3 n = normalize(vec3(-vec2(dR - dC, dD - dC) * 2.5, 1.0));
    float ndl = max(dot(n, normalize(vec3(-0.45, -0.60, 0.66))), 0.0);
    col *= 0.72 + 0.42 * ndl;

    float sc = detailScale(m);
    vec2 cell = vec2(texel);
    float n1 = valueNoise(cell * 0.30 * sc);
    float n2 = valueNoise(cell * 1.60 * sc);
    col *= 0.90 + 0.16 * n1 + 0.06 * n2;

    float liquid = isLiquid(m) ? 1.0 : 0.0;
    col += liquid * 0.30 * pow(ndl, 6.0);
    col += liquid * 0.16 * (1.0 - clamp(n.z, 0.0, 1.0));

    if (isEmissive(m)) {
        float pulse = 0.88 + 0.12 * n2;
        col *= pulse * 1.30;
        col += vec3(0.30, 0.10, 0.0);
    }

    ivec2 below = texel + ivec2(0, 1);
    if (below.y < int(uGrid.y)) {
        if (texelFetch(uId, below, 0).r != m) col += vec3(0.08);
    }

    if (uDebug > 0.5) {
        vec2 f = fract(gridUv * uGrid);
        float line = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
        if (line < 0.03) {
            col = mix(col, vec3(0.10, 1.00, 0.20), 0.45);
        }
        col = mix(col, vec3(0.20, 0.90, 0.40), 0.04);
    }

    fragColor = vec4(col, 1.0);
}
)SHADER";

static const char* kUpscaleFragmentShader = R"SHADER(#version 300 es
precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uSrc;
uniform vec2 uSrcTexel;
uniform float uSharp;

void main() {
    vec3 c = texture(uSrc, vUV).rgb;
    vec3 l = texture(uSrc, vUV - vec2(uSrcTexel.x, 0.0)).rgb;
    vec3 r = texture(uSrc, vUV + vec2(uSrcTexel.x, 0.0)).rgb;
    vec3 d = texture(uSrc, vUV - vec2(0.0, uSrcTexel.y)).rgb;
    vec3 u = texture(uSrc, vUV + vec2(0.0, uSrcTexel.y)).rgb;

    vec3 mn = min(min(min(l, r), min(d, u)), c);
    vec3 mx = max(max(max(l, r), max(d, u)), c);
    vec3 amp = clamp(min(mn, vec3(1.0) - mx) / max(mx, vec3(1e-4)), 0.0, 1.0);
    vec3 k = amp * uSharp * 0.12;
    vec3 sharpened = c + k * (4.0 * c - l - r - d - u);
    fragColor = vec4(clamp(sharpened, mn - 0.02, mx + 0.02), 1.0);
}
)SHADER";

struct Renderer {
    EGLDisplay display = EGL_NO_DISPLAY;
    EGLSurface surface = EGL_NO_SURFACE;
    EGLContext context = EGL_NO_CONTEXT;
    EGLConfig config = nullptr;

    GLuint programWorld = 0;
    GLuint programUpscale = 0;
    GLuint vao = 0;

    GLuint texIds = 0;
    GLuint fbo = 0;
    GLuint texWorld = 0;
    int fboW = 0;
    int fboH = 0;

    GLint uIdLoc = -1;
    GLint uGridLoc = -1;
    GLint uTimeLoc = -1;
    GLint uDebugLoc = -1;
    GLint uSrcLoc = -1;
    GLint uSrcTexelLoc = -1;
    GLint uSharpLoc = -1;

    int gridW = 0;
    int gridH = 0;
    bool ready = false;

    bool debug = false;
    bool firstFrameLogged = false;
    float time = 0.0f;
    int frameCount = 0;
    double frameAccumMs = 0.0;
};

static Renderer g_r;
static void* g_engine = nullptr;
static ANativeWindow* g_window = nullptr;

/// Срезает ведущие пробелы/переводы строк и UTF-8 BOM: "#version" обязан
/// быть в первой строке, иначе Mali ругается P0005.
static const char* sanitizeShaderSource(const char* src) {
    if (src == nullptr) {
        return src;
    }
    const unsigned char* p = reinterpret_cast<const unsigned char*>(src);
    if (p[0] == 0xEF && p[1] == 0xBB && p[2] == 0xBF) {
        p += 3;
    }
    while (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r') {
        ++p;
    }
    return reinterpret_cast<const char*>(p);
}

static GLuint compileShader(GLenum type, const char* src) {
    GLuint sh = glCreateShader(type);
    if (sh == 0) {
        LOGE("glCreateShader failed");
        return 0;
    }

    const char* safe = sanitizeShaderSource(src);
    glShaderSource(sh, 1, &safe, nullptr);
    glCompileShader(sh);

    GLint ok = 0;
    glGetShaderiv(sh, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024] = {0};
        glGetShaderInfoLog(sh, sizeof(log) - 1, nullptr, log);
        LOGE("shader compile error (%s): %s",
             type == GL_VERTEX_SHADER ? "vertex" : "fragment", log);
        glDeleteShader(sh);
        return 0;
    }
    return sh;
}

static GLuint buildProgram(const char* fragmentSrc, const char* name) {
    GLuint vs = compileShader(GL_VERTEX_SHADER, kVertexShader);
    GLuint fs = compileShader(GL_FRAGMENT_SHADER, fragmentSrc);
    if (vs == 0 || fs == 0) {
        LOGE("program '%s' не собран", name);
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
        LOGE("program '%s' link error: %s", name, log);
        glDeleteProgram(p);
        return 0;
    }
    return p;
}

static bool ensureTargets(int w, int h) {
    if (g_r.fbo != 0 && g_r.fboW == w && g_r.fboH == h) {
        return true;
    }

    if (g_r.texWorld != 0) {
        glDeleteTextures(1, &g_r.texWorld);
        g_r.texWorld = 0;
    }
    if (g_r.fbo != 0) {
        glDeleteFramebuffers(1, &g_r.fbo);
        g_r.fbo = 0;
    }

    glGenTextures(1, &g_r.texWorld);
    glBindTexture(GL_TEXTURE_2D, g_r.texWorld);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);

    glGenFramebuffers(1, &g_r.fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, g_r.fbo);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, g_r.texWorld, 0);
    const GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);

    if (status != GL_FRAMEBUFFER_COMPLETE) {
        LOGE("FBO incomplete: 0x%x", status);
        return false;
    }

    g_r.fboW = w;
    g_r.fboH = h;
    LOGI("world target: %dx%d (render_scale=%.2f)", w, h, kRenderScale);
    return true;
}

static bool tryCreateContext(EGLint renderableType, EGLint clientVersion) {
    const EGLint cfgAttribs[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, renderableType,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
        EGL_NONE
    };
    const EGLint looseAttribs[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, renderableType,
        EGL_NONE
    };

    EGLint numConfigs = 0;
    if (eglChooseConfig(g_r.display, cfgAttribs, &g_r.config, 1, &numConfigs) != EGL_TRUE
        || numConfigs < 1) {
        numConfigs = 0;
        if (eglChooseConfig(g_r.display, looseAttribs, &g_r.config, 1, &numConfigs) != EGL_TRUE
            || numConfigs < 1) {
            return false;
        }
        LOGI("EGL config: без требований к размерам каналов");
    }

    const EGLint ctxAttribs[] = { EGL_CONTEXT_CLIENT_VERSION, clientVersion, EGL_NONE };
    g_r.context = eglCreateContext(g_r.display, g_r.config, EGL_NO_CONTEXT, ctxAttribs);
    return g_r.context != EGL_NO_CONTEXT;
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

    if (!tryCreateContext(EGL_OPENGL_ES3_BIT_KHR, 3)) {
        LOGE("ES3-контекст не создался (0x%x), пробую ES2", eglGetError());
        if (!tryCreateContext(EGL_OPENGL_ES2_BIT, 2)) {
            LOGE("eglCreateContext failed: 0x%x", eglGetError());
            return false;
        }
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
    const GLubyte* vendor = glGetString(GL_VENDOR);
    LOGI("GL_VERSION=%s GL_RENDERER=%s GL_VENDOR=%s",
         version ? reinterpret_cast<const char*>(version) : "?",
         glRenderer ? reinterpret_cast<const char*>(glRenderer) : "?",
         vendor ? reinterpret_cast<const char*>(vendor) : "?");

    g_r.programWorld = buildProgram(kWorldFragmentShader, "world");
    g_r.programUpscale = buildProgram(kUpscaleFragmentShader, "upscale");
    if (g_r.programWorld == 0 || g_r.programUpscale == 0) {
        return false;
    }

    g_r.uIdLoc = glGetUniformLocation(g_r.programWorld, "uId");
    g_r.uGridLoc = glGetUniformLocation(g_r.programWorld, "uGrid");
    g_r.uTimeLoc = glGetUniformLocation(g_r.programWorld, "uTime");
    g_r.uDebugLoc = glGetUniformLocation(g_r.programWorld, "uDebug");
    g_r.uSrcLoc = glGetUniformLocation(g_r.programUpscale, "uSrc");
    g_r.uSrcTexelLoc = glGetUniformLocation(g_r.programUpscale, "uSrcTexel");
    g_r.uSharpLoc = glGetUniformLocation(g_r.programUpscale, "uSharp");

    // КРИТИЧНО: строки массива материала могут быть не кратны 4
    // (например 276 байт), а GL_UNPACK_ALIGNMENT по умолчанию = 4 —
    // драйвер читал бы строки с неверным шагом и вышел за буфер (SIGSEGV).
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);

    glGenTextures(1, &g_r.texIds);
    glBindTexture(GL_TEXTURE_2D, g_r.texIds);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_R8UI, gridW, gridH, 0,
                 GL_RED_INTEGER, GL_UNSIGNED_BYTE, nullptr);

    const GLenum texErr = glGetError();
    if (texErr != GL_NO_ERROR) {
        LOGE("ошибка при создании текстуры id: 0x%x", texErr);
    }

    glGenVertexArrays(1, &g_r.vao);
    glBindVertexArray(g_r.vao);
    glDisable(GL_DEPTH_TEST);
    glDisable(GL_BLEND);
    glDisable(GL_CULL_FACE);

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

    const int surfW = ANativeWindow_getWidth(window);
    const int surfH = ANativeWindow_getHeight(window);
    if (surfW <= 0 || surfH <= 0) {
        return;
    }

    int rectW = surfW;
    int rectH = static_cast<int>(static_cast<long long>(surfW) * g_r.gridH / g_r.gridW);
    if (rectH > surfH) {
        rectH = surfH;
        rectW = static_cast<int>(static_cast<long long>(surfH) * g_r.gridW / g_r.gridH);
    }
    const int rectX = (surfW - rectW) / 2;
    const int rectY = (surfH - rectH) / 2;

    const int fboW = (static_cast<int>(rectW * kRenderScale) > 0)
                         ? static_cast<int>(rectW * kRenderScale) : rectW;
    const int fboH = (static_cast<int>(rectH * kRenderScale) > 0)
                         ? static_cast<int>(rectH * kRenderScale) : rectH;
    if (!ensureTargets(fboW, fboH)) {
        return;
    }

    unsigned int gw = 0, gh = 0;
    if (engine_grid_dims(g_engine, &gw, &gh) != 0 || gw == 0 || gh == 0) {
        return;
    }
    const unsigned char* cells = engine_grid_ptr(g_engine);

    glBindFramebuffer(GL_FRAMEBUFFER, g_r.fbo);
    glViewport(0, 0, fboW, fboH);
    glClearColor(0.04f, 0.05f, 0.07f, 1.0f);
    glClear(GL_COLOR_BUFFER_BIT);

    if (cells != nullptr
        && static_cast<int>(gw) == g_r.gridW
        && static_cast<int>(gh) == g_r.gridH) {
        glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
        glBindTexture(GL_TEXTURE_2D, g_r.texIds);
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0,
                        static_cast<GLsizei>(gw), static_cast<GLsizei>(gh),
                        GL_RED_INTEGER, GL_UNSIGNED_BYTE, cells);
    }

    g_r.time += 1.0f / 60.0f;

    glUseProgram(g_r.programWorld);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, g_r.texIds);
    if (g_r.uIdLoc >= 0) glUniform1i(g_r.uIdLoc, 0);
    if (g_r.uGridLoc >= 0) {
        glUniform2f(g_r.uGridLoc,
                    static_cast<GLfloat>(g_r.gridW),
                    static_cast<GLfloat>(g_r.gridH));
    }
    if (g_r.uTimeLoc >= 0) glUniform1f(g_r.uTimeLoc, g_r.time);
    if (g_r.uDebugLoc >= 0) glUniform1f(g_r.uDebugLoc, g_r.debug ? 1.0f : 0.0f);
    glBindVertexArray(g_r.vao);
    glDrawArrays(GL_TRIANGLES, 0, 3);

    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glViewport(0, 0, surfW, surfH);
    glClearColor(0.04f, 0.05f, 0.07f, 1.0f);
    glClear(GL_COLOR_BUFFER_BIT);

    glViewport(rectX, rectY, rectW, rectH);
    glUseProgram(g_r.programUpscale);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, g_r.texWorld);
    if (g_r.uSrcLoc >= 0) glUniform1i(g_r.uSrcLoc, 0);
    if (g_r.uSrcTexelLoc >= 0) {
        glUniform2f(g_r.uSrcTexelLoc,
                    1.0f / static_cast<GLfloat>(fboW),
                    1.0f / static_cast<GLfloat>(fboH));
    }
    if (g_r.uSharpLoc >= 0) glUniform1f(g_r.uSharpLoc, 0.65f);
    glBindVertexArray(g_r.vao);
    glDrawArrays(GL_TRIANGLES, 0, 3);

    eglSwapBuffers(g_r.display, g_r.surface);

    const auto done = std::chrono::steady_clock::now();
    const float renderMs =
        static_cast<float>(std::chrono::duration<double, std::milli>(done - started).count());

    float simMs = 0.0f, r = 0.0f, f = 0.0f;
    unsigned char tier = 0;
    if (engine_stats(g_engine, &simMs, &r, &f, &tier) == 0) {
        engine_report_render_ms(g_engine, renderMs, renderMs + simMs);
    }

    if (!g_r.firstFrameLogged) {
        g_r.firstFrameLogged = true;
        const GLenum frameErr = glGetError();
        LOGI("first frame presented: %.2f ms (world %dx%d, rect %dx%d, screen %dx%d, grid %dx%d), glError=0x%x",
             renderMs, fboW, fboH, rectW, rectH, surfW, surfH, g_r.gridW, g_r.gridH, frameErr);
    }

    if (g_r.debug) {
        g_r.frameAccumMs += renderMs;
        g_r.frameCount++;
        if (g_r.frameCount % 60 == 0) {
            LOGI("[debug] render avg %.2f ms over %d frames (world %dx%d, rect %dx%d)",
                 g_r.frameAccumMs / g_r.frameCount, g_r.frameCount, fboW, fboH, rectW, rectH);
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

    if (g_r.texIds != 0) { glDeleteTextures(1, &g_r.texIds); g_r.texIds = 0; }
    if (g_r.texWorld != 0) { glDeleteTextures(1, &g_r.texWorld); g_r.texWorld = 0; }
    if (g_r.fbo != 0) { glDeleteFramebuffers(1, &g_r.fbo); g_r.fbo = 0; }
    if (g_r.vao != 0) { glDeleteVertexArrays(1, &g_r.vao); g_r.vao = 0; }
    if (g_r.programWorld != 0) { glDeleteProgram(g_r.programWorld); g_r.programWorld = 0; }
    if (g_r.programUpscale != 0) { glDeleteProgram(g_r.programUpscale); g_r.programUpscale = 0; }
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
    g_r.fboW = 0;
    g_r.fboH = 0;
    g_r.ready = false;
    g_r.firstFrameLogged = false;
}

// ---------------- JNI ----------------

/// Возвращает упакованные размеры сетки: (width << 32) | height.
extern "C" JNIEXPORT jlong JNICALL
Java_dev_sandbox_EngineView_nativeSuggestGrid(
    JNIEnv* /* env */, jobject /* this */, jfloat aspect, jint targetCells) {

    unsigned int w = 480, h = 270;
    const int rc = engine_suggest_grid(aspect,
                                       static_cast<unsigned long>(targetCells),
                                       &w, &h);
    if (rc != 0) {
        LOGE("engine_suggest_grid вернул %d, использую 480x270", rc);
        w = 480;
        h = 270;
    }
    LOGI("suggested grid: %ux%u (aspect=%.3f, target=%d)", w, h, aspect, targetCells);
    return (static_cast<jlong>(w) << 32) | static_cast<jlong>(h & 0xFFFFFFFFu);
}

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
    LOGI("active cells after seed: %u (grid %dx%d)",
         engine_active_cells(g_engine), width, height);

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

    const bool value = (enabled == JNI_TRUE);
    if (value == g_r.debug) {
        return;
    }
    g_r.debug = value;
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

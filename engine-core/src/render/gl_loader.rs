//! Минимальный загрузчик GLES 3.0/3.1 через eglGetProcAddress.
//!
//! Без новых крейтов и без bindgen: только те функции, которые реально
//! использует рендерер. Всё остальное — отсутствует, чтобы не тянуть вес.
//!
//! Заполняется один раз после создания EGL-контекста.

use std::os::raw::{c_char, c_uint, c_void};

pub type GLenum = c_uint;
pub type GLuint = c_uint;
pub type GLint = i32;
pub type GLsizei = i32;
pub type GLfloat = f32;

/// Указатели на GL-функции. Поля — Option<extern "C" fn ...>.
#[allow(non_snake_case)]
pub struct GlFns {
    pub ClearColor: unsafe extern "C" fn(GLfloat, GLfloat, GLfloat, GLfloat),
    pub Clear: unsafe extern "C" fn(GLenum),
    pub Viewport: unsafe extern "C" fn(GLint, GLint, GLsizei, GLsizei),

    pub GenTextures: unsafe extern "C" fn(GLsizei, *mut GLuint),
    pub BindTexture: unsafe extern "C" fn(GLenum, GLuint),
    pub TexImage2D: unsafe extern "C" fn(
        GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, *const c_void,
    ),
    pub TexSubImage2D: unsafe extern "C" fn(
        GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, *const c_void,
    ),
    pub TexParameteri: unsafe extern "C" fn(GLenum, GLenum, GLint),

    pub GenFramebuffers: unsafe extern "C" fn(GLsizei, *mut GLuint),
    pub BindFramebuffer: unsafe extern "C" fn(GLenum, GLuint),
    pub FramebufferTexture2D: unsafe extern "C" fn(GLenum, GLenum, GLenum, GLuint, GLint),

    pub CreateShader: unsafe extern "C" fn(GLenum) -> GLuint,
    pub ShaderSource: unsafe extern "C" fn(GLuint, GLsizei, *const *const c_char, *const GLint),
    pub CompileShader: unsafe extern "C" fn(GLuint),
    pub GetShaderiv: unsafe extern "C" fn(GLuint, GLenum, *mut GLint),
    pub GetShaderInfoLog: unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char),
    pub CreateProgram: unsafe extern "C" fn() -> GLuint,
    pub AttachShader: unsafe extern "C" fn(GLuint, GLuint),
    pub LinkProgram: unsafe extern "C" fn(GLuint),
    pub GetProgramiv: unsafe extern "C" fn(GLuint, GLenum, *mut GLint),
    pub GetProgramInfoLog: unsafe extern "C" fn(GLuint, GLsizei, *mut GLsizei, *mut c_char),
    pub UseProgram: unsafe extern "C" fn(GLuint),
    pub GetUniformLocation: unsafe extern "C" fn(GLuint, *const c_char) -> GLint,
    pub Uniform1f: unsafe extern "C" fn(GLint, GLfloat),
    pub Uniform1i: unsafe extern "C" fn(GLint, GLint),
    pub Uniform2f: unsafe extern "C" fn(GLint, GLfloat, GLfloat),
    pub Uniform3f: unsafe extern "C" fn(GLint, GLfloat, GLfloat, GLfloat),
    pub Uniform4f: unsafe extern "C" fn(GLint, GLfloat, GLfloat, GLfloat, GLfloat),

    pub GenBuffers: unsafe extern "C" fn(GLsizei, *mut GLuint),
    pub BindBuffer: unsafe extern "C" fn(GLenum, GLuint),
    pub BufferData: unsafe extern "C" fn(GLenum, isize, *const c_void, GLenum),

    pub DrawArrays: unsafe extern "C" fn(GLenum, GLint, GLsizei),
    pub DrawArraysInstanced: unsafe extern "C" fn(GLenum, GLint, GLsizei, GLsizei),
    pub VertexAttribPointer: unsafe extern "C" fn(GLint, GLint, GLenum, u8, GLsizei, *const c_void),
    pub EnableVertexAttribArray: unsafe extern "C" fn(GLuint),
    pub VertexAttribDivisor: unsafe extern "C" fn(GLuint, GLuint),

    pub Enable: unsafe extern "C" fn(GLenum),
    pub Disable: unsafe extern "C" fn(GLenum),
    pub BlendFunc: unsafe extern "C" fn(GLenum, GLenum),
    pub ActiveTexture: unsafe extern "C" fn(GLenum),
    pub GetError: unsafe extern "C" fn() -> GLenum,
}

/// Число текстурных юнитов, которые рендерер реально использует.
pub const MAX_TEXTURE_UNITS: usize = 6;

/// Ищет GL-функцию по имени в текущем EGL-контексте.
/// Возвращает None, если функция недоступна — вызывающий обязан проверить.
#[cfg(target_os = "android")]
pub unsafe fn load_symbol(name: &[u8]) -> Option<*const c_void> {
    // eglGetProcAddress из libEGL; для ядра GLES также можно dlsym libGLESv3
    extern "C" {
        fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    }
    let p = eglGetProcAddress(name.as_ptr() as *const c_char);
    if p.is_null() {
        None
    } else {
        Some(p)
    }
}

/// Host-заглушка: на x86_64 GL не грузится, рендер не используется.
#[cfg(not(target_os = "android"))]
pub unsafe fn load_symbol(_name: &[u8]) -> Option<*const c_void> {
    None
}

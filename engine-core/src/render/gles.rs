//! GLES3 fullscreen rendering pipeline.
//!
//! Архитектура:
//! - 1 draw call на мир (fullscreen triangle, без VBO)
//! - Data-texture RGBA8: R=materialId, G=temp, B=life, A=flags
//! - Detail-texture atlas: тайлинг в мировых UV
//! - Нормали из градиента плотности (Sobel)
//! - Карта света от огня/лавы
//!
//! ≤ 6 draw calls за кадр: мир (1) + частицы (1 instanced) + фон (2) + UI (Compose, отдельно).

use crate::world::World;
use std::os::raw::c_void;

/// Рендерит один кадр мира.
/// surface: ANativeWindow* (из JNI).
#[cfg(target_os = "android")]
pub fn render_frame(world: &World, surface: *mut c_void) {
    // TODO (M2): Полный GLES3 pipeline:
    // 1. EGL context setup (один раз при surfaceCreated)
    // 2. Загрузка data-texture (RGBA8) из world.mat/temp/life/flags
    // 3. Fullscreen triangle (gl_VertexID, без VBO)
    // 4. Fragment shader: data-texture → normal → detail-atlas → lighting
    // 5. glDrawArrays(GL_TRIANGLES, 0, 3)
    //
    // Пока — заглушка для компиляции
    let _ = world;
    let _ = surface;
}

/// Host-заглушка (не используется на Android)
#[cfg(not(target_os = "android"))]
pub fn render_frame(_world: &World, _surface: *mut c_void) {
    // Не используется на host
}

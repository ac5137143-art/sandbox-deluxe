//! C-API для JNI bridge (EngineBridge.cpp).
//!
//! Минимальный набор функций для Kotlin-хоста:
//! - engine_create/destroy: управление миром
//! - engine_step: фикс-тик симуляции
//! - engine_render: запуск рендера (вызывается из render-thread)
//! - engine_input: push команды в очередь ввода конкретного мира
//! - engine_stats: получение статистики кадров
//! - engine_version: версия движка (для лога и проверки сборки)
//!
//! Никаких аллокаций в горячем пути — всё статик/stack.

use crate::world::World;
use std::os::raw::{c_char, c_void};

/// Opaque handle для мира (передаётся в Kotlin через jlong)
#[repr(C)]
pub struct EngineHandle {
    world: *mut World,
}

/// Версия движка как C-строка (статик, без аллокаций).
#[no_mangle]
pub extern "C" fn engine_version() -> *const c_char {
    crate::ENGINE_VERSION_CSTR.as_ptr() as *const c_char
}

/// Создаёт новый мир с адаптивной сеткой.
/// Возвращает opaque handle (nullptr при ошибке).
#[no_mangle]
pub extern "C" fn engine_create(width: usize, height: usize) -> *mut EngineHandle {
    let world = Box::new(World::new(width, height));
    let handle = Box::new(EngineHandle {
        world: Box::into_raw(world),
    });
    Box::into_raw(handle)
}

/// Уничтожает мир и освобождает память.
#[no_mangle]
pub extern "C" fn engine_destroy(handle: *mut EngineHandle) {
    if !handle.is_null() {
        unsafe {
            let h = Box::from_raw(handle);
            if !h.world.is_null() {
                drop(Box::from_raw(h.world));
            }
        }
    }
}

/// Выполняет один фикс-тик симуляции.
#[no_mangle]
pub extern "C" fn engine_step(handle: *mut EngineHandle) {
    if !handle.is_null() {
        unsafe {
            let h = &*handle;
            if !h.world.is_null() {
                (*h.world).step();
            }
        }
    }
}

/// Запускает рендер кадра (вызывается из render-thread).
#[no_mangle]
pub extern "C" fn engine_render(handle: *mut EngineHandle, surface: *mut c_void) {
    if !handle.is_null() && !surface.is_null() {
        unsafe {
            let h = &*handle;
            if !h.world.is_null() {
                crate::render::gles::render_frame(&*h.world, surface);
            }
        }
    }
}

/// Push команды ввода в очередь конкретного мира.
/// action: 0=down, 1=move, 2=up
#[no_mangle]
pub extern "C" fn engine_input(
    handle: *mut EngineHandle,
    x: f32,
    y: f32,
    mat: u8,
    action: u8,
) {
    if !handle.is_null() {
        unsafe {
            let h = &*handle;
            if !h.world.is_null() {
                (*h.world).push_input(x, y, mat, action);
            }
        }
    }
}

/// Получает статистику кадров (для лога раз в 60 кадров).
#[no_mangle]
pub extern "C" fn engine_stats(
    handle: *mut EngineHandle,
    out_sim_ms: *mut f32,
    out_render_ms: *mut f32,
    out_frame_ms: *mut f32,
    out_tier: *mut u8,
) -> i32 {
    if handle.is_null() {
        return -1;
    }
    unsafe {
        let h = &*handle;
        if h.world.is_null() {
            return -1;
        }
        let world = &*h.world;
        if !out_sim_ms.is_null() {
            *out_sim_ms = world.stats.sim_ms;
        }
        if !out_render_ms.is_null() {
            *out_render_ms = world.stats.render_ms;
        }
        if !out_frame_ms.is_null() {
            *out_frame_ms = world.stats.frame_ms;
        }
        if !out_tier.is_null() {
            *out_tier = world.stats.tier;
        }
    }
    0
}

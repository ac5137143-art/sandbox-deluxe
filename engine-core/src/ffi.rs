//! C-API для JNI bridge (EngineBridge.cpp).
//!
//! Граница C-API не должна убивать процесс: при некорректных аргументах
//! возвращаем nullptr / код ошибки, а не срабатываем assert'ом (panic = abort).

use crate::world::{Mat, World, MAX_CELLS};
use std::os::raw::{c_char, c_void};

/// Opaque handle для мира
#[repr(C)]
pub struct EngineHandle {
    world: *mut World,
}

#[inline]
fn world_ref<'a>(handle: *mut EngineHandle) -> Option<&'a World> {
    if handle.is_null() {
        return None;
    }
    unsafe {
        let h = &*handle;
        if h.world.is_null() {
            None
        } else {
            Some(&*h.world)
        }
    }
}

#[inline]
fn world_mut<'a>(handle: *mut EngineHandle) -> Option<&'a mut World> {
    if handle.is_null() {
        return None;
    }
    unsafe {
        let h = &mut *handle;
        if h.world.is_null() {
            None
        } else {
            Some(&mut *h.world)
        }
    }
}

#[no_mangle]
pub extern "C" fn engine_version() -> *const c_char {
    crate::ENGINE_VERSION_CSTR.as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn engine_max_cells() -> usize {
    MAX_CELLS
}

/// Подбор размеров сетки под пропорции области просмотра.
/// `aspect` = ширина / высота. Возвращает 0 при успехе, -1 при ошибке.
#[no_mangle]
pub extern "C" fn engine_suggest_grid(
    aspect: f32,
    target_cells: usize,
    out_w: *mut u32,
    out_h: *mut u32,
) -> i32 {
    if out_w.is_null() || out_h.is_null() {
        return -1;
    }
    let (w, h) = crate::grid::suggest_grid(aspect, target_cells);
    unsafe {
        *out_w = w as u32;
        *out_h = h as u32;
    }
    0
}

/// Создаёт мир с сеткой width×height (сетка СИМУЛЯЦИИ, не пиксели экрана).
#[no_mangle]
pub extern "C" fn engine_create(width: usize, height: usize) -> *mut EngineHandle {
    if width == 0 || height == 0 {
        return std::ptr::null_mut();
    }
    match width.checked_mul(height) {
        Some(cells) if cells <= MAX_CELLS => {}
        _ => return std::ptr::null_mut(),
    }

    let world = Box::new(World::new(width, height));
    let handle = Box::new(EngineHandle {
        world: Box::into_raw(world),
    });
    Box::into_raw(handle)
}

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

#[no_mangle]
pub extern "C" fn engine_step(handle: *mut EngineHandle) {
    if let Some(w) = world_mut(handle) {
        w.step();
    }
}

/// Рендер живёт в EngineBridge.cpp (EGL/GLES3); символ оставлен для совместимости.
#[no_mangle]
pub extern "C" fn engine_render(handle: *mut EngineHandle, surface: *mut c_void) {
    let _ = (handle, surface);
}

#[no_mangle]
pub extern "C" fn engine_input(
    handle: *mut EngineHandle,
    x: f32,
    y: f32,
    mat: u8,
    action: u8,
) {
    if let Some(w) = world_ref(handle) {
        let _ = w.push_input(x, y, mat, action);
    }
}

#[no_mangle]
pub extern "C" fn engine_stats(
    handle: *mut EngineHandle,
    out_sim_ms: *mut f32,
    out_render_ms: *mut f32,
    out_frame_ms: *mut f32,
    out_tier: *mut u8,
) -> i32 {
    let w = match world_ref(handle) {
        Some(w) => w,
        None => return -1,
    };
    unsafe {
        if !out_sim_ms.is_null() {
            *out_sim_ms = w.stats.sim_ms;
        }
        if !out_render_ms.is_null() {
            *out_render_ms = w.stats.render_ms;
        }
        if !out_frame_ms.is_null() {
            *out_frame_ms = w.stats.frame_ms;
        }
        if !out_tier.is_null() {
            *out_tier = w.stats.tier;
        }
    }
    0
}

/// C++ сообщает своё время кадра — иначе панель отладки показывает нули.
#[no_mangle]
pub extern "C" fn engine_report_render_ms(
    handle: *mut EngineHandle,
    render_ms: f32,
    frame_ms: f32,
) {
    if let Some(w) = world_mut(handle) {
        w.stats.render_ms = render_ms;
        w.stats.frame_ms = frame_ms;
    }
}

/// Сколько непустых клеток в мире — диагностика «сцена пуста или нет».
#[no_mangle]
pub extern "C" fn engine_active_cells(handle: *mut EngineHandle) -> u32 {
    match world_ref(handle) {
        Some(w) => w.mat.iter().filter(|&&m| m != 0).count() as u32,
        None => 0,
    }
}

/// Указатель на массив materialId (R8) размером w*h — для загрузки в текстуру.
#[no_mangle]
pub extern "C" fn engine_grid_ptr(handle: *mut EngineHandle) -> *const u8 {
    match world_ref(handle) {
        Some(w) => w.mat.as_ptr(),
        None => std::ptr::null(),
    }
}

#[no_mangle]
pub extern "C" fn engine_grid_dims(
    handle: *mut EngineHandle,
    out_w: *mut u32,
    out_h: *mut u32,
) -> i32 {
    let w = match world_ref(handle) {
        Some(w) => w,
        None => return -1,
    };
    unsafe {
        if !out_w.is_null() {
            *out_w = w.width as u32;
        }
        if !out_h.is_null() {
            *out_h = w.height as u32;
        }
    }
    0
}

/// Сцена-затравка: чтобы после запуска было что видно.
/// Пропорции считаются от размеров сетки, поэтому работает при любой форме.
#[no_mangle]
pub extern "C" fn engine_seed_demo(handle: *mut EngineHandle) {
    let w = match world_mut(handle) {
        Some(w) => w,
        None => return,
    };

    let gw = w.width;
    let gh = w.height;
    if gw < 16 || gh < 16 {
        return;
    }

    // Пол из стены (последние 2 ряда)
    for y in gh.saturating_sub(2)..gh {
        for x in 0..gw {
            w.set_cell(x, y, Mat::Wall);
        }
    }

    // Боковые стены
    for y in 0..gh {
        w.set_cell(0, y, Mat::Wall);
        w.set_cell(gw - 1, y, Mat::Wall);
    }

    // Песчаный холм слева
    let sand_cx = gw / 4;
    let sand_base = gh - 3;
    for dy in 0..(gh / 5) {
        let y = sand_base.saturating_sub(dy);
        let half = (gh / 10).saturating_sub(dy / 2).max(1);
        for dx in 0..half {
            let x1 = sand_cx.saturating_add(dx);
            let x2 = sand_cx.saturating_sub(dx);
            if x1 < gw {
                w.set_cell(x1, y, Mat::Sand);
            }
            if x2 < gw {
                w.set_cell(x2, y, Mat::Sand);
            }
        }
    }

    // Вода справа — заполняет «нишу» до середины высоты
    let water_x0 = gw / 2 + gw / 10;
    let water_x1 = (gw - 4).min(water_x0 + gw / 4);
    for y in (gh - 3).saturating_sub(gh / 5)..(gh - 2) {
        for x in water_x0..water_x1 {
            w.set_cell(x, y, Mat::Water);
        }
    }

    // Лава — карман внизу справа
    for y in (gh - 4)..(gh - 2) {
        for x in (gw - gw / 5)..(gw - 3) {
            w.set_cell(x, y, Mat::Lava);
        }
    }

    // Каменные платформы по центру (ступени)
    let step = gh / 6;
    for i in 0..3 {
        let y = gh / 2 + i * (step / 2);
        if y >= gh - 4 {
            break;
        }
        let x0 = gw / 6 + i * (gw / 8);
        let x1 = (x0 + gw / 4).min(gw - 2);
        for x in x0..x1 {
            w.set_cell(x, y, Mat::Stone);
        }
    }

    // Лёд сверху слева, масло сверху справа
    for y in 2..(2 + gh / 12) {
        let x1 = (gw / 2).min(gw - 2);
        for x in (gw / 8)..x1 {
            w.set_cell(x, y, Mat::Ice);
        }
    }
    for y in 2..(2 + gh / 16) {
        let x0 = gw / 2 + gw / 8;
        for x in x0..(gw - 3).min(x0 + gw / 6) {
            w.set_cell(x, y, Mat::Oil);
        }
    }
}

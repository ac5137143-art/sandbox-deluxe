//! GLES3 рендер: цепочка проходов и политика разрешений.
//!
//! Главное решение (почему так): на Mali-G57 MP1 (1 шейдерный кластер,
//! tile-based) цена пикселя — главный лимит, а не число треугольников.
//! Поэтому:
//!   1. Мир рисуется ОДНИМ fullscreen-треугольником в пониженном разрешении
//!      (render_scale 0.60..1.00, подбирается адаптивно по времени кадра).
//!   2. Дорогие эффекты (свет, bloom) считаются в 1/4 и 1/8 разрешения —
//!      как в Unity URP 2D (Light Render Texture 0.5x и меньше).
//!   3. Финал — один проход tonemap + один проход edge-aware апскейла.
//!      Это основной урок DLSS/FSR: восстановить пикселы дешевле, чем
//!      нарисовать их нативно (см. docs/RENDER_PIPELINE.md).
//!
//! Порядок проходов и их разрешения:
//!
//!  #  проход            шейдер                  разрешение        fetch/px
//!  1  world             world.frag              0.60..1.00 × экран     6
//!  2  light bleed       light.frag              × 0.25                 9
//!  3  particles         particles.frag          0.60..1.00 × экран     0
//!  4  bloom down ×2     bloom_down.frag         × 0.25, × 0.125        4
//!  5  bloom up ×2       bloom_up.frag           × 0.125, × 0.25        9
//!  6  tonemap           tonemap.frag            × render_scale         3
//!  7  upscale           upscale.frag            × экран (нативно)      5
//!
//! Draw calls: 1 (мир) + 1 (частицы, instanced) + 5 (полноэкранные проходы, без VBO).
//! Смен состояния на кадр: 7 FBO-привязок, 0 смен шейдера внутри прохода.

use crate::world::World;
use std::os::raw::c_void;

/// Разрешение рабочих буферов (зависит от render_scale).
#[derive(Clone, Copy, Debug)]
pub struct RenderTargets {
    pub screen_w: u32,
    pub screen_h: u32,
    /// Ширина/высота проходов мира (render_scale от экрана).
    pub world_w: u32,
    pub world_h: u32,
    /// Карта света (1/4).
    pub light_w: u32,
    pub light_h: u32,
    /// Bloom уровень 1 (1/4) и уровень 2 (1/8).
    pub bloom_a_w: u32,
    pub bloom_a_h: u32,
    pub bloom_b_w: u32,
    pub bloom_b_h: u32,
}

impl RenderTargets {
    pub fn new(screen_w: u32, screen_h: u32, render_scale: f32) -> Self {
        let s = render_scale.clamp(0.5, 1.0);
        let w = ((screen_w as f32 * s) as u32).max(1);
        let h = ((screen_h as f32 * s) as u32).max(1);
        Self {
            screen_w,
            screen_h,
            world_w: w,
            world_h: h,
            light_w: (screen_w / 4).max(1),
            light_h: (screen_h / 4).max(1),
            bloom_a_w: (screen_w / 4).max(1),
            bloom_a_h: (screen_h / 4).max(1),
            bloom_b_w: (screen_w / 8).max(1),
            bloom_b_h: (screen_h / 8).max(1),
        }
    }

    /// Полное число пикселей, на которое приходится фрагментный шейдинг за кадр.
    /// Используется для бюджета и для адаптации render_scale.
    pub fn shaded_pixels(&self) -> u64 {
        let world = self.world_w as u64 * self.world_h as u64;
        let light = self.light_w as u64 * self.light_h as u64;
        let bloom_a = self.bloom_a_w as u64 * self.bloom_a_h as u64;
        let bloom_b = self.bloom_b_w as u64 * self.bloom_b_h as u64;
        let screen = self.screen_w as u64 * self.screen_h as u64;
        // мир + свет + 2 bloom-down + 2 bloom-up + tonemap + upscale
        world + light + 2 * bloom_a + 2 * bloom_b + world + screen
    }
}

/// Параметры качества, которые крутит адаптивная логика.
#[derive(Clone, Copy, Debug)]
pub struct QualitySettings {
    pub render_scale: f32,
    pub light_radius: f32,
    pub bloom_threshold: f32,
    pub bloom_intensity: f32,
    pub sharpness: f32,
    pub exposure: f32,
    pub vignette: f32,
    pub thermal_mode: bool,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self {
            render_scale: 0.80,
            light_radius: 8.0,
            bloom_threshold: 0.85,
            bloom_intensity: 0.55,
            sharpness: 0.65,
            exposure: 1.15,
            vignette: 0.35,
            thermal_mode: false,
        }
    }
}

impl QualitySettings {
    /// Деградация при троттлинге: сначала разрешение, потом эффекты.
    /// Никогда не снижаем ниже 0.60 — иначе текстуры мылятся.
    pub fn degrade(&mut self) {
        if self.render_scale > 0.72 {
            self.render_scale = (self.render_scale - 0.08).max(0.60);
        } else if self.bloom_intensity > 0.0 {
            self.bloom_intensity = 0.0;
        } else {
            self.light_radius = 4.0;
            self.vignette = 0.0;
            self.sharpness = 0.85;
        }
    }

    /// Восстановление качества, когда есть запас по кадру.
    pub fn improve(&mut self) {
        if self.light_radius < 8.0 {
            self.light_radius = 8.0;
            self.vignette = 0.35;
        } else if self.bloom_intensity < 0.55 {
            self.bloom_intensity = 0.55;
        } else if self.render_scale < 1.0 {
            self.render_scale = (self.render_scale + 0.05).min(1.0);
        }
    }
}

/// Проверка на этапе сборки/старта: шейдеры вкомпилированы в бинарь.
pub fn embedded_shader_count() -> usize {
    crate::render::shaders::ALL.len()
}

/// Рендер одного кадра.
///
/// M2: здесь будет реальная последовательность GL-вызовов через gl_loader::GlFns.
/// Сейчас — только расчёт буферов и адаптация качества, чтобы логика была
/// проверяема без GPU (host-тесты считают shaded_pixels и degrade/improve).
#[cfg(target_os = "android")]
pub fn render_frame(world: &World, surface: *mut c_void) {
    let _ = (world, surface);
    // TODO(M2): 1) обновить uId/uField/uProps (dirty-rect texSubImage2D)
    //           2) пройти цепочку проходов из таблицы выше
    //           3) отдать кадр в ANativeWindow через eglSwapBuffers
}

#[cfg(not(target_os = "android"))]
pub fn render_frame(_world: &World, _surface: *mut c_void) {
    // На host рендер не используется: логика проходов тестируется через
    // RenderTargets/QualitySettings без GPU.
}

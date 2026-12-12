//! Host-тесты рендер-логики без GPU.
//!
//! Проверяем то, что реально определяет производительность на Mali:
//! бюджет отрисованных пикселей и порядок адаптации качества.

use engine_core::render::gles::{QualitySettings, RenderTargets};
use engine_core::render::shaders;

#[test]
fn realme_note50_pixel_budget_is_reasonable() {
    // 720x1600, render_scale 0.80
    let rt = RenderTargets::new(720, 1600, 0.80);

    assert_eq!(rt.world_w, 576);
    assert_eq!(rt.world_h, 1280);
    assert_eq!(rt.light_w, 180);
    assert_eq!(rt.light_h, 400);

    let px = rt.shaded_pixels();
    // Ожидаем ~2.88M пикселей за кадр. Границы — чтобы тест ловил
    // случайное удвоение прохода, а не шум округления.
    assert!(px > 2_500_000, "слишком мало пикселей: {px}");
    assert!(px < 3_500_000, "слишком много пикселей: {px}");
}

#[test]
fn lower_render_scale_costs_fewer_pixels() {
    let full = RenderTargets::new(720, 1600, 1.0).shaded_pixels();
    let low = RenderTargets::new(720, 1600, 0.60).shaded_pixels();
    assert!(low < full, "снижение render_scale должно уменьшать работу");
}

#[test]
fn render_scale_is_clamped() {
    let rt_low = RenderTargets::new(720, 1600, 0.1);
    assert_eq!(rt_low.world_w, 360); // clamped к 0.5

    let rt_high = RenderTargets::new(720, 1600, 4.0);
    assert_eq!(rt_high.world_w, 720); // clamped к 1.0
}

#[test]
fn degrade_prefers_resolution_then_drops_bloom() {
    let mut q = QualitySettings::default();
    let start_scale = q.render_scale;

    // Сначала теряем разрешение, а не эффекты
    q.degrade();
    assert!(q.render_scale < start_scale);
    assert!(q.bloom_intensity > 0.0, "bloom не должен выключаться первым");

    // Добираем до минимального разрешения и только потом глушим bloom
    for _ in 0..10 {
        q.degrade();
    }
    assert!(q.render_scale >= 0.60, "render_scale не должен уходить ниже 0.60");
    assert_eq!(q.bloom_intensity, 0.0);
}

#[test]
fn improve_restores_bloom_before_resolution() {
    let mut q = QualitySettings::default();
    for _ in 0..10 {
        q.degrade();
    }
    let low_scale = q.render_scale;

    q.improve();
    assert!(q.light_radius > 4.0, "сначала возвращаем свет/виньетку");

    for _ in 0..10 {
        q.improve();
    }
    assert!(q.bloom_intensity > 0.0, "bloom должен вернуться");
    assert!(q.render_scale >= low_scale);
}

#[test]
fn all_shaders_are_embedded() {
    // 9 шейдеров: world(2), light, particles(2), bloom(2), upscale, tonemap
    assert_eq!(shaders::ALL.len(), 9);
    for (name, src) in shaders::ALL {
        assert!(src.contains("#version 300 es"), "{name}: нет ES 3.0 директивы");
    }
    // В world-шейдере не должно быть discard (стабильность на Mali)
    assert!(!shaders::WORLD_FRAG.contains("discard"));
    // В хот-пути мира не должно быть циклов
    assert!(!shaders::WORLD_FRAG.contains("for ("));
}

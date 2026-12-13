//! Подбор размеров сетки симуляции под пропорции экрана.
//!
//! Зачем: жёсткая сетка 480×270 (16:9) на области 720×1208 (9:15) давала
//! узкую полосу по центру и клетку ~1.5 px на экране. Здесь размеры
//! подбираются так, чтобы пропорция сетки совпадала с пропорцией области
//! просмотра при заданном числе клеток — то есть CPU-цена та же.

use crate::world::MAX_CELLS;

/// Возвращает (ширина, высота) сетки: пропорция близка к `aspect`
/// (ширина/высота), число клеток — около `target_cells`, но не больше
/// MAX_CELLS. Размеры — чётные.
///
/// Некорректный `aspect` (0, отрицательный, NaN, абсурдно большой) заменяется
/// на 16:9, чтобы граница C-API не могла получить бессмысленную сетку.
pub fn suggest_grid(aspect: f32, target_cells: usize) -> (usize, usize) {
    let a = if aspect.is_finite() && aspect > 0.05 && aspect < 20.0 {
        aspect
    } else {
        16.0 / 9.0
    };

    let target = target_cells.clamp(10_000, MAX_CELLS) as f32;

    // h = sqrt(cells / aspect), w = aspect * h
    let mut h = (target / a).sqrt().round() as usize;
    h = h.clamp(48, 4096);
    let mut w = ((h as f32) * a).round() as usize;
    w = w.clamp(48, 4096);

    // Чётные размеры
    w = (w + 1) & !1;
    h = (h + 1) & !1;

    // Укладываемся в лимит числа клеток
    while w.saturating_mul(h) > MAX_CELLS {
        w = w.saturating_sub(2).max(48);
        h = h.saturating_sub(2).max(48);
    }

    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratio_error(aspect: f32, w: usize, h: usize) -> f32 {
        ((w as f32 / h as f32) - aspect).abs() / aspect
    }

    #[test]
    fn matches_phone_view_area() {
        // Realme Note 50: область под мир 720×1208
        let aspect = 720.0 / 1208.0;
        let (w, h) = suggest_grid(aspect, 130_000);
        assert!(w * h <= MAX_CELLS, "превышен лимит клеток: {w}x{h}");
        assert!(w >= 200 && h >= 380, "сетка подозрительно мала: {w}x{h}");
        assert!(ratio_error(aspect, w, h) < 0.03, "пропорция кривая: {w}x{h}");
    }

    #[test]
    fn matches_landscape() {
        let aspect = 16.0 / 9.0;
        let (w, h) = suggest_grid(aspect, 130_000);
        assert!(w * h <= MAX_CELLS);
        assert!(ratio_error(aspect, w, h) < 0.03, "пропорция кривая: {w}x{h}");
    }

    #[test]
    fn garbage_aspect_falls_back() {
        for aspect in [0.0f32, -5.0, f32::NAN, 1000.0] {
            let (w, h) = suggest_grid(aspect, 130_000);
            assert!(w >= 48 && h >= 48, "сетка слишком мала для aspect={aspect}");
            assert!(w * h <= MAX_CELLS);
        }
    }

    #[test]
    fn respects_cell_budget() {
        for target in [10_000usize, 130_000, MAX_CELLS] {
            let (w, h) = suggest_grid(0.6, target);
            assert!(w * h <= MAX_CELLS, "{w}x{h} больше лимита");
        }
    }
}

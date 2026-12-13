//! Подбор размеров сетки симуляции под пропорции экрана.
//!
//! Зачем: жёсткая сетка 480×270 (16:9) на области 720×1208 (9:15) давала
//! узкую полосу по центру и клетку ~1.5 px на экране. Здесь размеры
//! подбираются так, чтобы пропорция сетки совпадала с пропорцией области
//! просмотра при заданном числе клеток — то есть CPU-цена та же.
//!
//! ВАЖНО: размеры кратны 4. Иначе строки массива материала (ширина 278 байт
//! и подобные) не выровнены, а GL_UNPACK_ALIGNMENT по умолчанию равен 4 —
//! драйвер читает строки с неверным шагом и уходит за конец буфера (SIGSEGV).

use crate::world::MAX_CELLS;

/// Минимальный размер стороны, чтобы вырожденная сетка не дошла до рендера.
const MIN_SIDE: usize = 48;

/// Возвращает (ширина, высота) сетки: пропорция близка к `aspect`
/// (ширина/высота), число клеток — около `target_cells`, но не больше
/// MAX_CELLS. Размеры кратны 4.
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
    let h = (target / a).sqrt().round() as usize;
    let h = h.clamp(MIN_SIDE, 4096);
    let w = ((h as f32) * a).round() as usize;
    let w = w.clamp(MIN_SIDE, 4096);

    // Кратность 4 — под выравнивание строк при загрузке в текстуру
    let mut w = ((w + 3) / 4) * 4;
    let mut h = ((h + 3) / 4) * 4;

    // Укладываемся в лимит числа клеток
    while w.saturating_mul(h) > MAX_CELLS {
        w = w.saturating_sub(4).max(MIN_SIDE);
        h = h.saturating_sub(4).max(MIN_SIDE);
    }

    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratio_error(aspect: f32, w: usize, h: usize) -> f32 {
        ((w as f32 / h as f32) - aspect).abs() / aspect
    }

    fn assert_aligned(w: usize, h: usize) {
        assert_eq!(w % 4, 0, "ширина {w} не кратна 4 — строки не выровнены");
        assert_eq!(h % 4, 0, "высота {h} не кратна 4");
    }

    #[test]
    fn matches_phone_view_area() {
        // Realme Note 50: область под мир 720×1208
        let aspect = 720.0 / 1208.0;
        let (w, h) = suggest_grid(aspect, 130_000);
        assert!(w * h <= MAX_CELLS, "превышен лимит клеток: {w}x{h}");
        assert!(w >= 200 && h >= 380, "сетка подозрительно мала: {w}x{h}");
        assert!(ratio_error(aspect, w, h) < 0.04, "пропорция кривая: {w}x{h}");
        assert_aligned(w, h);
    }

    #[test]
    fn matches_landscape() {
        let aspect = 16.0 / 9.0;
        let (w, h) = suggest_grid(aspect, 130_000);
        assert!(w * h <= MAX_CELLS);
        assert!(ratio_error(aspect, w, h) < 0.04, "пропорция кривая: {w}x{h}");
        assert_aligned(w, h);
    }

    #[test]
    fn garbage_aspect_falls_back() {
        for aspect in [0.0f32, -5.0, f32::NAN, 1000.0] {
            let (w, h) = suggest_grid(aspect, 130_000);
            assert!(w >= MIN_SIDE && h >= MIN_SIDE, "мелко для aspect={aspect}");
            assert!(w * h <= MAX_CELLS);
            assert_aligned(w, h);
        }
    }

    #[test]
    fn respects_cell_budget_and_alignment() {
        for target in [10_000usize, 130_000, MAX_CELLS] {
            let (w, h) = suggest_grid(0.6, target);
            assert!(w * h <= MAX_CELLS, "{w}x{h} больше лимита");
            assert_aligned(w, h);
        }
    }
}

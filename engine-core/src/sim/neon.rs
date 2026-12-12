//! NEON-оптимизированный thermal pass для aarch64.
//!
//! Схема: внутренность сетки обрабатывается векторами по 4 клетки (f32x4),
//! границы (1-я/последняя строка и столбец) — скалярно.
//!
//! ВАЖНО: intrinsics `vgetq_lane_f32` / `vsetq_lane_f32` в Rust требуют
//! КОНСТАНТНЫЙ номер линии — поэтому извлечение линий здесь не используется
//! вообще. Вместо этого соседи читаются векторными загрузками со сдвигом
//! на ±1 элемент и ±1 строку — это и быстрее, и корректно.
//!
//! Коэффициенты те же, что в скалярном пути (world.rs):
//!   t' = t * 0.7 + (sum / count) * 0.3, где count = 5 для внутренности.

/// Один шаг теплопроводности: внутренность векторами, границы скалярно.
/// `temp` обновляется на месте (как и в скалярном пути).
#[cfg(target_arch = "aarch64")]
#[inline]
pub unsafe fn thermal_step_neon(_mat: *const u8, temp: *mut f32, w: usize, h: usize) {
    if w == 0 || h == 0 {
        return;
    }

    // Сетка слишком мала для внутренности — только скалярный проход.
    if w < 3 || h < 3 {
        for y in 0..h {
            for x in 0..w {
                scalar_cell(temp, w, h, x, y);
            }
        }
        return;
    }

    use std::arch::aarch64::*;

    let keep = vdupq_n_f32(0.7);
    let blend = vdupq_n_f32(0.3);
    let inv5 = vdupq_n_f32(0.2); // 1/5 для внутренних клеток

    for y in 1..h - 1 {
        let row = y * w;
        let mut x = 1usize;

        // Векторный проход по внутренности строки: 4 клетки за раз.
        while x + 4 <= w - 1 {
            let i = row + x;

            let c = vld1q_f32(temp.add(i));
            let l = vld1q_f32(temp.add(i - 1));
            let r = vld1q_f32(temp.add(i + 1));
            let u = vld1q_f32(temp.add(i - w));
            let d = vld1q_f32(temp.add(i + w));

            let sum = vaddq_f32(vaddq_f32(c, l), vaddq_f32(r, vaddq_f32(u, d)));
            let avg = vmulq_f32(sum, inv5);
            let out = vaddq_f32(vmulq_f32(c, keep), vmulq_f32(avg, blend));

            vst1q_f32(temp.add(i), out);

            x += 4;
        }

        // Хвост строки и края (x = 0, x = w-1) — скалярно.
        for xx in x..w - 1 {
            scalar_cell(temp, w, h, xx, y);
        }
        scalar_cell(temp, w, h, 0, y);
        scalar_cell(temp, w, h, w - 1, y);
    }

    // Верхняя и нижняя строки — целиком скалярно.
    for x in 0..w {
        scalar_cell(temp, w, h, x, 0);
        scalar_cell(temp, w, h, x, h - 1);
    }
}

/// Скалярная обработка одной клетки (границы, хвосты, мелкие сетки).
#[cfg(target_arch = "aarch64")]
#[inline]
unsafe fn scalar_cell(temp: *mut f32, w: usize, h: usize, x: usize, y: usize) {
    let idx = y * w + x;
    let mut sum = *temp.add(idx);
    let mut count = 1.0f32;

    if y > 0 {
        sum += *temp.add((y - 1) * w + x);
        count += 1.0;
    }
    if y + 1 < h {
        sum += *temp.add((y + 1) * w + x);
        count += 1.0;
    }
    if x > 0 {
        sum += *temp.add(y * w + (x - 1));
        count += 1.0;
    }
    if x + 1 < w {
        sum += *temp.add(y * w + (x + 1));
        count += 1.0;
    }

    *temp.add(idx) = *temp.add(idx) * 0.7 + (sum / count) * 0.3;
}

/// Заглушка для не-aarch64: не вызывается, нужна для компиляции.
#[cfg(not(target_arch = "aarch64"))]
#[inline]
pub unsafe fn thermal_step_neon(
    _mat: *const u8,
    _temp: *mut f32,
    _w: usize,
    _h: usize,
) {
}

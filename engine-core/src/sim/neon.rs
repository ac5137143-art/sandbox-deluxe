//! NEON-оптимизированный thermal pass.
//!
//! Обрабатывает 4 клетки за инструкцию (f32x4).
//! Доступно только на aarch64 (ARMv8-A).
//! На x86_64 host — scalar fallback в world.rs.

/// Thermal diffusion pass: 4 клетки за NEON-инструкцию.
///
/// mat: указатель на materialId (не используется в thermal, но нужен для контекста)
/// temp: указатель на temperature (f32, обновляется in-place)
/// w, h: размеры сетки
///
/// Алгоритм: temp[i] = temp[i] * 0.7 + avg(neighbors) * 0.3
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn thermal_step_neon(
    mat: *const u8,
    temp: *mut f32,
    w: usize,
    h: usize,
) {
    use std::arch::aarch64::*;

    let n = w * h;
    let mut idx = 0usize;

    // Обрабатываем 4 клетки за раз (f32x4)
    while idx + 4 <= n {
        // Загружаем 4 текущие температуры
        let t = vld1q_f32(temp.add(idx));

        // Собираем среднее соседей для каждой клетки
        let mut sum = t;
        let mut count = vdupq_n_f32(1.0);

        // Для каждой из 4 клеток проверяем 4 соседа
        // (это упрощённо — в реальности нужно учитывать границы)
        for k in 0..4usize {
            let i = idx + k;
            let x = i % w;
            let y = i / w;

            // Верхний сосед
            if y > 0 {
                let up = *temp.add((y - 1) * w + x);
                // Используем vsetq_lane для установки значения
                sum = vsetq_lane_f32(vgetq_lane_f32(sum, k as u32) + up, sum, k as u32);
                count = vsetq_lane_f32(vgetq_lane_f32(count, k as u32) + 1.0, count, k as u32);
            }

            // Нижний сосед
            if y + 1 < h {
                let down = *temp.add((y + 1) * w + x);
                sum = vsetq_lane_f32(vgetq_lane_f32(sum, k as u32) + down, sum, k as u32);
                count = vsetq_lane_f32(vgetq_lane_f32(count, k as u32) + 1.0, count, k as u32);
            }

            // Левый сосед
            if x > 0 {
                let left = *temp.add(y * w + (x - 1));
                sum = vsetq_lane_f32(vgetq_lane_f32(sum, k as u32) + left, sum, k as u32);
                count = vsetq_lane_f32(vgetq_lane_f32(count, k as u32) + 1.0, count, k as u32);
            }

            // Правый сосед
            if x + 1 < w {
                let right = *temp.add(y * w + (x + 1));
                sum = vsetq_lane_f32(vgetq_lane_f32(sum, k as u32) + right, sum, k as u32);
                count = vsetq_lane_f32(vgetq_lane_f32(count, k as u32) + 1.0, count, k as u32);
            }
        }

        // Среднее
        let avg = vdivq_f32(sum, count);

        // Новая температура: 0.7 * old + 0.3 * avg
        let blend = vdupq_n_f32(0.7);
        let new_t = vmlaq_f32(vmulq_f32(avg, vdupq_n_f32(0.3)), t, blend);

        // Сохраняем
        vst1q_f32(temp.add(idx), new_t);

        idx += 4;
    }

    // Остаток (scalar)
    while idx < n {
        let i = idx;
        let x = i % w;
        let y = i / w;
        let mut sum = *temp.add(i);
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

        let avg = sum / count;
        *temp.add(i) = *temp.add(i) * 0.7 + avg * 0.3;

        idx += 1;
    }
}

/// NEON-заглушка для не-aarch64 (не вызывается, но нужна для компиляции)
#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
pub unsafe fn thermal_step_neon(
    _mat: *const u8,
    _temp: *mut f32,
    _w: usize,
    _h: usize,
) {
    // Не используется — scalar fallback в world.rs
}

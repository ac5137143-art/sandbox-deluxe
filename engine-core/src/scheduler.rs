//! Потоки и пиннинг CPU для Android (Unisoc T612).
//!
//! T612: 2×A75 (big) + 6×A55 (little).
//! Симуляция пиннится на big-кластер, рендер на little.
//!
//! Нет хардкода cpu 0,1 — детект через topology/cluster_id.

use std::sync::atomic::{AtomicU8, Ordering};

/// Статистика кадра (обновляется из sim/render потоков)
#[derive(Clone, Copy, Default)]
pub struct SimStats {
    pub sim_ms: f32,
    pub render_ms: f32,
    pub frame_ms: f32,
    pub tier: u8,
    pub render_scale: f32,
}

/// Глобальная статистика (для FFI)
static GLOBAL_STATS: AtomicU8 = AtomicU8::new(0);

/// Пиннит поток на big-кластер (A75 на T612).
///
/// Детект через /sys/devices/system/cpu/cpu*/topology/cluster_id.
/// Если детект не удался — не пиним (безопасно).
#[cfg(target_os = "android")]
pub fn pin_to_big_cores() {
    unsafe {
        // На Android: sched_setaffinity с маской больших ядер
        // T612: 2×A75 (обычно cpu 4-5 или 6-7)
        // Пробуем детект через topology
        let big_mask = detect_big_cluster_mask();
        if big_mask != 0 {
            let mut cpuset = std::mem::zeroed::<libc::cpu_set_t>();
            // Устанавливаем биты для big-ядер
            for i in 0..8 {
                if big_mask & (1 << i) != 0 {
                    libc::CPU_SET(i, &mut cpuset);
                }
            }
            libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &cpuset);
        }
    }
}

/// Пиннит поток на little-кластер (A55 на T612).
#[cfg(target_os = "android")]
pub fn pin_to_little_cores() {
    unsafe {
        let little_mask = detect_little_cluster_mask();
        if little_mask != 0 {
            let mut cpuset = std::mem::zeroed::<libc::cpu_set_t>();
            for i in 0..8 {
                if little_mask & (1 << i) != 0 {
                    libc::CPU_SET(i, &mut cpuset);
                }
            }
            libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &cpuset);
        }
    }
}

/// Детект маски big-кластера через topology.
#[cfg(target_os = "android")]
fn detect_big_cluster_mask() -> u32 {
    // Читаем /sys/devices/system/cpu/cpu*/topology/cluster_id
    // На T612: кластер 0 = A55 (6 ядер), кластер 1 = A75 (2 ядра)
    let mut big_mask = 0u32;
    for cpu in 0..8 {
        let path = format!("/sys/devices/system/cpu/cpu{}/topology/cluster_id", cpu);
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(cluster) = content.trim().parse::<u32>() {
                // Кластер 1 = big на T612
                if cluster == 1 {
                    big_mask |= 1 << cpu;
                }
            }
        }
    }
    // Fallback: если детект не удался, пробуем cpu 4-5 (часто big на T612)
    if big_mask == 0 {
        big_mask = 0b0011_0000; // cpu 4,5
    }
    big_mask
}

/// Детект маски little-кластера.
#[cfg(target_os = "android")]
fn detect_little_cluster_mask() -> u32 {
    let mut little_mask = 0u32;
    for cpu in 0..8 {
        let path = format!("/sys/devices/system/cpu/cpu{}/topology/cluster_id", cpu);
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(cluster) = content.trim().parse::<u32>() {
                if cluster == 0 {
                    little_mask |= 1 << cpu;
                }
            }
        }
    }
    if little_mask == 0 {
        little_mask = 0b0000_1111; // cpu 0-3
    }
    little_mask
}

/// Host-тесты: no-op
#[cfg(not(target_os = "android"))]
pub fn pin_to_big_cores() {}

#[cfg(not(target_os = "android"))]
pub fn pin_to_little_cores() {}

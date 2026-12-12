//! Sandbox Deluxe engine-core
//!
//! Высокопроизводительный 2D sandbox-движок для Android (Unisoc T612 / Mali-G57 MP1).
//! Симуляция клеток + GLES3 рендер, разделённые на отдельные потоки.
//!
//! Архитектура:
//! - sim-thread: фикс-тик симуляции, NEON-оптимизация, пин на big-кластер
//! - render-thread: EGL/GLES3 fullscreen pass, data-texture upload
//! - SPSC ring buffer: lock-free комманды ввода
//!
//! Ассеты: только CC0/CC-BY (см. assets/LICENSES.md)

pub mod ffi;
pub mod world;
pub mod scheduler;
pub mod ring;
pub mod sim;
pub mod render;

// Версия для FFI
pub const ENGINE_VERSION: &str = "0.2.0";

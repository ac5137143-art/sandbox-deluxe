//! Sandbox Deluxe engine-core
//!
//! Высокопроизводительный 2D sandbox-движок для Android (Unisoc T612 / Mali-G57 MP1).
//! Симуляция клеток + GLES3 рендер, разделённые на отдельные потоки.
//!
//! Архитектура:
//! - sim-thread: фикс-тик симуляции, NEON-оптимизация, пин на big-кластер
//! - render-thread: EGL/GLES3 fullscreen pass, data-texture upload
//! - SPSC ring buffer: lock-free команды ввода

pub mod ffi;
pub mod ring;
pub mod render;
pub mod scheduler;
pub mod sim;
pub mod world;

/// Версия движка; должна совпадать с versionName в app/build.gradle.kts.
pub const ENGINE_VERSION: &str = "0.3.0";

/// Версия в виде C-строки для JNI (логируется один раз при старте).
pub const ENGINE_VERSION_CSTR: &str = "0.3.0\0";

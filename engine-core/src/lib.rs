//! Sandbox Deluxe engine-core
//!
//! 2D sandbox-движок для Android (Unisoc T612 / Mali-G57 MP1).
//! Симуляция клеток + GLES3 рендер, разделённые на потоки.

pub mod ffi;
pub mod ring;
pub mod render;
pub mod scheduler;
pub mod sim;
pub mod world;

/// Версия движка; должна совпадать с versionName в app/build.gradle.kts
/// (проверяется в CI скриптом-валидатором).
pub const ENGINE_VERSION: &str = "0.3.1";

/// Версия в виде C-строки для JNI (логируется один раз при старте).
pub const ENGINE_VERSION_CSTR: &str = "0.3.1\0";

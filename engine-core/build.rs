fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    // NEON доступен по умолчанию на aarch64
    if target.starts_with("aarch64") || target_arch == "aarch64" {
        println!("cargo:rustc-cfg=neon");
        println!("cargo:rustc-env=HAS_NEON=1");
    } else {
        println!("cargo:rustc-env=HAS_NEON=0");
    }

    // Для host-тестов (x86_64) scalar-путь
    if target.starts_with("x86_64") || target.starts_with("aarch64") {
        // NEON-тесты возможны только на aarch64
    }

    // Кэш оптимизация
    println!("cargo:rerun-if-changed=build.rs");
}

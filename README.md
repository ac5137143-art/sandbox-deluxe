# Sandbox Deluxe v2

2D падающая песочница с физикой частиц и реакциями. Высокопроизводительный движок на Rust + GLES3, оптимизированный для Unisoc T612 (Mali-G57 MP1).

## Характеристики

- **Симуляция**: Rust (SoA, адаптивная сетка 320×180 – 1024×576, NEON-оптимизация)
- **Рендер**: GLES3 fullscreen pipeline, ≤6 draw calls за кадр
- **UI**: Kotlin + Jetpack Compose (вне горячего пути)
- **Цель**: 60 FPS sustained на Realme Note 50
- **Ассеты**: только CC0/CC-BY (Kenney, ambientCG, Poly Haven)

## Архитектура

```
sandbox-deluxe/
├── engine-core/          # Rust cdylib — симуляция + рендер
│   ├── src/
│   │   ├── ffi.rs        # C-API для JNI
│   │   ├── world.rs      # SoA World, 14 материалов
│   │   ├── scheduler.rs  # CPU pinning (big/little кластер)
│   │   ├── ring.rs       # SPSC lock-free ring buffer
│   │   ├── sim/          # NEON, motion, reactions
│   │   └── render/       # GLES3 fullscreen pipeline
│   └── Cargo.toml
├── app/                  # Kotlin-хост (Compose UI)
│   ├── src/main/
│   │   ├── cpp/          # JNI bridge (EngineBridge.cpp)
│   │   └── kotlin/       # MainActivity, EngineView
│   └── build.gradle.kts
├── assets/               # CC0/CC-BY ассеты
├── docs/                 # GAME_V2_SPEC.md
└── .github/workflows/    # CI: cargo test + gradle build
```

## Сборка

### Разработка (host)
```bash
cd engine-core && cargo test
cargo ndk -t aarch64-linux-android -o ../app/src/main/jniLibs build --release
cd ../app && gradle assembleDebug
```

### CI (GitHub Actions)
Автоматически: `cargo test` → `cargo ndk` → `gradle assembleDebug` → APK artifact.

## Материалы (14)

Песок, вода, лава, огонь, пар, дым, кислота, металл, камень, дерево, лёд, масло, стена, ластик.

Реакции: лава+вода→камень+пар, лава+лёд→вода, кислота растворяет камень/металл, огонь поджигает дерево/масло и т.д.

## Лицензия

MIT (код). Ассеты — CC0/CC-BY (см. `assets/LICENSES.md`).

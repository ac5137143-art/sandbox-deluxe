# Sandbox Deluxe v2

2D падающая песочница с физикой частиц, реакциями и текстурированной картинкой. Движок на Rust + GLES3, оптимизированный под Unisoc T612 (Mali-G57 MP1, Realme Note 50).

## Что внутри

- **Симуляция** (Rust): SoA-массивы, адаптивная сетка 320×180 – 1024×576 (жёсткого лимита 10k нет), 14 материалов, реакции, NEON thermal pass, SPSC lock-free ring buffer для ввода.
- **Рендер** (GLES3): один fullscreen-треугольник на мир, нормали из гладкого поля плотности, текстурированная поверхность с тайлингом, вода (рефракция-искажение, каустика, френель, пена), карта света от огня/лавы в 1/4 разрешения, two-level bloom, ACES tonemap, edge-aware апскейл с шарпом.
- **UI** (Kotlin + Compose): панель материалов и инструментов — вне горячего пути.

## Архитектура

```
sandbox-deluxe/
├── engine-core/                 # Rust cdylib: симуляция + рендер
│   ├── shaders/                 # GLSL ES 3.0 (9 шейдеров)
│   │   ├── world.vert/.frag     # поверхность, вода, нормали, thermal
│   │   ├── light.frag           # карта света 1/4 res (bleed огня/лавы)
│   │   ├── particles.vert/.frag # instanced частицы, soft circle
│   │   ├── bloom_down/up.frag   # two-level bloom
│   │   ├── upscale.frag         # edge-aware + CAS-подобный шарп
│   │   └── tonemap.frag         # ACES + виньетка
│   ├── src/
│   │   ├── ffi.rs               # C-API для JNI
│   │   ├── world.rs             # SoA World, 14 материалов
│   │   ├── scheduler.rs         # пиннинг на big/little кластер
│   │   ├── ring.rs              # SPSC lock-free ring buffer
│   │   ├── sim/                 # motion, reactions, neon
│   │   └── render/              # gles.rs, shaders.rs, gl_loader.rs
│   ├── tests/                   # host-тесты (cargo test, без GPU)
│   └── Cargo.toml
├── app/                         # Kotlin-хост
│   ├── src/main/cpp/            # EngineBridge.cpp (JNI)
│   ├── src/main/kotlin/         # MainActivity, EngineView
│   └── build.gradle.kts
├── assets/LICENSES.md           # CC0/CC-BY атрибуция
└── docs/
    ├── GAME_V2_SPEC.md          # спека игры и движка
    └── RENDER_PIPELINE.md       # проходы, бюджет пикселей, вывода Unity и DLSS 4
```

## Рендер: бюджет в цифрах

При 720×1600 и `render_scale = 0.80` за кадр шейдится ≈ 2.88 M пикселей (`RenderTargets::shaded_pixels`), дорогой world-шейдер — на 64% площади экрана. Проходы, разрешения и лимиты на fetch/px — в [docs/RENDER_PIPELINE.md](docs/RENDER_PIPELINE.md).

Правила для Mali-G57: `mediump`, без циклов и зависящих от данных ветвлений в хот-пути, ≤6 texture fetch на пиксель мира, никакого `discard`.

## Сборка

```bash
# host-тесты (симуляция + логика рендера, без GPU)
cd engine-core && cargo test

# Android .so (только arm64-v8a — T612 это ARMv8.2-A)
cargo ndk -t aarch64-linux-android -o ../app/src/main/jniLibs build --release

# APK
cd ../app && gradle assembleDebug
```

CI (`.github/workflows/build.yml`): `cargo test` → `cargo ndk` → `gradle assembleDebug` → APK artifact.

## Материалы (14)

Пустота, песок, вода, лава, огонь, пар, дым, кислота, металл, камень, дерево, лёд, масло, стена.

Реакции: лава+вода → камень+пар, лава+лёд → вода, кислота растворяет камень/металл, огонь поджигает дерево/масло, огонь+лёд → вода.

## Лицензия

MIT (код). Ассеты — CC0/CC-BY, см. `assets/LICENSES.md`.

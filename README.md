# Sandbox Deluxe v2

**Версия: 0.3.0** (versionCode 3)

2D падающая песочница с физикой частиц, реакциями и текстурированной картинкой. Движок на Rust + GLES3, оптимизированный под Unisoc T612 (Mali-G57 MP1, Realme Note 50).

## Что внутри

- **Симуляция** (Rust): SoA-массивы, адаптивная сетка 320×180 – 1024×576 (жёсткого лимита 10k нет), 14 материалов, реакции, NEON thermal pass, SPSC lock-free ring buffer для ввода.
- **Рендер** (GLES3): fullscreen-треугольник на мир, нормали из гладкого поля плотности, текстурированная поверхность с тайлингом, вода (рефракция-искажение, каустика, френель, пена), карта света от огня/лавы в 1/4 разрешения, two-level bloom, ACES tonemap, edge-aware апскейл с шарпом.
- **UI** (Kotlin + Compose): панель материалов — вне горячего пути.

## Как получить APK

```bash
# локально (нужны JDK 17, Android SDK+NDK, rustup, cargo-ndk)
./scripts/build_apk.sh            # debug
./scripts/build_apk.sh release    # release (minify + shrink)

# без Rust-части, только проверка APK-пайплайна
SKIP_NATIVE=1 ./scripts/build_apk.sh
```

Скрипт делает всё по порядку: проверка тулчейна → `cargo test` → `cargo ndk -t arm64-v8a` → `gradle assembleDebug` → печатает путь к APK и команду установки.

**CI**: при push в `feat/custom-engine-v2` workflow `.github/workflows/build.yml` собирает APK и выкладывает артефактами `SandboxDeluxe-debug` и `SandboxDeluxe-release-unsigned` (Actions → последний run → Artifacts).

```bash
adb install -r app/build/outputs/apk/debug/app-debug.apk
adb shell monkey -p dev.sandbox.debug 1
adb logcat -s EngineView
```

## Устройство и API

Снято с устройства (Mali-G57, Realme Note 50): **Vulkan 1.3.278** (`apiVersion 4206870`), subgroup **16**, max compute workgroup **512**, push constants **256 B**, max image 2D **16384**, compute поддерживается.

Решения по этому дампу (подробно — [docs/DEVICE_CAPS.md](docs/DEVICE_CAPS.md)):

- **Рабочий путь — GLES 3.0/3.1 и фрагментные проходы.** Профиль нагрузки — fill rate (1 шейдерный кластер), а не CPU-overhead от тысяч draw call'ов; драйвер GLES на Mali зрелый, и код уже есть.
- **Vulkan 1.3 — опциональный путь**, а не основной: ручной FFI без крейтов — большой объём unsafe-кода, поэтому переход только под измеренный выигрыш.
- **Compute — только для регулярных stencil-задач:** thermal diffusion (сравнить с NEON на A75), возможно частицы. Light bleed уже дёшев как фрагментный проход в 1/4 разрешения.
- **Бюджеты зафиксированы в коде** ([`src/render/caps.rs`](engine-core/src/render/caps.rs)): воркгруппа кратна subgroup (старт 64 нити), push constants ≤ 256 B, изображения ≤ 16384.
- Чего Vulkan 1.3 **не** даёт: тензорных блоков, optical flow, RT-блоков, mesh-шейдеров и дополнительного fill rate. DLSS-подобные технологии на этом железе принципиально недоступны.

## Архитектура

```
sandbox-deluxe/
├── engine-core/                 # Rust cdylib: симуляция + рендер
│   ├── shaders/                 # GLSL ES 3.0 (9 шейдеров)
│   ├── src/
│   │   ├── ffi.rs               # C-API: create/step/render/input/stats/version
│   │   ├── world.rs             # SoA World, 14 материалов
│   │   ├── scheduler.rs         # пиннинг на big/little кластер
│   │   ├── ring.rs              # SPSC lock-free ring buffer
│   │   ├── sim/                 # motion, reactions, neon
│   │   └── render/              # gles.rs, shaders.rs, gl_loader.rs, caps.rs
│   ├── tests/                   # world_sim, render_pipeline, device_caps
│   └── Cargo.toml               # 0.3.0
├── app/                         # Kotlin-хост
│   ├── src/main/cpp/            # EngineBridge.cpp (JNI)
│   ├── src/main/kotlin/         # MainActivity, EngineView
│   ├── src/main/res/            # строки, тема, векторная иконка
│   └── build.gradle.kts         # 0.3.0 / versionCode 3
├── scripts/build_apk.sh         # единая точка сборки APK
├── assets/LICENSES.md           # CC0/CC-BY атрибуция
└── docs/
    ├── GAME_V2_SPEC.md
    ├── RENDER_PIPELINE.md
    └── DEVICE_CAPS.md
```

## Рендер: бюджет в цифрах

При 720×1600 и `render_scale = 0.80` за кадр шейдится ≈ 2.88 M пикселей (`RenderTargets::shaded_pixels`), дорогой world-шейдер — на 64% площади экрана. Проходы и лимиты на fetch/px — в [docs/RENDER_PIPELINE.md](docs/RENDER_PIPELINE.md).

Правила для Mali-G57: `mediump`, без циклов и зависящих от данных ветвлений в хот-пути, ≤6 texture fetch на пиксель мира, никакого `discard`.

## Сборка по шагам

```bash
cd engine-core && cargo test                                  # host-тесты
cargo ndk -t arm64-v8a -o app/src/main/jniLibs build --release # .so
./scripts/build_apk.sh                                        # APK
```

## Материалы (14)

Пустота, песок, вода, лава, огонь, пар, дым, кислота, металл, камень, дерево, лёд, масло, стена.

Реакции: лава+вода → камень+пар, лава+лёд → вода, кислота растворяет камень/металл, огонь поджигает дерево/масло, огонь+лёд → вода.

## Лицензия

MIT (код). Ассеты — CC0/CC-BY, см. `assets/LICENSES.md`.

# Sandbox Deluxe v2 — игра, а не технодемка

> Переработанная спека вместо старого `feat/custom-engine` v1.
> Ветка: `feat/custom-engine-v2` (репозиторий `sandbox-deluxe`)
> Версия: 2.1 — добавлена конкретная структура файлов, build-команды, код-скелеты, CI/CD.

---

## 0. Что было сломано в v1 (не повторять)

| Ошибка v1 | Почему это баг | Как в v2 |
|---|---|---|
| Сетка 10 000 клеток (100×100) + «топ-текстуры» | 100×100 на экране 720×1600 = клетка ~7–16 px: чистые квадраты-пиксели, текстуру показать физически негде | Симуляция и рендер **развязаны**: сетка ≠ разрешение экрана; поверхность восстанавливается шейдером (§3) |
| Цель `armv7-linux-androideabi` | Unisoc T612 — ARMv8.2-A, 64-бит. Play требует 64-бит | Только `aarch64-linux-android` |
| `compile_error!` без NEON | Ломает desktop-тесты и эмуляторы | NEON — опциональная оптимизация хот-пассов; scalar-путь есть для host |
| `opt-level = "z"` (размер) | Для скорости нужен `opt-level = 3`; размер лечится LTO/strip | `opt-level=3, lto=fat` на релизе, strip отдельно |
| Пиннинг `cpu 0,1` в лоб | На Android big-ядра не обязаны быть 0,1 | Детект кластера по `topology/cluster_id` + `scaling_max_freq`, пин только если уверенно |
| Чтение `/sys/class/thermal`, `/sys/.../cpufreq` | На пользовательской сборке SELinux это запрещает | Android Thermal API (`PowerManager.getThermalHeadroom()`) + тайминги кадров |
| Цикл `step→render→sleep(16.67ms)` | Игнорирует vsync; на 90-Гц экране лишний джиттер | `Choreographer`/vsync-колбэк Android, фикс-тик симуляции внутри кадра |
| «APK < 5 MB» + «топ-ассеты» | Противоречие: нормальная текстура не влезает | Бюджет: `.so` < 2 MB, APK < 12 MB с атласом (§5) |
| Хардкод 10 квадратных материалов | Нет игровых целей, нет визуального разнообразия | 14 материалов с detail-текстурами, режимы испытаний, сок (§1) |

---

## 1. Игра

**Sandbox Deluxe** — 2D падающая песочница с физикой частиц и реакциями, но выглядит как polished 2D-игра (уровень картинки Kenney/Unity-2D), а не как квадраты на экране.

### Режимы
1. **Песочница** — свободное рисование материалами, кисти (точка/линия/круг, размер), инструменты: ластик, нагрев/охлаждение, клон, гравитация (4 направления), пауза/шаг, очистить, скриншот.
2. **Испытания (15–20 сценариев)** — выигрышное условие по состоянию мира: «потуши пожар», «построй плотину и не дай воде уйти», «расплавь лёд лавой под потолком», «спаси растение кислотой» и т.д. Оценка — по % целевых клеток/состоянию счётчиков в каждый N тиков. Это превращает демку в игру.
3. **Эксперименты** — готовые сцены одним тапом (вулкан, пляж, лаборатория).

### Материалы (14, не 10 квадратов)
Пустота, песок, вода, лава, огонь, пар, дым, кислота, металл, камень, дерево, лёд, масло, стена. У каждой: плотность, вязкость/дисперсия, теплопроводность, горючесть, своя detail-текстура и палитра. Реакции: лава+вода→камень+пар, лава+лёд→вода, кислота растворяет камень/металл, огонь поджигает дерево/масло, масло+вода несмешиваемы и т.д.

### Сок (juice)
- Частицы эффектов — мягкие круглые спрайты из атласа (искры, дым, брызги), один instanced draw call.
- Свет от огня/лавы — low-res карта света (см. §4), вода бликует, металл_specular.
- Синтезированный звук через `SoundPool`/Oboe: шум песка/воды по темпу, шипение пара, треск огня; CC0-сэмплы Kenney как база.
- Вибрация на крупных реакциях, микро-тряска при взрыве/кислоте.
- Сохранение мира: компактный RLE (материал+температура) в файл, шаринг скриншотом.

---

## 2. Железо (подтверждено)

Realme Note 50: Unisoc T612 (T7225) — **2× Cortex-A75 @1.8 GHz + 6× Cortex-A55**, Mali-G57 MP1 (1 шейдерный кластер, ~39 GFLOPS FP32) @650 MHz, 4 GB LPDDR4X, экран 720×1600. Это tile-based GPU: главный враг — overdraw и смена состояния, а не число треугольников.

---

## 3. Ключевая идея: симуляция ≠ пиксели

Количество клеток **не ограничено 10 000**. Сетка симуляции подбирается адаптивно:

| tier | сетка | клеток | для чего |
|---|---|---|---|
| Performance | 320×180 | ~57.6k | слабые устройства / максимальный FPS |
| Balanced | 480×270 | ~129.6k | основной режим на Realme Note 50 |
| High | 640×360 | ~230.4k | мощные устройства |
| Ultra | 1024×576 | ~589.8k | флагманы, скриншоты, реплеи |

CPU (Rust, фикс-тик 60 Гц)                    GPU (GLES 3.0/3.1, fullscreen pass)
─────────────────────────                     ────────────────────────────────────
Сетка клеток: адаптивный размер               Фрагментный шейдер восстанавливает
Data-texture RGBA8:                           «непрерывную» поверхность:
  R=materialId G=temp H=life I=flags          • нормаль по градиенту плотности (Sobel по data-текстуре)
                                              • detail-текстура материала в мировых UV (тайлинг, не растягивается)
                                              • мягкое смешение материалов на границах (smoothstep по градиенту)
                                              • свет: направленный + карта свечения огня/лавы + блик воды/металла
Адаптивно: sim > 6 мс устойчиво → шаг ниже

Итог: клетка симуляции — не видимый квадрат, а сэмпл поля. Экран всегда 720×1600 (×scale), картинка гладкая, текстуры настоящие, а CPU-цена — по сетке, не по экрану.

### Примерный фрагментный шейдер (каркас, не финал)
```glsl
vec4 cell  = texture(dataTex, uv);
vec4 right = texture(dataTex, uv + vec2(texelX,0));
vec4 up    = texture(dataTex, uv + vec2(0,texelY));
float grad = length(vec2(right.a - cell.a, up.a - cell.a));
vec3 nrm   = normalize(vec3(-(right.a-cell.a), -(up.a-cell.a), 0.35));
vec2 uvWorld = (gl_FragCoord.xy * viewScale + viewOffset) * detailScale;
vec4 detail  = texture(detailAtlas, uvWorld + cellIdOffset);
float edge   = smoothstep(0.0, 0.6, grad);
vec3 base    = mix(flatColor(cell), detail.rgb, 0.85);
vec3 col     = base * (0.35 + 0.65 * max(dot(nrm, lightDir), 0.0));
col += texture(lightTex, uv).rgb;
if (thermalMode) col = palette(cell.g); // та же текстура, другая палитра — 0 доп. проходов
```

### Бюджет draw calls (урок топовых движков)
≤ 6 за кадр: мир (1) + частицы (1 instanced) + фон-параллакс (2) + вода/блики поверх (в том же шейдере) + UI (Compose, отдельный слой Android — не в горячем пути GPU-игры).

---

## 4. Как делают топовые 2D-движки (и что берём)

| Движок | Приём | Что заимствуем |
|---|---|---|---|
| Godot 4 (Compatibility) | 2D-батчинг: соседние спрайты с одной текстурой/материалом = 1 draw call | Один атлас, один материал на класс объектов, минимум смен биндов/текстур в кадре |
| Defold | Атласы + профили текстур: ASTC/BasisU, mipmaps по назначению | Оффлайн-пайплайн текстур (§5), проверка расширения ASTC в рантайме, fallback ETC2 |
| Unity URP 2D | Sprite Atlas, 2D Lights (SDF/normal maps) | Нормали из градиента поля + low-res карта света вместо динамических источников на каждую клетку |
| Android (офиц. гайд) | Атласы + ASTC как основной формат, ETC2 fallback | ASTC 6×6 для героев, запрет прозрачных полноэкранных слоёв сверх 1–2 |

**Почему не берём готовый движок целиком:** Bevy/wgpu и Unity дают Vulkan-оверход холодного старта и размер на Mali-G57 MP1; Godot/Defold — отличные варианты, но симуляция клеток всё равно пишется своя, а рантайм-интеграция в существующий Kotlin-проект дороже тонкого GLES3-рендера. Берём их *приёмы*, не рантайм.

---

## 5. Ассеты: только легальные и качественные

Правило: **CC0 или CC-BY с атрибуцией в `assets/LICENSES.md`**; никаких «нашёл на форуме» и лицензионно-мутных паков.

| Что | Источник (CC0) | Формат в игре |
|---|---|---|
| UI-иконки, кнопки | Kenney.nl (CC0) | Атлас 2048², ASTC 4×4/6×6, mipmaps on |
| Detail-текстуры: песок, камень, металл, дерево, лёд | ambientCG / Poly Haven (CC0), бесшовно тайлящиеся тайлы 256–512 | Один detail-атлас, repeat-wrap, mipmaps on, ASTC 6×6 |
| Фоны-иллюстрации (параллакс) | Kenney Backgrounds (CC0) + доработки | 2–3 слоя 1080p, ASTC 6×6 |
| Частицы (мягкий круг, искры, дым) | Kenney Particle Pack (CC0), процедурный soft-circle fallback | Атлас частиц, premultiplied alpha |
| Шрифт | Inter / Noto Sans (OFL) | Латиница + кириллица |
| Звук | Kenney Audio (CC0) | Ogg Vorbis, моно, ≤ 48 kbps для петель шума |

Пайплайн (скрипт в `tools/textures/`, astcenc offline):
```
master PNG (sRGB) -> astcenc -cl 6x6 (герои) / 8x8 (фон) -> .ktx/.astc в атлас
runtime: GL_KHR_texture_compression_astc_ldr? -> ASTC : ETC2 : RGBA8 fallback
```
Бюджет памяти текстур: ≤ 48 MB в RAM (атласы), мир-data-texture ≤ 1 MB.

---

## 6. Структура файлов (конкретная)

```
sandbox-deluxe/
├── engine-core/                          # Rust cdylib — симуляция + рендер
│   ├── Cargo.toml
│   ├── build.rs                          # NEON check, aarch64 target
│   └── src/
│       ├── lib.rs                        # pub extern "C" fns
│       ├── ffi.rs                        # C-API: engine_create/destroy/step/render/input/stats
│       ├── world.rs                      # World: SoA, адаптивный размер, 14 материалов
│       ├── scheduler.rs                  # pin_to_big_cores(), spawn_sim/render threads
│       ├── sim/
│       │   ├── mod.rs
│       │   ├── neon.rs                   # NEON thermal pass (опционально)
│       │   ├── motion.rs                 # branchless motion: move_mask + density_lut
│       │   └── reactions.rs              # jump table 16×16 → u16
│       ├── render/
│       │   ├── mod.rs
│       │   └── gles.rs                   # GLES3 fullscreen pipeline, data-texture upload
│       └── ring.rs                       # SPSC lock-free ring buffer (64-byte aligned)
├── app/                                  # Kotlin-хост (минимальный, не горячий путь)
│   ├── build.gradle.kts
│   ├── proguard-rules.pro
│   └── src/main/
│       ├── AndroidManifest.xml
│       ├── cpp/
│       │   └── EngineBridge.cpp          # JNI glue: surface, step, render, input
│       └── kotlin/dev/sandbox/
│           ├── MainActivity.kt           # Compose UI: материалы, тулы, испытания
│           └── EngineView.kt             # SurfaceView + Choreographer
├── assets/
│   ├── LICENSES.md                       # CC0/CC-BY атрибуция
│   ├── textures/                         # master PNG → astcenc → .astc
│   ├── audio/                            # Ogg Vorbis CC0
│   └── fonts/                            # Inter/Noto Sans OFL
├── tools/
│   └── textures/
│       └── build_atlas.sh                # astcenc pipeline
├── docs/
│   └── GAME_V2_SPEC.md                   # этот файл
├── .github/workflows/
│   └── build.yml                         # CI: cargo test + gradle build + APK
├── .gitignore
├── LICENSE
├── README.md                             # обновлённый для v2
└── settings.gradle.kts
```

---

## 7. Build-команды

### Разработка (host)
```bash
# Rust симуляция + тесты
cd engine-core
cargo test

# Сборка Android .so
cargo ndk -t aarch64-linux-android -o ../app/src/main/jniLibs build --release

# APK
cd ../app && gradle assembleDebug
```

### CI (GitHub Actions)
```yaml
# .github/workflows/build.yml
name: Build
on: [push, pull_request]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: android-actions/setup-android@v3
      - uses: nttld/setup-ndk@v1
        with: { ndk-version: r26c }
      - run: cd engine-core && cargo test
      - run: cargo ndk -t aarch64-linux-android -o app/src/main/jniLibs build --release
      - run: cd app && gradle assembleDebug
      - uses: actions/upload-artifact@v4
        with: { name: SandboxDeluxe.apk, path: app/build/outputs/apk/debug/*.apk }
```

### Текстуры (один раз перед релизом)
```bash
cd tools/textures
./build_atlas.sh  # astcenc -cl 6x6 → .astc в assets/textures/
```

---

## 8. Код-скелеты (ключевые файлы)

### `engine-core/Cargo.toml`
```toml
[package]
name = "engine-core"
version = "0.2.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

### `engine-core/build.rs`
```rust
fn main() {
    let target = std::env::var("TARGET").unwrap();
    if target.starts_with("aarch64") {
        println!("cargo:rustc-cfg=neon");
        // NEON available on aarch64 by default
    }
    // For host tests (x86_64), scalar path is used
}
```

### `engine-core/src/world.rs`
```rust
#[repr(C, align(64))]
pub struct World {
    pub width: usize,
    pub height: usize,
    pub mat: Vec<u8>,      // materialId per cell
    pub temp: Vec<f32>,    // temperature per cell
    pub life: Vec<u16>,    // remaining life (fire, steam)
    pub flags: Vec<u8>,    // bitfield: active, dirty, etc.
    // ... SoA arrays, no Box/Arc/Mutex
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        Self {
            width, height,
            mat: vec![0; n],
            temp: vec![20.0; n],
            life: vec![0; n],
            flags: vec![0; n],
        }
    }

    pub fn step(&mut self) {
        self.apply_reactions();
        self.apply_motion();
        self.apply_thermal();
    }
}
```

### `engine-core/src/ffi.rs`
```rust
#[no_mangle]
pub extern "C" fn engine_create(width: usize, height: usize) -> *mut World {
    Box::into_raw(Box::new(World::new(width, height)))
}

#[no_mangle]
pub extern "C" fn engine_step(world: *mut World) {
    unsafe { (*world).step(); }
}

#[no_mangle]
pub extern "C" fn engine_destroy(world: *mut World) {
    unsafe { drop(Box::from_raw(world)); }
}
```

### `app/src/main/kotlin/dev/sandbox/EngineView.kt`
```kotlin
class EngineView(context: Context) : SurfaceView(context) {
    init {
        holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(h: SurfaceHolder) {
                // nativeCreate(h.surface)
            }
            override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, ht: Int) {
                // nativeResize(w, ht)
            }
            override fun surfaceDestroyed(h: SurfaceHolder) {
                // nativeDestroy()
            }
        })
    }

    private val choreographer = Choreographer.getInstance()
    private val frameCallback = Choreographer.FrameCallback { frameTimeNanos ->
        // nativeStep()
        // nativeRender()
        choreographer.postFrameCallback(this)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        choreographer.postFrameCallback(frameCallback)
    }
}
```

---

## 9. Милстоуны (каждый — рабочий и коммитимый артефакт)

- **M1. Sim-core:** Rust, адаптивные сетки (нехардкод 100×100), SoA, 14 материалов, реакции, host-тесты на детерминированных сценах (песок осыпается, вода+лава→камень). Без UI.
- **M2. Рендер:** GLES3 fullscreen-surface шейдер из §3 + detail-атлас (1 набор CC0 текстур) + частицы; скриншот-гейт: нет видимых квадратов клеток при зуме 100%.
- **M3. Android:** Kotlin-хост, JNI, касания (мультитач-кисти), Compose-панель материалов, vsync-цикл.
- **M4. Игра:** испытания, сохранения RLE, звук, сок, фоны-параллакс.
- **M5. Перф:** адаптивная сетка/разрешение (renderScale 0.7–1.0), thermal-адаптация, финальный бенч 10 мин.

---

## 10. Definition of Done (реалистично для этого железа)

- Balanced-tier: p95 кадра ≤ 16.7 мс на протяжении 10 мин непрерывной игры при комнатной температуре; при перегреве адаптация снижает tier/renderScale **раньше**, чем FPS падает ниже 55 — деградация качества, не зависание.
- Скриншот-гейт M2 проходит: поверхность читается как текстура материала, а не как сетка квадратов.
- 0 крашей на `monkey -p com.sandbox.deluxe 10000`; 0 ANR.
- `logcat` раз в 60 кадров: `sim=..ms render=..ms frame=..ms tier=balanced renderScale=0.85 headroom=0.x`.
- APK ≤ 12 MB, `.so` ≤ 2 MB (strip после LTO).
- Нет жёсткого лимита клеток: сетка настраивается через конфиг и подбирается адаптивно.

---

## 11. Промт агенту (сокращённая рабочая версия)

> Ты — engine/game программист (Rust, GLES 3.0/3.1, Android NDK). Цель: Sandbox Deluxe v2 по этому файлу `docs/GAME_V2_SPEC.md` в репозитории `sandbox-deluxe`, ветка `feat/custom-engine-v2`. Иди строго по милстоунам M1→M5, каждый коммит — собирающийся (`cargo test` для M1, сборка APK с M3). Не работай по удалённому v1: никаких 10k хардкода, armv7, `/sys`-чтений, `sleep`-цикла, пиксельных клеток. Ассеты — только CC0/CC-BY из таблицы §5 с записью в `assets/LICENSES.md`. В M2 сначала покажи скриншот, что частей-квадратов нет. Перед любым изменением публичности/удалением в GitHub — стоп и вопрос пользователю.

---

## Источники
- Godot: GPU optimization / 2D batching — https://docs.godotengine.org/en/stable/tutorials/performance/gpu_optimization.html
- Defold: texture profiles / ASTC — https://defold.com/manuals/texture-profiles/
- Android Developers: текстуры, атласы, ASTC/ETC2 — https://developer.android.com/games/optimize/textures
- Unisoc T612: 2×A75 + 6×A55, Mali-G57 MP1 — https://www.notebookcheck.net/Unisoc-T7225-T612-Processor-Benchmarks-and-Specs.616662.0.html

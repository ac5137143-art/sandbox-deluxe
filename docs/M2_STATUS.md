# Статус M2 (рендер): что сделано и где отклонение от спеки

## Что реализовано сейчас (M2a)

- **EGL 3 + GLES3** в `app/src/main/cpp/EngineBridge.cpp`: display/context/window
  surface поднимаются из `ANativeWindow` при `surfaceCreated`.
- **Рендер мира**: один fullscreen-треугольник (`gl_VertexID`, без VBO),
  текстура `GL_R8UI` с `materialId` (480×270 = 129.6к байт на кадр),
  палитра материалов фрагментным шейдером.
- **Сцена-затравка** `engine_seed_demo()` в Rust: пол, песчаный холм, вода,
  лава, лёд, масло, камень — чтобы после запуска было что видно.
- **Касания**: Kotlin мапит пиксели в клетки по letterbox-формуле, той же,
  что и рендер; иначе кисть рисовала бы мимо пальца.
- **Сетка симуляции ≠ экран**: 480×270 в движок, 720×1600 только для вьюпорта.

## Отклонение от спеки (осознанное)

`docs/RENDER_PIPELINE.md` и `docs/GAME_V2_SPEC.md` описывают рендер внутри Rust
(`engine-core/src/render/gles.rs`, `gl_loader.rs`, шейдеры `engine-core/shaders/`).

Фактически на M2a **GL-вызовы живут в C++ мосте**, потому что:

- EGL из Rust без внешних крейтов — сотни строк ручного unsafe FFI, и ошибки в
  нём ловятся только прогоном на устройстве;
- в C++ те же вызовы доступны из NDK-заголовков и линкуются двумя строками CMake
  (`EGL`, `GLESv3`).

Rust при этом остаётся владельцем симуляции и отдаёт данные через
`engine_grid_ptr()` / `engine_grid_dims()`.

**Как это убрать позже:** когда EGL-обвязка в Rust появится (или появится
разрешённая зависимость), рендер переезжает в `engine-core/src/render/`, а мост
остаётся тонким JNI-слоем. Данные для шейдеров (props LUT, detail-атлас, свет)
уже описаны в `RENDER_PIPELINE.md` — переносить надо только GL-обвязку.

## Что пока НЕ сделано (M2b)

- detail-атлас и текстурированная поверхность (сейчас — плоская палитра);
- нормали из поля плотности, вода (каустика/френель/пена);
- карта света 1/4 разрешения и bloom;
- ACES-тонмаппинг и edge-aware апскейл (`render_scale < 1`);
- сглаживание: соседние материалы рисуются без переходов (клетки видны).

## Как проверить

```bash
adb install -r SandboxDeluxe.apk
adb logcat -s EngineView engine-bridge
```

Ожидаемые строки:

```
EngineView: engine-core 0.3.1 created: grid=480x270 surface=720x1600 abis=arm64-v8a
engine-bridge: EGL 1.4
engine-bridge: GL_VERSION=OpenGL ES 3.2 ... GL_RENDERER=Mali-G57
engine-bridge: renderer ready: grid=480x270
```

Если вместо этого `EGL/GLES3 не поднялся` — смотреть `engine-bridge` в logcat:
там будут коды ошибок EGL и лог компиляции шейдеров.

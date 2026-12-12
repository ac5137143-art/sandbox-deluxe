# Caps устройства: Realme Note 50 (Mali-G57) — что из них следует

> Источник данных — вывод с устройства, предоставленный пользователем.
> Всё, что помечено «вывод» — моя интерпретация, а не цитата из источника.

## 1. Снятые значения

| Параметр | Значение |
|---|---|
| GPU | ARM Mali-G57 |
| Vulkan API | 1.3.278 (`apiVersion: 4206870`) |
| Driver Version | 205524992 |
| Subgroup Size | 16 |
| Max Compute Workgroup (invocations) | 512 |
| Max Push Constants | 256 байт |
| Max Image Dimension 2D | 16384 |
| Compute queues | поддерживаются |

Расшифровка `apiVersion`: `VK_MAKE_VERSION(1, 3, 278)` = `1<<22 | 3<<12 | 278` = **4 206 870**. То есть в дампе действительно Vulkan 1.3.278 — старшая = 1, минор = 3, patch = 278.

## 2. Что это даёт (факты с источниками)

**Vulkan 1.3 в ядре (без включения расширений):**
- `VK_KHR_dynamic_rendering` — без объектов render pass, привязка вложений в момент записи
- `VK_KHR_synchronization2` — более точные и простые барьеры
- `VK_KHR_zero_initialize_workgroup_memory` — память воркгруппы по умолчанию нулевая
- `VK_EXT_subgroup_size_control` — управление размером subgroup
- `VK_KHR_shader_integer_dot_product`, `VK_EXT_inline_uniform_block`, `VK_EXT_extended_dynamic_state`, `VK_KHR_maintenance4`, `VK_EXT_private_data`
- `VK_EXT_texture_compression_astc_hdr` — ASTC HDR (опционально; ASTC LDR на Mali обязателен)
- Из 1.2: timeline-семафоры, 8/16-bit storage, Vulkan memory model

Источник: Vulkan Documentation Project, `VK_VERSION_1_3` — https://docs.vulkan.org/refpages/latest/refpages/source/VK_VERSION_1_3.html

**Subgroup 16 — это не случайность:** шейдерное ядро Valhall выполняет 16-ширинные warp'ы (FMA и CVT пайплайны 16-wide, SFU 4-wide с четвертной пропускной способностью). Source: Arm, «The Valhall shader core» — https://support.arm.com/documentation/102203/0100/Valhall-shader-core

**Правила выбора размера воркгруппы (Arm):** размер должен быть кратным размеру subgroup (иначе часть слотов простаивает); рекомендуемый старт — 64 работы (work items); барьеры и крупные воркгруппы снимают потоки с конвейера и снижают оккупантность. Source: Arm GPU Best Practices, «Workgroup sizes» — https://support.arm.com/documentation/101897/0400/Compute-shading/Workgroup-sizes

**Топология очередей на Mali:** VkQueue на Mali не мэпится на отдельный тип железа — это лишь отдельный поток команд; в терминах Vulkan — **одна queue family**. VkQueue покрывает и vertex/tiling, и fragment очереди. Async compute даёт не гарантированный, а очень контентно-зависимый выигрыш (в примере Arm — ~5% FPS на Mali-G77), и главная цель там — не дать простаивать fragment-очереди. Source: Arm Community, «Using asynchronous compute on Arm Mali GPUs» — https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/using-asynchronous-compute-on-arm-mali-gpus

> Оговорка: детальное описание очередей через Command Stream Frontend (три аппаратные очереди) качается Valhall **3-го поколения и новее** (G710 и родственники). Mali-G57 — Valhall 1-го поколения (до CSF), поэтому конкретная механика очередей там иная. Вывод про «одну queue family» взят из статьи про async compute, которая охватывает Mali в целом.

## 3. Чего это НЕ даёт (мой вывод, не факт из источника)

- **Нет тензорных блоков и нет аппаратного optical flow** → DLSS-подобные MFG и transformer-SR невозможны. Наличие Vulkan 1.3 тут не помогает.
- **Нет RT-блоков и mesh-шейдеров.** Vulkan 1.3 сам по себе их не подразумевает.
- **Fill rate не вырос.** 1 шейдерный кластер и ~39 GFLOPS FP32 — те же; выбранный API не ускоряет фрагментный шейдинг сам по себе.
- **Не ждите честного async compute «грязного» параллелизма:** графические и compute-работы делят одно шейдерное ядро; выигрыш — только в заполнении пузырей.
- **CA-симуляцию на GPU переносить не стоит:** клеточный автомат — это разбросанные чтения/записи и слабая арифметика, то есть memory-bound; у нас есть 2×A75 и NEON, а у GPU — один кластер и DDR-латентность.

## 4. Решение для проекта

1. **Основной путь — остаётся GLES 3.0/3.1 и фрагментные проходы** (окно, мир, свет, bloom, tonemap, upscale). Причина: код уже есть, драйвер на Mali зрелый, и наш профиль нагрузки — fill rate, а не CPU-overhead от тысяч draw call'ов. Compute на GLES у Mali-G57 тоже доступен (GLES 3.2), поэтому прототип compute можно сделать без перехода на Vulkan.
2. **Vulkan 1.3 — опциональный путь** для будущего; переход оправдан только при измеренном выигрыше (например, если упрёмся в CPU-overhead команд). Без внешних крейтов ручной Vulkan FFI — это огромный объём unsafe-кода, поэтому делаем только по потребности.
3. **Compute — только для регулярных stencil-задач, с замером:**
   - thermal diffusion: сейчас NEON на A75; сравнить с compute-вариант (64 нити) и оставить быстрее
   - light bleed: считается фрагментным проходом в 1/4 разрешения; переносить смысла нет (уже дёшево)
   - частицы: только если их число вырастет в разы
4. **Бюджеты зафиксированы в коде** (`src/render/caps.rs`):
   - `RECOMMENDED_LOCAL_SIZE = [64, 1, 1]` (4 subgroups по 16)
   - push constants ≤ 256 B — все параметры кадра влезают, дескриптор-сеты в горячем пути не нужны
   - изображения и атласы ≤ 16384 (у нас detail-атлас 4096 — с большим запасом)
   - валидатор (`DeviceCaps::validate`) не даёт случайно выставить воркгруппу, не кратную 16, или запросить больше 512 нитей

## 5. Что нужно дозапросить на устройстве

В дампе есть только **общий** лимит invocations (512). Лимиты по отдельным осям (`maxComputeWorkGroupSize[0..2]`) и число очередей/приоритетов нужно снять отдельно:

```bash
# GLES-путь (можно проверить прямо из тестового активити)
#   glGetIntegerv(GL_MAX_COMPUTE_WORK_GROUP_INVOCATIONS)
#   glGetIntegeri_v(GL_MAX_COMPUTE_WORK_GROUP_SIZE, i)
#   glGetIntegeri_v(GL_MAX_COMPUTE_WORK_GROUP_COUNT, i)

# Vulkan-путь
#   vkGetPhysicalDeviceProperties -> limits.maxComputeWorkGroupSize / maxComputeWorkGroupCount
#   vkGetPhysicalDeviceQueueFamilyProperties -> число queue families и их флаги
```

До момента замера `caps.rs` работает с консервативным допущением: `per_dim_limit_assumed = true` (лимит по оси считается равным 512).

## 6. Источники
- Vulkan 1.3 promoted extensions: https://docs.vulkan.org/refpages/latest/refpages/source/VK_VERSION_1_3.html
- Vulkan Release Summary: https://docs.vulkan.org/guide/latest/vulkan_release_summary.html
- Arm, Valhall shader core (16-wide warps): https://support.arm.com/documentation/102203/0100/Valhall-shader-core
- Arm, Workgroup sizes: https://support.arm.com/documentation/101897/0400/Compute-shading/Workgroup-sizes
- Arm, Async compute on Mali: https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/using-asynchronous-compute-on-arm-mali-gpus
- Arm, Pipeline barriers на Mali (CSF, Valhall 3rd gen+): https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/vulkan-synchronization-how-pipeline-barriers-map-to-mali-gpu-hardware

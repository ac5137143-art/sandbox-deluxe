# 📂 Портфолио проектов GitHub

> Автоматически генерируемый каталог основных проектов аккаунта [@ac5137143-art](https://github.com/ac5137143-art)
> Последнее обновление: 2026-12-12

---

## 🎯 Флагманские проекты (готовы к демонстрации)

### 1. [sandbox-deluxe](https://github.com/ac5137143-art/sandbox-deluxe) ⭐
**Падающая песочница для Android: клеточный автомат с термодинамикой, химией, взрывами**

| Параметр | Значение |
|----------|----------|
| **Статус** | ✅ Production-ready / В портфолио |
| **Язык** | Kotlin (multi-module: `:core`, `:app`, `:tools`) |
| **Технологии** | Compose, Canvas, Gradle KTS, Cellular Automaton, Thermodynamics, Chemistry |
| **CI/CD** | ✅ GitHub Actions (тесты + APK + rolling release) |
| **Тесты** | 28 поведенческих тестов (масса, тепло, химия, жизнь, взрывы, сохранения) |
| **APK** | [Скачать latest](https://github.com/ac5137143-art/sandbox-deluxe/releases/latest/download/SandboxDeluxe.apk) |
| **Приоритет** | 🔥 Высший |

**Ключевые фичи**:
- 60+ материалов (сыпучие, жидкости, газы, твёрдые, энергия, жизнь, механизмы)
- Реальная термодинамика: теплопроводность, фазовые переходы, источники тепла
- 15+ химических реакций (вода+лава, кислота+металл, хлор+жизнь и др.)
- Жизнь: семена→растения, плесень, вирус, хлор-отравление
- 8 готовых сцен, RLE+gzip сохранения, тепловизор, инверсия гравитации
- Отдельный поток симуляции (16 мс/кадр), lock-free очередь команд

---

### 2. [NEXUS-Ai](https://github.com/ac5137143-art/NEXUS-Ai)
**AI-driven life simulation: персонажи живут по расписанию, общаются через LLM, имеют память**

| Параметр | Значение |
|----------|----------|
| **Статус** | 🟡 Active development (v0.7.0) |
| **Язык** | Java 17 (Android), HTML/CSS/JS (WebView UI) |
| **Технологии** | SQLiteOpenHelper, WebView, OkHttp, Android Keystore (AES-GCM), LLM Gateway |
| **CI/CD** | ✅ GitHub Actions (добавлен) |
| **Архитектура** | Single-page WebView + Bridge → Java → SQLite |
| **Приоритет** | 🔥 Высокий |

**Реализованные этапы (v0.7.0)**:
1. **Миры и персонажи** — 160 черт, 39 архетипов, 11 вкладок, цели, потребности/эмоции (0–100), отношения
2. **ИИ-подключения** — OpenAI-compatible, Anthropic, Gemini, localhost; ключи в Keystore
3. **ModelRouter + BudgetManager** — маршрутизация персонаж→задача→модель, дневные лимиты токенов/денег
4. **Память** — журнал событий, знания с источником, Retriever, Compressor (сводки по дням), Consistency checks
5. **Симуляция** — время, локации, расписания, перемещения, встречи, разговоры (шаблонные/ИИ), атомарный шаг
6. **Игрок-персонаж** — контроль за одним персонажем, остальные отвечают через ИИ в роли
7. **UI** — живая текстовая карта мира, граф отношений, редакторы локаций/распорядка

**Ограничения**: симуляция только в фоне приложения, нет фоновой работы, ИИ не планирует действия.

---

### 3. [mcphost](https://github.com/ac5137143-art/mcphost) *(private)*
**MCP Host для Android: файловая система, память, индекс проекта, федерация серверов**

| Параметр | Значение |
|----------|----------|
| **Статус** | 🟡 Active development (Stage 4→5) |
| **Язык** | Kotlin + Rust (Cargo) |
| **Технологии** | MCP (JSON-RPC 2.0), JGit, SQLite, SAF, Governor/Points System, Tiered tools |
| **CI/CD** | Настроен (private) |
| **Приоритет** | 🔥 Высокий |

**Реализовано (Tier 1 — по умолчанию включены ~25 инструментов)**:
- Файлы: read/write/edit/grep/tree/copy/move/delete/hash/extract_zip/targz
- Память: memory_* (CRUD, SQLite), кэш (TTL), индекс проекта (build/search)
- Утилиты: batch_call, token_estimate, tool_search, текст/JSON/CSV/Markdown/QR, время/диск

**Планируется (Tier 2/3)**: Git (JGit), SQLite DB tools, изображения, безопасность (TOTP, Keystore), HTTP/веб, федерация MCP-серверов через GitHub (каталог по topic `mcp-server`), Termux мост.

**Безопасность**: нет shell_exec, SAF корни, Tier system, Points budget, Governor, промпт-инъекции защита.

---

## 🔧 Инфраструктурные проекты

### 4. [agora-armv7](https://github.com/ac5137143-art/agora-armv7)
**CI для порта Agora (LLM-клиент) на armeabi-v7a + root/Termux sandbox (proot + llama.cpp)**

| Параметр | Значение |
|----------|----------|
| **Статус** | 🔴 Broken CI (нужен фикс x86_64) |
| **Назначение** | Автосборка APK для старых устройств и Termux |
| **Технологии** | GitHub Actions, NDK 28, CMake, proot, talloc, sherpa-onnx, llama.cpp (kleidiai) |
| **Патчи** | armv7.patch (ABI), fix-kleidiai.patch (BF16 вместо FP16) |
| **Приоритет** | 🟡 Средний (инфраструктура) |

**Проблема**: CI падает на x86_64 (`kai_cast_f16_f32` undefined). Решение: отключить x86_64 или доработать патч.

---

## 📊 Сводная таблица

| Проект | Язык | Статус | CI | APK | Приоритет |
|--------|------|--------|----|-----|-----------|
| **sandbox-deluxe** | Kotlin | ✅ Готов | ✅ | ✅ | 🔥 Высший |
| **NEXUS-Ai** | Java | 🟡 v0.7.0 | ✅ | Debug | 🔥 Высокий |
| **mcphost** | Kotlin+Rust | 🟡 Stage 4→5 | ✅ (priv) | Debug | 🔥 Высокий |
| **agora-armv7** | — (CI) | 🔴 Broken | ⚠️ | ✅ | 🟡 Средний |

---

## 🗑️ Очищено (исторично)

Следующие репозитории были **удалены** как пустые/дубликаты при реорганизации 2026-12-12:

| Репозиторий | Причина |
|-------------|---------|
| `fps-game`, `fps-game.`, `fps-game1` | 3 дубликата — только README «Created with ZiptoGit», 1 коммит каждый |
| `-`, `anitrip1` | Пустые репозитории (0 коммитов) |
| `-11314962` | Мусорное имя, только README |

---

## 🏷️ Общие темы (Topics)

Проекты помечены темами для обнаружения:

* `android` — все проекты под Android
* `kotlin` / `java` / `rust` — языки
* `falling-sand` `cellular-automaton` `thermodynamics` `physics-simulation` — sandbox-deluxe
* `llm` `ai-agents` `life-simulation` `character-ai` `memory-system` — NEXUS-Ai, mcphost
* `mcp` `model-context-protocol` `local-first` `federation` — mcphost
* `ci` `armv7` `llama-cpp` `proot` `termux` — agora-armv7

---

## 📈 Метрики аккаунта (на 2026-12-12)

| Метрика | Значение |
|---------|----------|
| **Публичных репозиториев** | 8 (после очистки) |
| **Приватных репозиториев** | 5 |
| **Звёзд (всего)** | ~2 |
| **Фолловеров** | 0 |
| **Основной стек** | Android (Kotlin/Java), Rust, WebView, SQLite, MCP, LLM |

---

## 🎯 Планы развития портфолио

1. **sandbox-deluxe** → добавить Google Play листинг, скриншоты, видео-демо
2. **NEXUS-Ai** → фоновая симуляция (WorkManager), семантический поиск в памяти, OAuth провайдеры
3. **mcphost** → завершить Tier 2 (Git, DB, изображения), Tier 3 (федерация), публичный релиз
4. **agora-armv7** → исправить CI (убрать x86_64 или починить Kleidiai), обновить до свежего Agora upstream
5. **Общее** → добавить LICENSE (MIT/Apache-2.0) во все публичные репо, настроить Dependabot, CodeQL

---

*Этот файл создан автоматически в ходе реорганизации GitHub 2026-12-12. Для обновления — перезапустите аудит.*

**Ссылки**: [GitHub Profile](https://github.com/ac5137143-art) · [sandbox-deluxe APK](https://github.com/ac5137143-art/sandbox-deluxe/releases/latest/download/SandboxDeluxe.apk) · [NEXUS-Ai Docs](https://github.com/ac5137143-art/NEXUS-Ai/tree/main) · [agora-armv7 Releases](https://github.com/ac5137143-art/agora-armv7/releases/tag/armv7-debug)
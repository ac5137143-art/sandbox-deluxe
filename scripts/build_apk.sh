#!/usr/bin/env bash
# Сборка APK Sandbox Deluxe v2 (arm64-v8a).
#
# Требования: rustup + target aarch64-linux-android, cargo-ndk,
#             Android SDK + NDK (ANDROID_NDK_HOME), JDK 17, gradle 8.13+.
#
# Использование:
#   ./scripts/build_apk.sh            # debug APK
#   ./scripts/build_apk.sh release    # release APK (minify + shrink)
#   SKIP_NATIVE=1 ./scripts/build_apk.sh   # только APK-пайплайн, без Rust

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VARIANT="${1:-debug}"
SKIP_NATIVE="${SKIP_NATIVE:-0}"

log() { printf '\033[1;36m[build-apk]\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31m[build-apk] ОШИБКА:\033[0m %s\n' "$*" >&2; exit 1; }

[ -f "$ROOT/engine-core/Cargo.toml" ] || fail "нет engine-core/Cargo.toml — скрипт должен лежать в scripts/ репозитория"

# ---------- 1. Тулчейн ----------
log "проверка тулчейна"
command -v cargo >/dev/null || fail "нет cargo (rustup)"
command -v java  >/dev/null || fail "нет java (JDK 17+)"

JAVA_MAJOR="$(java -version 2>&1 | sed -n 's/.*version "\([0-9]*\).*/\1/p' | head -1)"
if [ -n "$JAVA_MAJOR" ] && [ "$JAVA_MAJOR" -lt 17 ]; then
  fail "нужен JDK 17+, найден $JAVA_MAJOR"
fi

if [ "$SKIP_NATIVE" != "1" ]; then
  [ -n "${ANDROID_NDK_HOME:-}" ] || fail "не задан ANDROID_NDK_HOME (путь к NDK r26+)"
  rustup target list --installed | grep -q aarch64-linux-android \
    || rustup target add aarch64-linux-android
  command -v cargo-ndk >/dev/null || cargo install cargo-ndk --locked
fi

# ---------- 2. Host-тесты ----------
log "cargo test"
( cd engine-core && cargo test --quiet )

# ---------- 3. Rust .so ----------
if [ "$SKIP_NATIVE" != "1" ]; then
  log "cargo ndk build (arm64-v8a)"
  ( cd engine-core && cargo ndk -t arm64-v8a -o ../app/src/main/jniLibs build --release )
  # Cargo заменяет дефис на подчёркивание: пакет engine-core -> libengine_core.so
  ls -lh app/src/main/jniLibs/*/libengine*.so \
    || fail "libengine*.so не появился (см. вывод cargo ndk выше)"
fi

# ---------- 4. Gradle ----------
GRADLE_ARGS=(--no-daemon --stacktrace)
if [ "$SKIP_NATIVE" = "1" ]; then
  GRADLE_ARGS+=(-PskipNative=true)
fi

if [ -x ./gradlew ]; then
  GRADLE_BIN=./gradlew
elif command -v gradle >/dev/null; then
  GRADLE_BIN=gradle
  log "генерация gradle wrapper (один раз)"
  "$GRADLE_BIN" wrapper --gradle-version 8.13 >/dev/null 2>&1 || true
  [ -x ./gradlew ] && GRADLE_BIN=./gradlew
else
  fail "нет ни ./gradlew, ни gradle"
fi

TASK="assembleDebug"
[ "$VARIANT" = "release" ] && TASK="assembleRelease"

log "gradle $TASK"
"$GRADLE_BIN" "$TASK" "${GRADLE_ARGS[@]}"

# ---------- 5. Итог ----------
APK="$(find app/build/outputs/apk -name '*.apk' -newermt '-10 minutes' | head -1)"
[ -n "$APK" ] || APK="$(find app/build/outputs/apk -name '*.apk' | head -1)"
[ -n "$APK" ] || fail "APK не найден"

log "готово: $APK ($(du -h "$APK" | cut -f1))"
log "установка: adb install -r \"$APK\""

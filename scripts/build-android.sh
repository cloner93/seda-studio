#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
NDK_DIR="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
NDK_BIN="$NDK_DIR/toolchains/llvm/prebuilt/darwin-x86_64/bin"
JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home}"

echo "1) Cross-compiling Rust engine (TinyASR + neural speaker diarization) for Android arm64-v8a..."
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android28-clang" \
CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android28-clang" \
AR_aarch64_linux_android="$NDK_BIN/llvm-ar" \
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" \
  cargo build --manifest-path "$ROOT_DIR/engine/Cargo.toml" --release --target aarch64-linux-android --lib

echo "2) Staging JNI library, TinyASR + speaker embedding models, and demo audio into Flutter Android app..."
mkdir -p "$ROOT_DIR/flutter_app/android/app/src/main/jniLibs/arm64-v8a"
mkdir -p "$ROOT_DIR/flutter_app/android/app/src/main/assets/models"

cp "$ROOT_DIR/engine/target/aarch64-linux-android/release/libseda_engine.so" \
   "$ROOT_DIR/flutter_app/android/app/src/main/jniLibs/arm64-v8a/libseda_engine.so"

for f in silero_vad.onnx tinylid.bin tinypar.tpar en-fa.tzf speaker_embedding.onnx; do
  cp "$ROOT_DIR/data/models/tinyasr/$f" \
     "$ROOT_DIR/flutter_app/android/app/src/main/assets/models/$f"
done

if [ -f "$ROOT_DIR/android/app/src/main/assets/demo_meeting.wav" ]; then
  cp "$ROOT_DIR/android/app/src/main/assets/demo_meeting.wav" \
     "$ROOT_DIR/flutter_app/android/app/src/main/assets/demo_meeting.wav"
fi

echo "3) Building Flutter Android debug APK (arm64-v8a, no iOS)..."
(
  cd "$ROOT_DIR/flutter_app" && \
  JAVA_HOME="$JAVA_HOME" ANDROID_HOME="$ANDROID_HOME" \
    flutter build apk --debug --target-platform android-arm64
)

APK="$ROOT_DIR/flutter_app/build/app/outputs/flutter-apk/app-debug.apk"
echo "Built APK: $APK"
if [ "${1:-}" = "--install" ]; then
  adb install -r "$APK"
  adb shell pm grant com.sedastudio.app android.permission.RECORD_AUDIO || true
  adb shell am start -W -n com.sedastudio.app/com.sedastudio.seda_studio.MainActivity
fi

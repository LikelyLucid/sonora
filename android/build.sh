#!/usr/bin/env bash
# Builds the Rust native library for Android and packages the Sonora APK.
#
# Usage:
#   android/build.sh                 # debug APK for arm64-v8a and x86_64
#   android/build.sh --release       # release APK
#   ANDROID_TARGETS="x86_64" android/build.sh   # one ABI only
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/android-sdk}}"
ANDROID_SDK_ROOT="$ANDROID_HOME"
export ANDROID_HOME ANDROID_SDK_ROOT
ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)}}"
export ANDROID_NDK_HOME
export NDK_HOME="$ANDROID_NDK_HOME"
export PATH="$HOME/.cargo/bin:$ANDROID_HOME/platform-tools:$PATH"

if [[ -z "${JAVA_HOME:-}" && -d /usr/lib/jvm/java-17-openjdk-amd64 ]]; then
  export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
fi

cd "$ROOT"

read -r -a abis <<<"${ANDROID_TARGETS:-arm64-v8a x86_64}"
targets=()
for abi in "${abis[@]}"; do
  case "$abi" in
    arm64-v8a) rustup target add aarch64-linux-android; targets+=("arm64-v8a") ;;
    x86_64) rustup target add x86_64-linux-android; targets+=("x86_64") ;;
    *) echo "unknown ABI: $abi" >&2; exit 2 ;;
  esac
done

profile=debug
cargo_flags=()
gradle_task=assembleDebug
if [[ "${1:-}" == "--release" ]]; then
  profile=release
  cargo_flags+=(--release)
  gradle_task=assembleRelease
fi

ndk_args=()
for target in "${targets[@]}"; do
  ndk_args+=(-t "$target")
done

cargo ndk "${ndk_args[@]}" -P 26 \
  -o "$ROOT/android/app/src/main/jniLibs" \
  build --lib -p sonora-android "${cargo_flags[@]}"

abis_csv=$(IFS=,; echo "${targets[*]}")
"$ROOT/android/gradlew" -p "$ROOT/android" "-PsonoraAbis=$abis_csv" "$gradle_task"

if [[ "$profile" == "release" ]]; then
  echo "APK: $ROOT/android/app/build/outputs/apk/release/app-release-unsigned.apk"
else
  echo "APK: $ROOT/android/app/build/outputs/apk/debug/app-debug.apk"
fi

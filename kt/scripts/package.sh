#!/usr/bin/env bash
set -euo pipefail

# Assemble the dev.moq:moq-ffi Kotlin bindings package and publish it to Maven Local.
#
# Usage:
#   kt/scripts/package.sh \
#     --version 0.4.3 \
#     --lib-dir /path/to/libs \
#     --bindings-dir /path/to/bindings
#
# Expected:
#   <lib-dir>/<cargo-target>/<native-library>
#   <bindings-dir>/uniffi/moq/moq.kt
#
# Optional:
#   MAVEN_LOCAL=/path/to/repository  (default: ~/.m2/repository)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
KT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

VERSION=""
LIB_DIR=""
BINDINGS_DIR=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version)
            [[ $# -ge 2 ]] || { echo "Missing value for --version" >&2; exit 1; }
            VERSION="$2"
            shift 2
            ;;
        --lib-dir)
            [[ $# -ge 2 ]] || { echo "Missing value for --lib-dir" >&2; exit 1; }
            LIB_DIR="$2"
            shift 2
            ;;
        --bindings-dir)
            [[ $# -ge 2 ]] || { echo "Missing value for --bindings-dir" >&2; exit 1; }
            BINDINGS_DIR="$2"
            shift 2
            ;;
        -h|--help)
            sed -n '1,20p' "$0"
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 1
            ;;
    esac
done

[[ -n "$VERSION" ]] || { echo "Error: --version is required" >&2; exit 1; }
[[ -n "$LIB_DIR" ]] || { echo "Error: --lib-dir is required" >&2; exit 1; }
[[ -n "$BINDINGS_DIR" ]] || { echo "Error: --bindings-dir is required" >&2; exit 1; }
[[ -d "$LIB_DIR" ]] || { echo "Error: library directory not found: $LIB_DIR" >&2; exit 1; }

GENERATED_KT="$BINDINGS_DIR/uniffi/moq/moq.kt"
[[ -f "$GENERATED_KT" ]] || {
    echo "Error: bindings file not found: $GENERATED_KT" >&2
    exit 1
}

# Stage native libraries and generated Kotlin source into the Gradle project.
rm -rf "$KT_DIR/moq-ffi/src/androidMain/jniLibs"
rm -rf "$KT_DIR/moq-ffi/src/jvmMain/resources"
rm -rf "$KT_DIR/moq-ffi/src/jvmAndAndroidMain/kotlin/uniffi"

mkdir -p \
    "$KT_DIR/moq-ffi/src/androidMain/jniLibs" \
    "$KT_DIR/moq-ffi/src/jvmMain/resources" \
    "$KT_DIR/moq-ffi/src/jvmAndAndroidMain/kotlin/uniffi/moq"

ANDROID_ABIS=(
    "aarch64-linux-android:arm64-v8a:aarch64-linux-android"
    "armv7-linux-androideabi:armeabi-v7a:arm-linux-androideabi"
    "x86_64-linux-android:x86_64:x86_64-linux-android"
)

NDK_ROOT="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
HAVE_ANDROID_LIBS=false

for entry in "${ANDROID_ABIS[@]}"; do
    IFS=':' read -r target abi sysroot_triple <<<"$entry"
    src="$LIB_DIR/$target/release/libmoq_ffi.so"
    [[ -f "$src" ]] || { echo "  android $abi: skipped; $src missing"; continue; }

    [[ -n "$NDK_ROOT" ]] || {
        echo "Error: Android libraries require ANDROID_NDK_HOME or ANDROID_NDK_ROOT" >&2
        exit 1
    }

    cxx=$(echo "$NDK_ROOT"/toolchains/llvm/prebuilt/*/sysroot/usr/lib/"$sysroot_triple"/libc++_shared.so)
    [[ -f "$cxx" ]] || { echo "Error: libc++_shared.so not found for $sysroot_triple" >&2; exit 1; }

    dest="$KT_DIR/moq-ffi/src/androidMain/jniLibs/$abi"
    mkdir -p "$dest"
    cp "$src" "$dest/"
    cp "$cxx" "$dest/"
    echo "  android $abi <- $target (+ libc++_shared.so)"
    HAVE_ANDROID_LIBS=true
done

JVM_LIBS=(
    "x86_64-unknown-linux-gnu:linux-x86-64:libmoq_ffi.so"
    "aarch64-unknown-linux-gnu:linux-aarch64:libmoq_ffi.so"
    "aarch64-apple-darwin:darwin-aarch64:libmoq_ffi.dylib"
    "x86_64-pc-windows-msvc:win32-x86-64:moq_ffi.dll"
)

for entry in "${JVM_LIBS[@]}"; do
    target="${entry%%:*}"
    rest="${entry#*:}"
    dir="${rest%%:*}"
    libname="${rest##*:}"
    src="$LIB_DIR/$target/release/$libname"

    if [[ -f "$src" ]]; then
        dest="$KT_DIR/moq-ffi/src/jvmMain/resources/$dir"
        mkdir -p "$dest"
        cp "$src" "$dest/"
        echo "  jvm $dir <- $target"
    else
        echo "  jvm $dir: skipped; $src missing"
    fi
done

cp "$GENERATED_KT" \
    "$KT_DIR/moq-ffi/src/jvmAndAndroidMain/kotlin/uniffi/moq/moq.kt"

MAVEN_LOCAL="${MAVEN_LOCAL:-$HOME/.m2/repository}"
mkdir -p "$MAVEN_LOCAL"

GRADLE_CMD="${GRADLE_CMD:-$(command -v gradle || true)}"
[[ -n "$GRADLE_CMD" ]] || { echo "Error: gradle not found on PATH" >&2; exit 1; }

GRADLE_ARGS=(
    "-Pmoqffi.version=$VERSION"
    "-Dmaven.repo.local=$(cd "$MAVEN_LOCAL" && pwd)"
)

if [[ "$HAVE_ANDROID_LIBS" == true ]]; then
    GRADLE_ARGS+=("-Pandroid.enabled=true")
fi

"$GRADLE_CMD" \
    -p "$KT_DIR" \
    "${GRADLE_ARGS[@]}" \
    :moq-ffi:assemble \
    :moq-ffi:publishToMavenLocal

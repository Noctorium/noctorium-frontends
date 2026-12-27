#!/usr/bin/env bash
# Builds Noctorium Slint for one platform and packs it as Noctorium downloads it: the program and a frontend.json
# naming it, in dist/noctorium-frontend-slint-<platform>.zip.
#
#   packaging/package.sh <version> <windows-x64|linux-x64|macos-arm64|macos-x64>
#
# The version is built in as NOCTORIUM_VERSION. The last line printed is the zip's path.
set -euo pipefail

[ $# -eq 2 ] || { sed -n '2,7p' "$0" >&2; exit 2; }
version=${1#v} platform=$2
case "$platform" in
  windows-x64) target=x86_64-pc-windows-msvc run='Noctorium Slint.exe' ;;
  linux-x64) target=x86_64-unknown-linux-gnu run=noctorium-slint ;;
  macos-arm64) target=aarch64-apple-darwin run='Noctorium Slint.app' ;;
  macos-x64) target=x86_64-apple-darwin run='Noctorium Slint.app' ;;
  *) echo "package.sh: unknown platform '$platform'" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
root=$PWD
target_dir=${CARGO_TARGET_DIR:-$root/target}
if command -v cygpath > /dev/null 2>&1; then target_dir=$(cygpath -u "$target_dir"); fi
if command -v rustup > /dev/null 2>&1; then rustup target add "$target" >&2; fi

echo "==> Building Noctorium Slint $version for $platform ($target)" >&2
NOCTORIUM_VERSION=$version cargo build --release --locked --target "$target" >&2
binary="$target_dir/$target/release/noctorium-slint"
[ "$platform" = windows-x64 ] && binary="$binary.exe"

# Run, not just built, where this machine can run it. A Mac on Apple silicon has Rosetta for the Intel one, or not.
if said=$("$binary" --version 2> /dev/null | tr -d '\r'); then
  [ "$said" = "Noctorium Slint $version" ] || { echo "package.sh: it says '$said', not $version" >&2; exit 1; }
elif [ "$platform" != macos-x64 ]; then
  echo "package.sh: it does not start" >&2; exit 1
fi

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
case "$platform" in
  macos-*)
    app="$stage/$run"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    install -m 755 "$binary" "$app/Contents/MacOS/noctorium-slint"
    # A bundle's own version is numbers and dots only: 1.2.3-beta.1 is 1.2.3 there.
    sed -e "s/@SHORT_VERSION@/${version%%[-+]*}/g" -e "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
    plutil -lint "$app/Contents/Info.plist" >&2
    printf 'APPL????' > "$app/Contents/PkgInfo"
    iconset="$stage/noctorium-slint.iconset"
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
      sips -z "$size" "$size" assets/noctorium-mark.png --out "$iconset/icon_${size}x${size}.png" > /dev/null
      sips -z $((size * 2)) $((size * 2)) assets/noctorium-mark.png --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/noctorium-slint.icns"
    rm -rf "$iconset"
    # Signed ad hoc, which Apple silicon requires of anything it runs. Not notarised, like the rest of Noctorium.
    codesign --force --deep --sign - "$app"
    codesign --verify --strict "$app"
    ;;
  *) install -m 755 "$binary" "$stage/$run" ;;
esac
printf '{"run":"%s"}' "$run" > "$stage/frontend.json"

mkdir -p dist
out="$root/dist/noctorium-frontend-slint-$platform.zip"
rm -f "$out"
case "$platform" in
  windows-x64) (cd "$stage" && 7z a -tzip -mx=9 -r "$(cygpath -w "$out")" . > /dev/null) ;;
  # ditto keeps an .app whole.
  macos-*) ditto -c -k "$stage" "$out" ;;
  *) (cd "$stage" && zip -qr "$out" .) ;;
esac
echo "$out"

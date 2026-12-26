#!/usr/bin/env bash
# Builds a release and gathers everything a player needs in dist/.
# Usage: tools/package.sh [linux|windows]
set -euo pipefail
cd "$(dirname "$0")/.."

platform="${1:-linux}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
case "$platform" in
    linux)
        target=x86_64-unknown-linux-gnu
        binary=silver
        ;;
    windows)
        target=x86_64-pc-windows-gnu
        binary=silver.exe
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
        ;;
    *)
        echo "usage: tools/package.sh [linux|windows]" >&2
        exit 2
        ;;
esac

cargo build --release --locked -p silver --target "$target"

name="silver-and-the-last-meridian-$version-$platform-x86_64"
out="dist/$name"
rm -rf "$out"
mkdir -p "$out"
cp "${CARGO_TARGET_DIR:-target}/$target/release/$binary" "$out/"
cp -r assets "$out/assets"
cp LICENSE ASSETS_LICENSE.md "$out/"
tools/third_party_licences.py "$target" > "$out/THIRD_PARTY_LICENSES.txt"

if [ "$platform" = linux ]; then
    tar -C dist -czf "dist/$name.tar.gz" "$name"
else
    (cd dist && rm -f "$name.zip" && zip -qr "$name.zip" "$name")
fi
echo "dist/$name"

#!/usr/bin/env bash
# Rebuilds Silver and her weapons: assets/models/silver.glb and assets/models/weapons.glb.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

usage() {
    cat <<USAGE
Usage: tools/character/build.sh [options] [silver|weapons]...

Without a target both models are built. Options override the environment variables in brackets:
  --mannequin FILE   Mannequin_F.glb of Universal Animation Library 2, Unreal-Godot flavour [UAL2_MANNEQUIN]
  --makehuman DIR    MakeHuman "data" folder, the one that contains 3dobjs/base.obj         [MAKEHUMAN_DATA]
  --out DIR          Output folder, default assets/models                                   [MODELS_OUT]
  --blender FILE     Blender 4.0 or newer, default "blender" from the PATH                  [BLENDER]
  --draft            Quick build with small textures
See tools/character/README.md for where to get the inputs.
USAGE
}

fail() {
    echo "build.sh: $1" >&2
    exit 1
}

mannequin=${UAL2_MANNEQUIN:-}
makehuman=${MAKEHUMAN_DATA:-}
out=${MODELS_OUT:-$here/../../assets/models}
blender=${BLENDER:-blender}
draft=
targets=()

while [ $# -gt 0 ]; do
    case $1 in
        --mannequin | --makehuman | --out | --blender)
            [ $# -ge 2 ] || fail "$1 needs a value"
            printf -v "${1#--}" %s "$2"
            shift 2
            ;;
        --draft)
            draft=1
            shift
            ;;
        -h | --help)
            usage
            exit
            ;;
        silver | weapons)
            targets+=("$1")
            shift
            ;;
        *) fail "unknown argument: $1 (see --help)" ;;
    esac
done
[ ${#targets[@]} -gt 0 ] || targets=(silver weapons)

command -v "$blender" >/dev/null || fail "Blender not found: $blender (use --blender or BLENDER)"
mkdir -p "$out"

# Blender returns 0 when a script raises unless told otherwise.
run() {
    PYTHONDONTWRITEBYTECODE=1 "$blender" --background --factory-startup --python-exit-code 1 --python "$@"
}

build_silver() {
    [ -n "$mannequin" ] || fail "missing the female mannequin (use --mannequin or UAL2_MANNEQUIN)"
    [ -f "$mannequin" ] || fail "no such file: $mannequin"
    [ -n "$makehuman" ] || fail "missing the MakeHuman data folder (use --makehuman or MAKEHUMAN_DATA)"
    [ -f "$makehuman/3dobjs/base.obj" ] || fail "$makehuman does not look like MakeHuman's data folder: 3dobjs/base.obj is not there"
    run "$here/build_silver.py" -- --ual "$mannequin" --makehuman "$makehuman" --out "$out/silver.glb" ${draft:+--atlas 1024}
}

build_weapons() {
    run "$here/weapons.py" -- "$out/weapons.glb" ${draft:+--draft}
}

for target in "${targets[@]}"; do
    "build_$target"
done

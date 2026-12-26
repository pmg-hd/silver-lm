#!/bin/bash
# Builds assets/models/trooper.glb and assets/models/soren.glb and checks them.
#
#   LIBRARY=UAL1_Standard.glb MAKEHUMAN=makehuman/makehuman/data tools/syndicate/build.sh [trooper] [soren] [--draft]
#
# BLENDER, OUT (default: assets/models) and CACHE (ambient occlusion bakes) can be overridden.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${LIBRARY:?path of UAL1_Standard.glb}" "${MAKEHUMAN:?path of the data folder of MakeHuman}"
out=${OUT:-$here/../../assets/models}
cache=${CACHE:-${TMPDIR:-/tmp}/syndicate_cache}
who=() draft=()
for a in "$@"; do
    if [ "$a" = --draft ]; then draft=(--draft); else who+=("$a"); fi
done
[ ${#who[@]} -gt 0 ] || who=(trooper soren)
for w in "${who[@]}"; do
    limit=35000
    [ "$w" = soren ] && limit=60000
    "${BLENDER:-blender}" -b --python-exit-code 1 -P "$here/build.py" -- "$w" "$LIBRARY" "$MAKEHUMAN" "$out/$w.glb" --cache "$cache" "${draft[@]}"
    python3 "$here/check.py" "$out/$w.glb" "$LIBRARY" "$limit"
done

#!/bin/bash
# Builds assets/models/{guardian,warden,drone,enemy_weapons}.glb and checks them.
#
#   LIBRARY=UAL1_Standard.glb tools/machines/build.sh [guardian] [warden] [drone] [weapons] [--draft]
#
# BLENDER, OUT (default: assets/models) and CACHE (ambient occlusion bakes) can be overridden.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${LIBRARY:?path of UAL1_Standard.glb}"
out=${OUT:-$here/../../assets/models}
cache=${CACHE:-${TMPDIR:-/tmp}/machines_cache}
export PYTHONDONTWRITEBYTECODE=1
what=() draft=()
for a in "$@"; do
    if [ "$a" = --draft ]; then draft=(--draft); else what+=("$a"); fi
done
[ ${#what[@]} -gt 0 ] || what=(guardian warden drone weapons)
for w in "${what[@]}"; do
    case $w in
    guardian | warden) args=("$LIBRARY" "$out/$w.glb") ;;
    drone) args=("$out/drone.glb") ;;
    weapons) args=("$out/enemy_weapons.glb") ;;
    *) echo "unknown model: $w" >&2 && exit 1 ;;
    esac
    "${BLENDER:-blender}" -b --factory-startup --python-exit-code 1 -P "$here/$w.py" -- "${args[@]}" --cache "$cache" "${draft[@]}"
    python3 "$here/check.py" "$LIBRARY" "${args[-1]}"
done

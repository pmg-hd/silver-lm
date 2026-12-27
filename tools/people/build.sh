#!/bin/bash
# Builds the kit. LIBRARY = UAL1_Standard.glb, MAKEHUMAN = makehuman/data (CC0 parts only).
# tools/people/build.sh OUT/people.gltf [--only MODULE] [--draft] [--cache DIR]
set -e -o pipefail
: "${LIBRARY:?path of UAL1_Standard.glb}" "${MAKEHUMAN:?path of the MakeHuman data folder}"
nice "${BLENDER:-blender}" -b --python-exit-code 1 -P "$(dirname "$0")/build.py" -- "$LIBRARY" "$MAKEHUMAN" "$@" | grep -v "^Blender\|^$"

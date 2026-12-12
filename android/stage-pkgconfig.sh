#!/usr/bin/env bash
# Stage Cargo's pkg-config files for the Android target.
#
# Pixiewood currently exposes the configured build tree's -uninstalled .pc
# files rather than an installed sysroot, so copy them where cargo's -sys
# crates expect them. This can be deleted once Pixiewood provides target
# pkg-config files directly.
set -euo pipefail
cd "$(dirname "$0")"

: "${PRELUDE_ANDROID_SYSROOT:?source ./env.sh first (PRELUDE_ANDROID_SYSROOT is unset)}"

PC_SRC="${1:-.pixiewood/bin-aarch64/meson-uninstalled}"
PC_DST="$PRELUDE_ANDROID_SYSROOT/lib/arm64-v8a/pkgconfig"

[ -d "$PC_SRC" ] || {
    echo "stage-pkgconfig: $PC_SRC missing; run with --reprepare" >&2
    exit 1
}

mkdir -p "$PC_DST"
for pc in "$PC_SRC"/*-uninstalled.pc; do
    base=$(basename "$pc" -uninstalled.pc)
    cp "$pc" "$PC_DST/$base.pc"
done

for required in gtk4 libadwaita-1; do
    [ -f "$PC_DST/$required.pc" ] || {
        echo "stage-pkgconfig: staging produced no $required.pc" >&2
        exit 1
    }
done

set -- "$PC_DST"/*.pc
echo "stage-pkgconfig: staged $# files into $PC_DST"

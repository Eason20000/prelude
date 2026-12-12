#!/bin/sh
# Branding lint: parse the launcher assets, check the symbolic/adaptive-icon
# conventions, and verify that every icon name used by the UI is bundled.
#
# The launcher artwork is three independent design assets (see
# branding/README.md); this script never rewrites them.
set -eu

repo_root=$(unset CDPATH; cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

full_color=data/icons/hicolor/scalable/apps/top.vikasmi.Prelude.svg
symbolic=data/icons/hicolor/symbolic/apps/top.vikasmi.Prelude-symbolic.svg
adaptive=android/data/ic_launcher_foreground.xml
gresource=src/prelude.gresource.xml

for file in "$full_color" "$symbolic" "$adaptive" "$gresource"; do
    if [ ! -f "$file" ]; then
        echo "check-branding: missing $file" >&2
        exit 1
    fi
done

if ! command -v xmllint >/dev/null 2>&1; then
    echo "check-branding: xmllint not found (install libxml2)" >&2
    exit 1
fi

for file in "$full_color" "$symbolic" "$adaptive"; do
    xmllint --noout "$file"
done

symbolic_width=$(xmllint --xpath 'string(/*[local-name()="svg"]/@width)' "$symbolic")
symbolic_height=$(xmllint --xpath 'string(/*[local-name()="svg"]/@height)' "$symbolic")
if [ "$symbolic_width" != "16" ] || [ "$symbolic_height" != "16" ]; then
    echo "check-branding: $symbolic must be 16x16 (got ${symbolic_width}x${symbolic_height})" >&2
    exit 1
fi

if grep -oE 'fill="[^"]+"' "$symbolic" \
    | grep -Ev '^fill="(#2e3436|none|currentColor)"$' >/dev/null; then
    echo "check-branding: $symbolic must be monochrome (#2e3436/none/currentColor)" >&2
    exit 1
fi

if grep -Eqi 'gradient|#3584e4' "$symbolic"; then
    echo "check-branding: $symbolic must not contain gradients or the brand blue" >&2
    exit 1
fi

avd_width=$(xmllint --xpath 'string(/*[local-name()="vector"]/@*[local-name()="viewportWidth"])' "$adaptive")
avd_height=$(xmllint --xpath 'string(/*[local-name()="vector"]/@*[local-name()="viewportHeight"])' "$adaptive")
if [ "$avd_width" != "108" ] || [ "$avd_height" != "108" ]; then
    echo "check-branding: $adaptive must use a 108dp viewport (got ${avd_width}x${avd_height})" >&2
    exit 1
fi

if ! grep -Fq 'alias="icons/scalable/apps/top.vikasmi.Prelude.svg"' "$gresource"; then
    echo "check-branding: $gresource must alias the full-color launcher into the bundle" >&2
    exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

{
    grep -hoE 'icon-name:[[:space:]]*"[^"]+"' ui/*.blp 2>/dev/null \
        | sed -E 's/.*"([^"]+)"$/\1/' || true
    grep -hoE '"[A-Za-z0-9_-]*symbolic"' src/*.rs 2>/dev/null \
        | tr -d '"' || true
    grep -hoE 'application_icon\("[^"]+"\)' src/*.rs 2>/dev/null \
        | sed -E 's/application_icon\("([^"]+)"\)/\1/' || true
    # Adw.AboutDialog receives the app id at runtime via config::app_id().
    if grep -q 'application_icon(config::app_id())' src/application.rs 2>/dev/null; then
        echo 'top.vikasmi.Prelude'
    fi
} | LC_ALL=C sort -u > "$tmp/referenced"

{
    grep -oE 'alias="icons/[^"]+"' "$gresource" 2>/dev/null \
        | sed -E 's/^alias="//; s/"$//' || true
    grep -oE '>icons/[^<]+</file>' "$gresource" 2>/dev/null \
        | sed -E 's/^>//; s|</file>$||' || true
} | sed -E 's|.*/||; s|\.svg$||' | LC_ALL=C sort -u > "$tmp/bundled"

missing=$(comm -23 "$tmp/referenced" "$tmp/bundled")
stale=$(comm -13 "$tmp/referenced" "$tmp/bundled")

for name in $stale; do
    echo "check-branding: note: bundled but unreferenced: $name"
done

if [ -n "$missing" ]; then
    echo "check-branding: icons referenced but NOT bundled:" >&2
    for name in $missing; do
        echo "  missing: $name" >&2
    done
    exit 1
fi

echo "check-branding: OK ($(wc -l < "$tmp/referenced") icon references, all bundled)"

#!/bin/sh
# Verify the Flatpak manifest uses the SoundFont pin from soundfont.lock.
set -eu

repo_root=$(unset CDPATH; cd -- "$(dirname -- "$0")/.." && pwd)
lock="$repo_root/build-aux/soundfont.lock"
flatpak="$repo_root/flatpak/top.vikasmi.Prelude.yml"

url=$(sed -n 's/.*"url": "\([^"]*\)".*/\1/p' "$lock")
sha=$(sed -n 's/.*"sha256": "\([^"]*\)".*/\1/p' "$lock")

if [ -z "$url" ] || [ -z "$sha" ]; then
    echo "check-soundfont: cannot read url/sha256 from $lock" >&2
    exit 1
fi

if ! grep -Fq "$url" "$flatpak"; then
    echo "check-soundfont: Flatpak manifest is missing the locked URL" >&2
    exit 1
fi

if ! grep -Fq "$sha" "$flatpak"; then
    echo "check-soundfont: Flatpak manifest is missing the locked sha256" >&2
    exit 1
fi

echo "check-soundfont: Flatpak source matches soundfont.lock"

#!/bin/sh
# Validate the desktop file and AppStream metainfo. Missing tools are skipped
# so the target also works in minimal local environments.
set -eu

desktop=${1:?desktop file}
metainfo=${2:?metainfo file}
status=0

if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$desktop" || status=1
else
    echo "check-metadata: desktop-file-validate not found, skipping" >&2
fi

if command -v appstreamcli >/dev/null 2>&1; then
    appstreamcli validate --no-net "$metainfo" || status=1
else
    echo "check-metadata: appstreamcli not found, skipping" >&2
fi

exit "$status"

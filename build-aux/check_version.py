#!/usr/bin/env python3
"""Fail loudly on version drift.

Single source of truth is Cargo.toml [package] version. Compares
meson.project_version() (passed as --meson-version) when provided.
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from pathlib import Path


def cargo_version(manifest: Path) -> str:
    return tomllib.loads(manifest.read_text())["package"]["version"]


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--manifest", type=Path, required=True)
    p.add_argument("--meson-version", default="")
    args = p.parse_args(argv)

    expected = cargo_version(args.manifest)
    problems = []
    if args.meson_version and args.meson_version != expected:
        problems.append(f"meson {args.meson_version} != Cargo {expected}")
    if problems:
        for prob in problems:
            print(f"check_version: version drift: {prob}", file=sys.stderr)
        return 1
    print(f"check_version: OK ({expected})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

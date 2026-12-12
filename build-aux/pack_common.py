"""Shared staging helpers for the platform pack scripts."""

from __future__ import annotations

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path


def _label() -> str:
    return Path(sys.argv[0]).stem


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    print(f"{_label()}: {' '.join(cmd)}", flush=True)
    return subprocess.run(cmd, check=True, **kw)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_sha256(path: Path) -> None:
    path.with_suffix(path.suffix + ".sha256").write_text(
        f"{sha256(path)}  {path.name}\n"
    )


def copy_binary(
    builddir: Path, dest: Path, names: tuple[str, ...] = ("prelude",)
) -> None:
    for name in names:
        src = builddir / "src" / name
        if src.is_file():
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(src, dest)
            return
    raise SystemExit(f"{_label()}: built binary missing under {builddir / 'src'}")


def copy_gresource(builddir: Path, dest: Path) -> None:
    src = builddir / "src" / "prelude.gresource"
    if not src.is_file():
        raise SystemExit(f"{_label()}: prelude.gresource missing")
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(src, dest)


def copy_soundfont(builddir: Path, dest_dir: Path) -> None:
    src = builddir / "data" / "GeneralUser-GS.sf2"
    if not src.is_file():
        raise SystemExit(
            f"{_label()}: GeneralUser-GS.sf2 missing (build data target first)"
        )
    dest_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy(src, dest_dir / "GeneralUser-GS.sf2")


def copy_licenses(src_root: Path, dest_dir: Path) -> None:
    dest_dir.mkdir(parents=True, exist_ok=True)
    for path in sorted((src_root / "data" / "licenses").glob("*.txt")):
        shutil.copy(path, dest_dir / path.name)


def copy_schema(builddir: Path, dest_dir: Path) -> Path:
    schemas = sorted((builddir / "data").glob("*.gschema.xml"))
    if not schemas:
        raise SystemExit(f"{_label()}: no .gschema.xml under {builddir / 'data'}")
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest = dest_dir / schemas[0].name
    shutil.copy(schemas[0], dest)
    return dest

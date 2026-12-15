# Prelude — current state

Prelude is a MIDI file player built with Rust, GTK4 and libadwaita. This file
describes the repository as it is today: entry points, file layout, build graph,
CI and the current upstream gaps. It is a map, not a specification; update it
when the layout or the build changes.

## Engineering principles

The current layout follows a few working principles:

- **Ownership before implementation.** If a standard tool, upstream project or
  designer owns the decision, use that owner instead of reimplementing it.
  Examples: `icotool` for ICO, GResource `alias` for the About icon,
  `gnome.post_install` for install caches, ruff/shellcheck/actionlint for lint.
- **Minimal project glue.** Code we own is limited to project-specific policy:
  artifact layout, version gates, 16 KB/APK checks. Android workarounds name the
  upstream gap and are removed when the upstream feature lands.
- **Single source only when it is real.** `Cargo.toml` owns the version;
  `build-aux/soundfont.lock` owns the SoundFont pin. Full-color, symbolic and
  adaptive launcher assets stay separate design inputs.
- **Layered build.** Meson orchestrates, Cargo compiles Rust, Pixiewood packages
  Android, and platform tools assemble the artifacts. CI calls the same Meson
  targets and `build-android.sh` as local builds.
- **Standard gates, fail loudly.** Clippy warnings, ruff, shellcheck,
  actionlint, version drift, hashes, metadata validation and APK alignment are
  checks, not conventions.
- **Verification before claims.** Run the local gate (`nix build`,
  `nix flake check`, relevant Meson target) and read CI logs before calling a
  change done.
- **Design decisions stay design.** GNOME HIG symbolic icons and Android
  adaptive foregrounds are authored assets, not generated from the full-color
  icon.
- **Commits are thematic and buildable.** Split by concern when the files allow
  it; keep interdependent build-file changes in one atomic commit.
- **Documentation is current state.** This file and the READMEs describe what
  exists now; resolved entries are removed rather than archived.
- **Releases are tag-based.** `master` validates CI; a published tag/release is
  what publishes artifacts. History moves forward without force-pushing master.

## Runtime entry points

- Desktop: `src/main.rs` calls `prelude::run()` in `src/lib.rs`.
- Android: `android/src/main.c` exposes `main()` and forwards to
  `prelude_android_main()` in `src/lib.rs`.
- Android activity:
  `android/android-java/top/vikasmi/prelude/PreludeActivity.java` calls the JNI
  bootstrap in `src/lib.rs` before GTK starts.
- `src/config.rs` reads build-time environment (`APP_ID`, `VERSION`,
  `PKGDATADIR`, …) and locates `prelude.gresource` / the SoundFont relative to
  the executable.

## Source map

- `src/` — the Rust application. `application.rs` owns GTK wiring and the 20 ms
  UI loop (reads transport state, never dispatches MIDI); `engine.rs` is the
  main-thread controller (parses MIDI, holds the view data and the synth worker
  lifecycle, sends transport commands); `sequencer.rs` is a dedicated dispatch
  thread that owns the event stream and transport state machine and sleeps until
  each event's deadline; `synth.rs` owns FluidSynth on a worker thread;
  `midi_view.rs` and `page_view.rs` are custom `GtkWidget`s; `config.rs` reads
  build metadata.
- `ui/` — Blueprint templates, CSS and GResource-bundled action icons.
- `data/` — installed metadata (`*.in`), hicolor icons and license texts.
- `branding/` — notes on the three independent launcher assets.
- `build-aux/` — Meson helpers, packaging scripts and the branding lint.
- `packaging/` — platform launchers/templates and the `pack-*` target
  definitions.
- `android/` — the Android platform shell (its own Meson project, Pixiewood
  manifest and build scripts).
- `po/` — gettext skeleton (`LINGUAS` / `POTFILES.in`).
- `flatpak/` — Flatpak manifest; Nix files at the root wrap Meson.

## Build graph

### Desktop

`meson.build` declares `gtk4 >= 4.14`, `libadwaita-1 >= 1.8` and
`fluidsynth >= 2.4`, compiles `ui/*.blp` with `blueprint-compiler`, and forwards
build metadata through `cargo_env` (`APP_ID`, `PKGDATADIR`, `VERSION`, …).

`src/meson.build` bundles the generated `.ui` files and icons with
`gnome.compile_resources` into an installed `prelude.gresource`, then runs
`build-aux/cargo_build.py` as the single Meson→Cargo seam. Cargo owns Rust
compilation; the target is `build_always_stale` because Meson cannot see Cargo's
dependency graph. `src/prelude.gresource.xml` aliases the full-color launcher
from `data/icons/...` into the bundle.

`data/meson.build` derives the desktop file, metainfo, GSettings schema and
D-Bus service from the `*.in` templates. It fetches the pinned GeneralUser GS
SoundFont with `build-aux/fetch_soundfont.py` (or `PRELUDE_SF2`) and installs
the license texts.

`po/meson.build` activates gettext only when at least one `.po` file exists.

`gnome.post_install()` runs on Linux and refreshes schemas, the icon cache and
the desktop database during `meson install`.

### Nix

`flake.nix` exposes the package, dev shell and `treefmt` checks. `package.nix`
drives the same Meson project with crates imported from `Cargo.lock` via
`rustPlatform.importCargoLock`, plus `cargoSetupHook`, and a release build. Its
`checkPhase` runs the Meson run_targets `cargo-test`, `cargo-clippy`,
`ruff-check`, `shellcheck`, `actionlint` and `check-soundfont`.

### Android

`android/pixiewood.xml` is the Pixiewood manifest. `android/meson.build`:

- configures `data/top.vikasmi.Prelude.metainfo.xml.in` into `app.metainfo.xml`
  (consumed by Pixiewood through `build://aarch64/app.metainfo.xml`);
- compiles `ui/*.blp` and bundles `prelude.gresource` for embedding;
- builds the Rust core as `libprelude.a` with
  `build-aux/cargo_build.py --mode lib`;
- links the C `main` shim as an Android application `.so` with FluidSynth, Oboe
  and libc++.

`android/build-android.sh` is the one-command flow: `env.sh`, Pixiewood revision
check, `patch_meson_cross.py`, `pixiewood prepare/generate`,
`apply-android-patches.sh`, `stage-pkgconfig.sh`, `build-fluidsynth.sh`,
`pixiewood build`, release signing and APK verification.

### Packaging

`meson compile -C builddir pack-linux/pack-windows/pack-macos` builds the
release artifacts. The scripts in `build-aux/` stage the build tree and call the
platform tools:

- Linux: `linuxdeploy` + GTK plugin → `Prelude<version>-linux-x64.AppImage`.
- Windows: prefix tree, `ldd` DLL harvest, pixbuf loaders, `rsvg-convert` +
  `icotool` ICO, zip, optional Inno Setup installer.
- macOS: `.app` layout, `dylibbundler`, loader cache, `.icns`, DMG.

Artifact names and `-Dversion_suffix=` are decided in `packaging/meson.build`;
CI only runs the targets and uploads the files.

## Commands that exist

```bash
nix develop
nix build
nix flake check
nix fmt

meson setup builddir --prefix="$PWD/.prefix"
meson compile -C builddir
meson install -C builddir
meson compile -C builddir cargo-clippy
meson compile -C builddir cargo-test
meson compile -C builddir cargo-fmt-check
meson compile -C builddir ruff-check
meson compile -C builddir shellcheck
meson compile -C builddir actionlint
meson compile -C builddir check-soundfont
meson compile -C builddir check-branding
meson compile -C builddir check-metadata
meson compile -C builddir pack-linux

cd android && source ./env.sh && ./build-android.sh
```

Cargo is normally reached through Meson or Nix; `cargo generate-lockfile` is the
direct Cargo command used when `Cargo.toml` changes.

## CI

- `.github/workflows/build.yml` — matrix of Windows (MSYS2 UCRT64), Ubuntu 26.04
  and macOS. Installs dependencies, configures Meson with `--buildtype=release`,
  compiles, runs `check-branding`, validates desktop metadata on Linux, runs
  `pack-*`, uploads artifacts. It also supports `workflow_call`.
- `.github/workflows/nix.yml` — `nix flake check` (flake evaluation + treefmt
  formatting) then `nix build` (which runs `cargo-test`, `cargo-clippy`,
  `ruff-check`, `shellcheck`, `actionlint` and `check-soundfont` in
  `checkPhase`). This is the strictest gate.
- `.github/workflows/android.yml` — clones Pixiewood at the locked revision,
  installs JDK 17, Rust `aarch64-linux-android`, SDK platform 36, build-tools
  36.0.0 and NDK 27.2.12479018, runs `android/build-android.sh`, and uploads the
  APK + sha256.
- `.github/workflows/release.yml` — reuses `build.yml` and `android.yml` and
  uploads their artifacts to the GitHub Release.
- `.github/workflows/supply-chain.yml` — weekly
  `cargo deny check advisories licenses sources`; also available through
  `workflow_dispatch`.
- `.github/workflows/update-flake.yml` — monthly `nix flake update` +
  `nix flake check`, then a `flake.lock` pull request; also available through
  `workflow_dispatch`.
- `.github/dependabot.yml` — weekly Cargo updates (minor/patch grouped) and
  monthly GitHub Actions updates.

All third-party actions in the workflows are pinned to commit SHAs. `build.yml`,
`nix.yml` and `android.yml` run on pull requests and on pushes to `master` only,
so dependency and feature branches do not run twice. `build.yml` does not run
clippy or tests; `nix.yml` does. There is no CI smoke run of the packaged
artifacts.

## Gates and lints

- Clippy: `cargo clippy --offline -- -D warnings` via
  `meson compile cargo-clippy`; `package.nix` uses the release profile.
- Cargo lints: `unwrap_used` and `expect_used` are denied in `Cargo.toml`.
- Rust formatting: `cargo fmt --all --check` via `cargo-fmt-check`, and
  `rustfmt` through treefmt.
- `check-branding` (`build-aux/check-branding.sh`): XML validity, symbolic icon
  size/monochrome rules, adaptive-icon 108dp viewport, GResource alias, and
  icon-name coverage between `ui/*.blp` / `src/*.rs` and
  `prelude.gresource.xml`.
- `check-metadata` (`meson compile check-metadata`, Linux): runs
  `desktop-file-validate` and `appstreamcli validate --no-net` on the configured
  build-tree files; missing tools are skipped.
- Version drift: `build-aux/check_version.py` compares `Cargo.toml` with
  `meson.project_version()` at Meson setup.
- Python: `ruff check` via `meson compile ruff-check` (`ruff.toml`).
- Shell: `shellcheck` via `meson compile shellcheck`.
- Workflows: `actionlint` via `meson compile actionlint`
  (`.github/actionlint.yaml`).
- SoundFont pin: `build-aux/soundfont.lock`; `check-soundfont` verifies the
  Flatpak manifest matches it.
- Scheduled supply chain: `cargo deny check advisories licenses sources`
  (`deny.toml`); dependency updates come from Dependabot and the monthly
  `flake.lock` PR.
- treefmt/Nix: `nixfmt`, `rustfmt`, `taplo`, `mdformat`, `muon`, `yamlfmt`,
  `xmllint`, `prettier` (CSS only) and `blueprint-compiler format`.
- Linux CI: `desktop-file-validate` and `appstreamcli validate --no-net`.
- Android: version check at Meson setup, Pixiewood revision lock, manifest patch
  check, `aapt dump badging`, required `.so`/SoundFont/license checks,
  `zipalign -c -P 16 4`, and ELF LOAD 16 KB alignment.

The project currently has no automated tests; `cargo test` compiles the test
harness and runs zero tests.

## Branding assets

Three independent design assets; none is derived from another:

- `data/icons/hicolor/scalable/apps/top.vikasmi.Prelude.svg` — full-color
  launcher.
- `data/icons/hicolor/symbolic/apps/top.vikasmi.Prelude-symbolic.svg` — 16×16
  monochrome symbolic launcher.
- `android/data/ic_launcher_foreground.xml` — Android adaptive-icon foreground
  (108dp canvas); the background color is in `android/pixiewood.xml`.

The About dialog uses the full-color launcher through a GResource alias.
Package-time rasters are rendered by the pack scripts; the Windows ICO uses
`rsvg-convert` + `icotool`. See `branding/README.md`.

## Android implementation notes

- arm64 only (`pixiewood.xml`, real devices). `PRELUDE_RELEASE=1` selects the
  release profile, Gradle `assembleRelease`, and debug-keystore signing.
- The SF2 is a normal data install; Pixiewood copies it into APK assets and
  `PreludeActivity` materializes it in `filesDir`. Rust loads it by path, same
  as desktop.
- `fontconfig` is configured with `-Dfontconfig:tests=disabled`; its test suite
  is not built.
- `stage-pkgconfig.sh` stages the build tree's `-uninstalled.pc` files for
  Cargo's `-sys` crates. The staged files keep absolute build-tree paths, so
  `PKG_CONFIG_SYSROOT_DIR` stays unset.
- `apply-android-patches.sh` installs `PreludeActivity` and points the generated
  manifest at it; Pixiewood regenerates the Gradle project on every `generate`.
- `build-android.sh` verifies the APK: package id, required native libraries,
  SF2 and license assets, zip alignment and ELF LOAD alignment.

## Current upstream gaps and local workarounds

These are the existing seams; each has a removal condition.

| Local piece                        | Upstream gap                                                     | Delete when                                    |
| ---------------------------------- | ---------------------------------------------------------------- | ---------------------------------------------- |
| `android/patch_meson_cross.py`     | Pixiewood has no compiler-launcher option for its cross template | `prepare` supports a launcher                  |
| `android/apply-android-patches.sh` | Pixiewood regenerates the manifest and has no activity hook      | `pixiewood.xml` can declare the activity       |
| `android/stage-pkgconfig.sh`       | Pixiewood does not install target pkg-config files               | Pixiewood provides a sysroot `.pc` set         |
| `android/copy_android_libs.py`     | Pixiewood has no manifest field for extra prebuilt libraries     | the manifest can list extra `.so` files        |
| `android/build-fluidsynth.sh`      | Pixiewood's wrap set has no FluidSynth/Oboe                      | wraps exist upstream                           |
| `build-aux/cargo_build.py`         | Meson has no Cargo integration                                   | Meson tracks Cargo output directly             |
| `build-aux/check_version.py`       | the Android Meson project cannot read `Cargo.toml`               | version is generated from one shared source    |
| `build-aux/fetch_soundfont.py`     | Meson has no portable download+hash for a data file              | the SoundFont comes from a shared source input |

`pack_*.py` are project-specific artifact assembly, not replacements for a
standard tool: linuxdeploy, dylibbundler and Inno Setup do the heavy lifting.

## External facts

- The project is GPL-3.0-only; the license texts in `data/licenses/` ship with
  the artifacts.
- Dependencies: GTK >= 4.14, libadwaita >= 1.8, FluidSynth >= 2.4 (system),
  Meson >= 1.4 (Android project: >= 1.9).
- GeneralUser GS 2.0.3 is pinned in `build-aux/soundfont.lock`;
  `fetch_soundfont.py` and `package.nix` read it, and `check-soundfont` verifies
  the Flatpak manifest.
- Desktop target: Linux with an audio output; the bundle needs no ALSA
  sequencer, external MIDI output does.
- Android 15+ requires 16 KB-compatible native code; the build checks it.
- `TODOS.md` tracks deferred work.

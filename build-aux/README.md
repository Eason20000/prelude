# build-aux

Helpers invoked by Meson, CI or the Android build. Each script keeps its
contract in its docstring; this file is the index.

| Script                | Invoked by                                | Purpose                                                                                       |
| --------------------- | ----------------------------------------- | --------------------------------------------------------------------------------------------- |
| `cargo_build.py`      | `src/meson.build`, `android/meson.build`  | Run `cargo build` with the target/profile Meson selected and copy the artifact to `@OUTPUT@`. |
| `check_version.py`    | root `meson.build`, `android/meson.build` | Compare `Cargo.toml` with `meson.project_version()`.                                          |
| `version.py`          | root `meson.build`                        | Print the version from `Cargo.toml`.                                                          |
| `release_date.py`     | root `meson.build`, `android/meson.build` | Print `SOURCE_DATE_EPOCH` (or today) as `YYYY-MM-DD`.                                         |
| `fetch_soundfont.py`  | `data/meson.build`, `android/meson.build` | Download/verify GeneralUser GS, or copy `PRELUDE_SF2`.                                        |
| `check-branding.sh`   | `meson compile check-branding`            | Lint the launcher assets and icon references.                                                 |
| `check-metadata.sh`   | `meson compile check-metadata`            | Validate the desktop file and AppStream metainfo (Linux).                                     |
| `check-soundfont.sh`  | `meson compile check-soundfont`           | Verify the Flatpak manifest matches `soundfont.lock`.                                         |
| `pack_common.py`      | imported by the pack scripts              | Shared staging helpers (binary, gresource, SoundFont, licenses, schema, sha256).              |
| `pack_linux.py`       | `meson compile pack-linux`                | Assemble the AppDir and run linuxdeploy.                                                      |
| `pack_windows.py`     | `meson compile pack-windows`              | Stage the prefix tree, DLLs, loaders and ICO; zip and optional installer.                     |
| `pack_macos.py`       | `meson compile pack-macos`                | Assemble the `.app`, bundle dylibs/loaders, render the `.icns`, create the DMG.               |
| `prelude_inno.iss.in` | `pack_windows.py --installer`             | Inno Setup template.                                                                          |
| `dist-vendor.sh`      | `meson dist`                              | Vendor Cargo dependencies into the dist tarball.                                              |

Packaging targets live in `packaging/meson.build`. Artifact names are decided
there; CI runs the targets and uploads the files.

`meson compile ruff-check` and `meson compile shellcheck` lint the Python and
shell code when `ruff` / `shellcheck` are on PATH. `meson compile actionlint`
checks the GitHub Actions workflows.

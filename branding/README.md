# Branding assets

The launcher artwork is three separate design assets. They are not derived from
one another; update each one deliberately when the artwork changes.

- `data/icons/hicolor/scalable/apps/top.vikasmi.Prelude.svg` — full-color
  launcher icon, installed into the hicolor theme and aliased into the GResource
  bundle for the About dialog.
- `data/icons/hicolor/symbolic/apps/top.vikasmi.Prelude-symbolic.svg` — symbolic
  launcher: 16×16, monochrome, simplified for small sizes.
- `android/data/ic_launcher_foreground.xml` — Android adaptive-icon foreground:
  108dp canvas, drawn for the launcher safe zone. The background color is set in
  `android/pixiewood.xml`.

The current artwork is a placeholder.

Package-time rasters are rendered from the full-color SVG by the pack scripts:

- Linux AppImage PNG: `pack_linux.py`
- macOS `.icns`: `pack_macos.py`
- Windows `.ico`: `pack_windows.py`, via `rsvg-convert` + `icotool`

`meson compile check-branding` validates that the SVG/AVD files parse, that the
symbolic icon is 16×16 and monochrome, that the adaptive foreground uses the
108dp viewport, and that every icon name used in `ui/*.blp` / `src/*.rs` is
present in the GResource bundle.

When adding a UI icon, put it under `ui/icons/scalable/<context>/`, list it in
`src/prelude.gresource.xml`, and run the check.

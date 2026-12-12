# macOS bundle plist derived from the same APP_ID/VERSION (pack_macos.py
# consumes the build-tree file).
plist_conf = configuration_data()
plist_conf.set('APP_ID', application_id)
plist_conf.set('VERSION', version)
info_plist = configure_file(
    input: 'macos/Info.plist.in',
    output: 'Info.plist',
    configuration: plist_conf,
)

version_suffix = get_option('version_suffix')
pack_windows = custom_target(
    'pack-windows',
    input: [desktop_out, metainfo_out, gschema_out],
    depends: [cargo_bin, resources, soundfont],
    build_by_default: false,
    console: true,
    output: 'prelude@0@-windows-x64.zip'.format(version_suffix),
    command: [
        python3,
        meson.project_source_root() / 'build-aux/pack_windows.py',
        '--builddir', meson.project_build_root(),
        '--source-root', meson.project_source_root(),
        '--stage', meson.project_build_root() / 'stage-win',
        '--output', meson.project_build_root() / '@OUTPUT@',
        '--version', version,
        # Single argument: a separate "--version-suffix -v1.2.0" pair makes
        # argparse treat the leading dash as a new option and fail with
        # "expected one argument".
        '--version-suffix='
        + version_suffix,
    ]
    + (get_option('installer') ? ['--installer'] : []),
)
pack_linux = custom_target(
    'pack-linux',
    input: [desktop_out, metainfo_out, gschema_out],
    depends: [cargo_bin, resources, soundfont],
    build_by_default: false,
    console: true,
    output: 'Prelude@0@-linux-x64.AppImage'.format(version_suffix),
    command: [
        python3,
        meson.project_source_root() / 'build-aux/pack_linux.py',
        '--builddir', meson.project_build_root(),
        '--source-root', meson.project_source_root(),
        '--output', meson.project_build_root() / '@OUTPUT@',
    ]
    + (get_option('fetch_external') ? ['--fetch-external'] : []),
)
pack_macos = custom_target(
    'pack-macos',
    input: [desktop_out, metainfo_out, gschema_out],
    depends: [cargo_bin, resources, soundfont],
    build_by_default: false,
    console: true,
    output: 'Prelude@0@-macos-arm64.dmg'.format(version_suffix),
    command: [
        python3,
        meson.project_source_root() / 'build-aux/pack_macos.py',
        '--builddir', meson.project_build_root(),
        '--source-root', meson.project_source_root(),
        '--output', meson.project_build_root() / '@OUTPUT@',
        '--version', version,
    ],
)

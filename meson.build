project(
    'prelude',
    'rust',
    version: '0.2.0',
    license: 'GPL-3.0-only',
    meson_version: '>= 1.4',
)

i18n = import('i18n')
gnome = import('gnome')

dependency('gtk4', version: '>= 4.14')
dependency('libadwaita-1', version: '>= 1.8')
# Conservative floor: GeneralUser GS recommends 2.3+, 2.4 fixes the default
# effects and several SoundFont rendering bugs. Cargo's build.rs probes the
# same module for the actual link flags.
dependency('fluidsynth', version: '>= 2.4')

cargo = find_program('cargo', required: true)
python3 = find_program('python3', required: true)
blueprint_compiler = find_program('blueprint-compiler', required: true)

# i18n switch: merge/gettext wiring activates with the first .po file.
# Until then the plain configure+install path is used, so no platform pays
# for msgfmt/ITS tooling it doesn't use yet.
have_po = run_command(
    python3,
    '-c', 'import pathlib, sys; print(len(list(pathlib.Path(sys.argv[1]).glob("*.po"))))',
    meson.project_source_root() / 'po',
    check: true,
).stdout().strip() != '0'

# Single source of truth: Cargo.toml [package] version. Meson project()
# cannot run commands, so the literal above must match; the assert below
# fails loudly at setup time instead of shipping drift.
cargo_version = run_command(
    python3,
    meson.project_source_root() / 'build-aux/version.py',
    check: true,
).stdout().strip()
assert(
    cargo_version == meson.project_version(),
    'version drift: meson.build @0@ vs Cargo.toml @1@'.format(
        meson.project_version(),
        cargo_version,
    ),
)
version = meson.project_version()

# App-id: one definition, derived everywhere (desktop/service/schema/icons).
# development profile appends .Devel so dev and release installs coexist
# (Loupe pattern); explicit -Dapp_id_suffix= wins when non-empty.
base_id = 'top.vikasmi.Prelude'
if get_option('app_id_suffix') != ''
    application_id = base_id + get_option('app_id_suffix')
elif get_option('profile') == 'development'
    application_id = base_id + '.Devel'
else
    application_id = base_id
endif

prefix = get_option('prefix')
bindir = prefix / get_option('bindir')
localedir = prefix / get_option('localedir')
datadir = prefix / get_option('datadir')
pkgdatadir = datadir / meson.project_name()
gettext_package = meson.project_name()
# Release date for metainfo <release>: SOURCE_DATE_EPOCH when set
# (reproducible CI), else today. Never hand-edited in data/.
release_date = run_command(
    python3,
    meson.project_source_root() / 'build-aux/release_date.py',
    check: true,
).stdout().strip()

cargo_target_dir = meson.project_build_root() / 'cargo-target'
cargo_home = meson.project_build_root() / 'cargo-home'
cargo_manifest = meson.project_source_root() / 'Cargo.toml'
cargo_build_helper = meson.project_source_root() / 'build-aux/cargo_build.py'
cargo_env = [
    'CARGO_HOME=' + cargo_home,
    'CARGO_TARGET_DIR=' + cargo_target_dir,
    'APP_ID=' + application_id,
    'PKGDATADIR=' + pkgdatadir,
    'VERSION=' + version,
    'GETTEXT_PACKAGE=' + gettext_package,
    'LOCALEDIR=' + localedir,
]

# Blueprint ui/*.blp -> build-root/*.ui. One explicit single-output target per
# file keeps ninja dependencies precise; the generated files land in the build
# root, where src/meson.build picks them up via source_dir.
window_ui = custom_target(
    'window-ui',
    input: files('ui/window.blp'),
    output: 'window.ui',
    command: [blueprint_compiler, 'compile', '--output', '@OUTPUT@', '@INPUT@'],
)
port_settings_ui = custom_target(
    'port-settings-ui',
    input: files('ui/port_settings.blp'),
    output: 'port_settings.ui',
    command: [blueprint_compiler, 'compile', '--output', '@OUTPUT@', '@INPUT@'],
)
blueprints = [window_ui, port_settings_ui]

subdir('data')
subdir('po')
subdir('src')
subdir('packaging')

# Lint/test entry points shared by local, Nix checkPhase and CI
# (Rnote pattern): one spelling everywhere.
if get_option('tests')
    clippy_args = ['clippy', '--offline', '--manifest-path', cargo_manifest]
    if get_option('buildtype') == 'release'
        clippy_args += ['--release']
    endif
    clippy_args += ['--', '--deny', 'warnings']
    ruff = find_program('ruff', required: false)
    if ruff.found()
        run_target(
            'ruff-check',
            command: [
                ruff,
                'check',
                '--config', meson.project_source_root() / 'ruff.toml',
                meson.project_source_root() / 'build-aux',
                meson.project_source_root() / 'android',
            ],
        )
    endif
    shellcheck = find_program('shellcheck', required: false)
    if shellcheck.found()
        run_target(
            'shellcheck',
            command: [
                shellcheck,
                meson.project_source_root() / 'android/build-android.sh',
                meson.project_source_root() / 'android/env.sh',
                meson.project_source_root() / 'android/apply-android-patches.sh',
                meson.project_source_root() / 'android/build-fluidsynth.sh',
                meson.project_source_root() / 'android/stage-pkgconfig.sh',
                meson.project_source_root() / 'build-aux/check-branding.sh',
                meson.project_source_root() / 'build-aux/check-metadata.sh',
                meson.project_source_root() / 'build-aux/check-soundfont.sh',
                meson.project_source_root() / 'build-aux/dist-vendor.sh',
                meson.project_source_root() / 'packaging/appimage/AppRun',
                meson.project_source_root() / 'packaging/macos/Prelude',
            ],
        )
    endif
    actionlint = find_program('actionlint', required: false)
    if actionlint.found()
        run_target(
            'actionlint',
            command: [
                actionlint,
                '-config-file', meson.project_source_root() / '.github/actionlint.yaml',
                meson.project_source_root() / '.github/workflows/android.yml',
                meson.project_source_root() / '.github/workflows/build.yml',
                meson.project_source_root() / '.github/workflows/nix.yml',
                meson.project_source_root() / '.github/workflows/release.yml',
            ],
        )
    endif
    run_target(
        'check-soundfont',
        command: [
            find_program('sh'),
            meson.project_source_root() / 'build-aux/check-soundfont.sh',
        ],
    )
    run_target(
        'cargo-fmt-check',
        command: [
            cargo,
            'fmt',
            '--all',
            '--check',
            '--manifest-path', cargo_manifest,
        ],
        env: cargo_env,
    )
    run_target(
        'cargo-test',
        command: [cargo, 'test', '--offline', '--manifest-path', cargo_manifest],
        env: cargo_env,
    )
    run_target(
        'cargo-clippy',
        command: [cargo] + clippy_args,
        env: cargo_env,
    )
endif

meson.add_dist_script(
    'build-aux/dist-vendor.sh',
    meson.project_build_root() / 'meson-dist' / meson.project_name()
    + '-'
    + version,
    meson.project_source_root(),
)

# Branding governance as a build target so CI and local share one spelling.
branding_check = run_target(
    'check-branding',
    command: [
        find_program('sh'),
        meson.project_source_root() / 'build-aux/check-branding.sh',
    ],
)

if host_machine.system() == 'linux'
    run_target(
        'check-metadata',
        command: [
            find_program('sh'),
            meson.project_source_root() / 'build-aux/check-metadata.sh',
            desktop_out,
            metainfo_out,
        ],
    )
endif

# Version drift gate for files Meson cannot generate from Cargo.toml.
run_command(
    python3,
    meson.project_source_root() / 'build-aux/check_version.py',
    '--manifest', cargo_manifest,
    '--meson-version', version,
    check: true,
)

# Portable packaging entries are defined in packaging/meson.build:
# meson compile pack-windows/pack-linux/pack-macos. Artifact file names
# (including the release -Dversion_suffix=) are decided there, not in CI.

# Single install-time cache refresh, on the platform that installs a
# freedesktop tree. Windows/macOS artifacts are staged by the pack scripts.
if host_machine.system() == 'linux'
    gnome.post_install(
        gtk_update_icon_cache: true,
        update_desktop_database: true,
        glib_compile_schemas: true,
    )
endif

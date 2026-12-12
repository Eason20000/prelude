# Meson is the primary build system (see meson.build); Nix only provides the
# dependencies and drives `meson setup/compile/install`. The Rust side is
# still compiled by Cargo, with vendored crates supplied via `cargoDeps`.
{
  self,
  lib,
  stdenv,
  rustPlatform,
  cargo,
  rustc,
  clippy,
  meson,
  ninja,
  pkg-config,
  python3,
  wrapGAppsHook4,
  blueprint-compiler,
  desktop-file-utils,
  glib,
  gtk4,
  libadwaita,
  libxml2,
  ruff,
  shellcheck,
  actionlint,
  alsa-lib,
  fluidsynth,
  fetchurl,
}:

let
  cargoToml = lib.importTOML (self + "/Cargo.toml");
  generalUserGs = fetchurl {
    url = "https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/684543d5e5efaef08d02be50dcda8d552478fa60/GeneralUser-GS.sf2";
    sha256 = "9575028c7a1f589f5770fccc8cff2734566af40cd26ed836944e9a5152688cfe";
  };
in
stdenv.mkDerivation {
  pname = cargoToml.package.name;
  version = cargoToml.package.version;

  src = self;

  cargoDeps = rustPlatform.fetchCargoVendor {
    inherit (cargoToml.package) version;
    pname = cargoToml.package.name;
    src = self;
    hash = "sha256-RnDB4HcxMSAciZrlD8DlLe4yzh4On84cMcDI9dGOVQI=";
  };

  nativeBuildInputs = [
    meson
    ninja
    pkg-config
    wrapGAppsHook4
    blueprint-compiler
    desktop-file-utils
    glib
    gtk4
    libxml2
    ruff
    shellcheck
    actionlint
    rustPlatform.cargoSetupHook
    cargo
    rustc
    clippy
    # Explicit: Meson run_command helpers (version.py etc.) need it even
    # though meson itself pulls in a Python transitively.
    python3
  ];
  buildInputs = [
    gtk4
    libadwaita
    alsa-lib
    fluidsynth
  ];

  preBuild = ''
    export PRELUDE_SF2=${generalUserGs}
  '';

  doCheck = true;

  # Meson defaults to a plain (debug) build; ship an optimized binary.
  mesonBuildType = "release";

  checkPhase = ''
    runHook preCheck
    meson compile -C . cargo-test
    meson compile -C . cargo-clippy
    meson compile -C . ruff-check
    meson compile -C . shellcheck
    meson compile -C . actionlint
    runHook postCheck
  '';

  meta = {
    description = "A MIDI file player built with GTK4 and libadwaita";
    license = lib.licenses.gpl3Only;
    mainProgram = "prelude";
    platforms = lib.platforms.linux;
  };
}

{ lib, rustPlatform, pkg-config, libcosmicAppHook, pop-launcher }:

rustPlatform.buildRustPackage {
  pname = "aerospace-applets";
  version = "0.1.0";
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.difference (lib.fileset.unions [ ../../Cargo.toml ../../Cargo.lock ../../crates ]) ../../crates/AGENTS.md;
  };
  cargoHash = "sha256-t+fUXIGqvegIKg8/knYQPfftaKBQ1W4bK+2HasKnLKo=";
  nativeBuildInputs = [ pkg-config libcosmicAppHook ];
  postInstall = ''
    for p in aero-start:AeroStart aero-tasks:AeroTasks aero-show-desktop:AeroShowDesktop aero-clock:AeroClock; do
      install -Dm644 "crates/''${p%%:*}/data/com.aerospace.''${p#*:}.desktop" "$out/share/applications/com.aerospace.''${p#*:}.desktop"
    done
  '';
  preFixup = ''libcosmicAppWrapperArgs+=(--suffix PATH : "${lib.makeBinPath [ pop-launcher ]}")'';
  meta = {
    description = "Out-of-tree Windows 7 Aero COSMIC applets (aero-start, aero-tasks, aero-clock, aero-show-desktop)";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}

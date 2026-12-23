{
  lib,
  rustPlatform,
  pkg-config,
  libcosmicAppHook,
  pop-launcher,
}:

rustPlatform.buildRustPackage {
  pname = "aerospace-applets";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.difference (lib.fileset.unions [
      ../../Cargo.toml
      ../../Cargo.lock
      ../../crates
    ]) ../../crates/AGENTS.md;
  };

  cargoHash = "sha256-J3sQIi5OFE6Xrn8t0/5dKH0I6ZWbPmuGZtiW9by6Z7w=";

  nativeBuildInputs = [
    pkg-config
    libcosmicAppHook
  ];
  postInstall = ''
    install -Dm644 crates/aero-start/data/com.aerospace.AeroStart.desktop \
      "$out/share/applications/com.aerospace.AeroStart.desktop"
    install -Dm644 crates/aero-tasks/data/com.aerospace.AeroTasks.desktop \
      "$out/share/applications/com.aerospace.AeroTasks.desktop"
    install -Dm644 crates/aero-show-desktop/data/com.aerospace.AeroShowDesktop.desktop \
      "$out/share/applications/com.aerospace.AeroShowDesktop.desktop"
    install -Dm644 crates/aero-clock/data/com.aerospace.AeroClock.desktop \
      "$out/share/applications/com.aerospace.AeroClock.desktop"
  '';

  preFixup = ''
    libcosmicAppWrapperArgs+=(
      --suffix PATH : "${lib.makeBinPath [ pop-launcher ]}"
    )
  '';

  meta = {
    description = "Out-of-tree Windows 7 Aero COSMIC applets (aero-start, aero-tasks, aero-clock, aero-show-desktop)";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}

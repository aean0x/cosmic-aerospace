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
  postConfigure = ''
    iced_file=$(find "$NIX_BUILD_TOP" -path '*/tiny_skia/src/window/compositor.rs' | head -n 1)
    [ -n "$iced_file" ] || { echo "ERROR: could not locate vendored iced crate under $NIX_BUILD_TOP" >&2; exit 1; }
    iced_root="''${iced_file%/tiny_skia/src/window/compositor.rs}"
    chmod -R u+w "$iced_root"
    patch -d "$iced_root" -p1 < ${../../patches/cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage.patch}
    find "$iced_root" -maxdepth 2 -name .cargo-checksum.json -exec sh -c 'chmod u+w "$1" && printf "{\"files\":{}}" > "$1"' _ {} \;
    [ -f "$iced_root/../.cargo-checksum.json" ] && chmod u+w "$iced_root/../.cargo-checksum.json" && printf '{"files":{}}' > "$iced_root/../.cargo-checksum.json" || true
  '';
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

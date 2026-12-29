{ lib, rustPlatform, pkg-config, libcosmicAppHook, pop-launcher, wl-clipboard, coreutils }:

let
  manifestData = builtins.fromTOML (builtins.readFile ../../packaging/manifest.toml);
  patchData = builtins.fromTOML (builtins.readFile ../../packaging/patches.toml);
  aeroApplets =
    let found = builtins.filter (c: c.name == "aero-applets") patchData.components;
    in if found == [ ] then throw "packaging/patches.toml: missing component aero-applets" else builtins.head found;
  vendoredPatches = subdir:
    map (p: ../../patches + "/${p}")
      (lib.concatMap (v:
        if v.project == "libcosmic" && (v.subdir or "") == subdir then (v.patches or [ ]) else [ ])
        (aeroApplets.vendored or [ ]));
  icedPatches = vendoredPatches "iced";
  libcosmicPatches = vendoredPatches "";
in
rustPlatform.buildRustPackage {
  pname = "aerospace-applets";
  version = "0.1.0";
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.difference (lib.fileset.unions [ ../../Cargo.toml ../../Cargo.lock ../../crates ]) ../../crates/AGENTS.md;
  };
  cargoHash = "sha256-Aon8ieFi29T3ncnHLVAxptH2BuND/IurXGnCRGdsbTQ=";
  nativeBuildInputs = [ pkg-config libcosmicAppHook ];
  postConfigure = ''
    ${(import ../lib/iced-patch.nix { inherit lib; }).applyIcedPatches icedPatches}
    # Create layer surfaces before libcosmic applies live-settings blur, so the
    # blur request finds the surface instead of logging "Failed to find surface".
    lc=$(find "$NIX_BUILD_TOP" -type d -name 'libcosmic-*' -path '*vendor*' | head -n 1)
    [ -n "$lc" ] || { echo "ERROR: vendored libcosmic not found" >&2; exit 1; }
    chmod -R u+w "$lc"
    ${lib.concatMapStringsSep "\n" (p: ''patch -d "$lc" -p1 < ${p}'') libcosmicPatches}
    if [ -f "$lc/.cargo-checksum.json" ]; then
      chmod u+w "$lc/.cargo-checksum.json"
      printf '%s' '{"files":{}}' > "$lc/.cargo-checksum.json"
    fi
  '';
  postInstall = ''
    ${lib.concatMapStringsSep "\n" (a:
      ''install -Dm644 "${a.desktop}" "$out/share/applications/${a.id}.desktop"'')
      manifestData.applets}
  '';
  preFixup = ''libcosmicAppWrapperArgs+=(--suffix PATH : "${lib.makeBinPath [ pop-launcher wl-clipboard coreutils ]}")'';
  meta = {
    description = "Out-of-tree Windows 7 Aero COSMIC applets (aero-start, aero-tasks, aero-clock, aero-show-desktop, aero-workspaces, aero-clipboard)";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}

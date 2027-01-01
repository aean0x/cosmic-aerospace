{ lib, rustPlatform, pkg-config, libcosmicAppHook, libgbm, patchelf, pop-launcher, wl-clipboard, coreutils }:

let
  manifestData = builtins.fromTOML (builtins.readFile ../../packaging/manifest.toml);
  patches = import ../lib/patches.nix { inherit lib; root = ../..; };
  icedPatches = patches.vendoredPatches "aero-applets" "libcosmic" "iced";
  libcosmicPatches = patches.vendoredPatches "aero-applets" "libcosmic" "";
in
rustPlatform.buildRustPackage {
  pname = "aerospace-applets";
  version = manifestData.package_version;
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.difference (lib.fileset.unions [ ../../Cargo.toml ../../Cargo.lock ../../crates ]) ../../crates/AGENTS.md;
  };
  cargoHash = "sha256-MWFXoOBnWdTb/bUnpQ9IOFsoghShn/QaEIyaimIxzRg=";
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
  # libgbm is dlopen()ed by aero-common screencopy. Put it on the binaries' RUNPATH rather than
  # in the wrapper's LD_LIBRARY_PATH, which child processes (launched apps) would inherit.
  postFixup = ''
    for b in "$out/bin/".*-wrapped; do
      patchelf --add-rpath "${lib.getLib libgbm}/lib" "$b"
    done
  '';
  preFixup = ''libcosmicAppWrapperArgs+=(--suffix PATH : "${lib.makeBinPath [ pop-launcher wl-clipboard coreutils ]}")'';
  meta = {
    description = "Out-of-tree Windows 7 Aero COSMIC applets (aero-start, aero-tasks, aero-clock, aero-show-desktop, aero-workspaces, aero-clipboard)";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}

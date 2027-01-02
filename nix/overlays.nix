final: prev:
let
  patches = import ./lib/patches.nix { inherit (final) lib; root = ./..; };
  icedPatch = import ./lib/iced-patch.nix { inherit (final) lib; };
  inherit (patches) componentPatches vendoredPatches;
  applyVendoredLibcosmic = name: patches: ''
    lc=$(find "$NIX_BUILD_TOP"/${name}-*-vendor -maxdepth 2 -type d -name 'libcosmic-*' | head -n 1)
    [ -n "$lc" ] && [ -d "$lc" ] || { echo "ERROR: could not locate vendored libcosmic crate under $NIX_BUILD_TOP" >&2; exit 1; }
    chmod -R u+w "$lc"
    ${final.lib.concatMapStringsSep "\n" (p: ''patch -d "$lc" -p1 < ${p}'') patches}
    [ -f "$lc/.cargo-checksum.json" ] && printf '{"files":{}}' > "$lc/.cargo-checksum.json" || true
  '';
  patchVendoredLibcosmic = name: patches: pkg: pkg.overrideAttrs (old: {
    postConfigure = (old.postConfigure or "") + applyVendoredLibcosmic name patches;
  });
  patchVendoredCrate = crate: patches: pkg: pkg.overrideAttrs (old: {
    postConfigure = (old.postConfigure or "") + ''
      c=$(find "$NIX_BUILD_TOP" -maxdepth 4 -type d -name '${crate}-[0-9]*' -path '*-vendor/*' | head -n 1)
      [ -n "$c" ] && [ -d "$c" ] || { echo "ERROR: could not locate vendored crate ${crate}" >&2; exit 1; }
      chmod -R u+w "$c"
      ${final.lib.concatMapStringsSep "\n" (p: ''patch -d "$c" -p1 < ${p}'') patches}
      [ -f "$c/.cargo-checksum.json" ] && printf '{"files":{}}' > "$c/.cargo-checksum.json" || true
    '';
  });
in
{
  aero-glass-assets = final.callPackage ./pkgs/aero-glass-assets.nix { };
  atp-assets = final.callPackage ./pkgs/atp-assets.nix { };
  aero-applets = final.callPackage ./pkgs/aero-applets.nix { };
  aerospace-src = final.callPackage ./pkgs/aerospace-src.nix { };
  openxplorer = final.callPackage ./pkgs/openxplorer.nix { patches = componentPatches "openxplorer"; };

  cosmic-session = prev.cosmic-session.overrideAttrs (old: {
    postInstall = (old.postInstall or "") + ''
      printf '%s\n' 'system-db:aerospace' >> "$out/etc/dconf/profile/cosmic"
    '';
  });

  cosmic-comp = patchVendoredCrate "smithay" (vendoredPatches "cosmic-comp" "smithay" "")
    (prev.cosmic-comp.overrideAttrs (old: {
      CARGO_PROFILE_RELEASE_LTO = "thin";
      doCheck = false; separateDebugInfo = false;
      cargoBuildFlags = [ "--bin" "cosmic-comp" ];
      patches = (old.patches or [ ]) ++ componentPatches "cosmic-comp";
    }));

  cosmic-panel = prev.cosmic-panel.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-panel";
    postPatch = (old.postPatch or "") + patches.copyAeroCommonModules [ "animation" "radial_glow" ] "cosmic-panel-bin/src";
  });

  cosmic-greeter = prev.cosmic-greeter.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-greeter";
    postPatch = (old.postPatch or "") + patches.copyGreeterAeroCommon "src";
  });

  cosmic-notifications = prev.cosmic-notifications.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-notifications";
  });

  cosmic-workspaces-epoch = prev.cosmic-workspaces-epoch.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-workspaces-epoch";
    postConfigure = (old.postConfigure or "") + icedPatch.applyIcedPatches
      (vendoredPatches "cosmic-workspaces-epoch" "libcosmic" "iced");
  });

  # Stock COSMIC audio applet: middle-click on the tray icon toggles output mute.
  # Its vendored iced workflow also receives the Aero present/damage patch from patches.toml.
  cosmic-applets = prev.cosmic-applets.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-applets";
    postConfigure = (old.postConfigure or "") + icedPatch.applyIcedPatches
      (vendoredPatches "cosmic-applets" "libcosmic" "iced")
      + applyVendoredLibcosmic "cosmic-applets" (vendoredPatches "cosmic-applets" "libcosmic" "");
  });

  cosmic-settings = patchVendoredLibcosmic "cosmic-settings"
    (vendoredPatches "cosmic-settings" "libcosmic" "") prev.cosmic-settings;
  cosmic-files = patchVendoredLibcosmic "cosmic-files"
    (vendoredPatches "cosmic-files" "libcosmic" "") prev.cosmic-files;
}

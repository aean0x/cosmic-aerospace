final: prev:
let
  patchData = builtins.fromTOML (builtins.readFile ../packaging/patches.toml);
  icedPatch = import ./lib/iced-patch.nix { inherit (final) lib; };
  component = name:
    let found = builtins.filter (c: c.name == name) patchData.components;
    in if found == [ ] then throw "packaging/patches.toml: missing component ${name}" else builtins.head found;
  mkPatchPath = rel: final.writeText (baseNameOf rel) (builtins.readFile (../patches + "/${rel}"));
  componentPatches = name: map mkPatchPath ((component name).patches or [ ]);
  vendoredPatches = comp: project: subdir:
    final.lib.concatMap
      (v: if v.project == project && (v.subdir or "") == subdir then map mkPatchPath ((v.patches or [ ])) else [ ])
      ((component comp).vendored or [ ]);
  patchVendoredLibcosmic = name: patches: pkg: pkg.overrideAttrs (old: {
    postConfigure = (old.postConfigure or "") + ''
      lc=$(find "$NIX_BUILD_TOP"/${name}-*-vendor -maxdepth 2 -type d -name 'libcosmic-*' | head -n 1)
      [ -n "$lc" ] && [ -d "$lc" ] || { echo "ERROR: could not locate vendored libcosmic crate under $NIX_BUILD_TOP" >&2; exit 1; }
      chmod -R u+w "$lc"
      ${final.lib.concatMapStringsSep "\n" (p: ''patch -d "$lc" -p1 < ${p}'') patches}
      [ -f "$lc/.cargo-checksum.json" ] && printf '{"files":{}}' > "$lc/.cargo-checksum.json" || true
    '';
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
  openxplorer = final.callPackage ./pkgs/openxplorer.nix { };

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
  });

  cosmic-workspaces-epoch = prev.cosmic-workspaces-epoch.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-workspaces-epoch";
  });

  # Stock COSMIC audio applet: middle-click on the tray icon toggles output mute.
  # Its vendored iced workflow also receives the Aero present/damage patch from patches.toml.
  cosmic-applets = prev.cosmic-applets.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ componentPatches "cosmic-applets";
    postConfigure = (old.postConfigure or "") + icedPatch.applyIcedPatches
      (vendoredPatches "cosmic-applets" "libcosmic" "iced");
  });

  cosmic-settings = patchVendoredLibcosmic "cosmic-settings"
    (vendoredPatches "cosmic-settings" "libcosmic" "") prev.cosmic-settings;
  cosmic-files = patchVendoredLibcosmic "cosmic-files"
    (vendoredPatches "cosmic-files" "libcosmic" "") prev.cosmic-files;
}

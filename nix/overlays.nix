final: prev:
let
  aero-glass-assets = final.callPackage ./pkgs/aero-glass-assets.nix { };
  atp-assets = final.callPackage ./pkgs/atp-assets.nix { };
  aero-applets = final.callPackage ./pkgs/aero-applets.nix { };
  hideHeaderbarClosePatch = final.writeText "0001-libcosmic-hide-headerbar-close-when-ssd.patch" (
    builtins.readFile ../patches/cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd.patch
  );
  patchVendoredLibcosmicHeaderbar =
    name: pkg:
    pkg.overrideAttrs (old: {
      postConfigure = (old.postConfigure or "") + ''
        libcosmic_crate=$(find "$NIX_BUILD_TOP"/${name}-*-vendor -maxdepth 2 -type d -name 'libcosmic-*' | head -n 1)
        if [ -z "$libcosmic_crate" ] || [ ! -d "$libcosmic_crate" ]; then
          echo "ERROR: could not locate vendored libcosmic crate under $NIX_BUILD_TOP" >&2
          exit 1
        fi
        chmod -R u+w "$libcosmic_crate"
        patch -d "$libcosmic_crate" -p1 < ${hideHeaderbarClosePatch}
        if [ -f "$libcosmic_crate/.cargo-checksum.json" ]; then
          printf '{"files":{}}' > "$libcosmic_crate/.cargo-checksum.json"
        fi
      '';
    });
in
{
  inherit aero-glass-assets atp-assets aero-applets;

  cosmic-comp = prev.cosmic-comp.overrideAttrs (old: {
    CARGO_PROFILE_RELEASE_LTO = "thin";
    doCheck = false;
    separateDebugInfo = false;
    cargoBuildFlags = [
      "--bin"
      "cosmic-comp"
    ];
    patches = (old.patches or [ ]) ++ [
      (final.writeText "0001-aero-glass-blur-and-reflection.patch" (
        builtins.readFile ../patches/cosmic-comp/0001-aero-glass-blur-and-reflection.patch
      ))
      (final.writeText "0002-win7-ssd-glass-frame-and-captions.patch" (
        builtins.readFile ../patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch
      ))
      (final.writeText "0003-win7-enforce-ssd-and-no-active-hint.patch" (
        builtins.readFile ../patches/cosmic-comp/0003-win7-enforce-ssd-and-no-active-hint.patch
      ))
      (final.writeText "0004-win7-aero-window-animations.patch" (
        builtins.readFile ../patches/cosmic-comp/0004-win7-aero-window-animations.patch
      ))
      (final.writeText "0005-win7-layer-scale-and-minimize-order.patch" (
        builtins.readFile ../patches/cosmic-comp/0005-win7-layer-scale-and-minimize-order.patch
      ))
      (final.writeText "0006-win7-aero-peek-hook.patch" (
        builtins.readFile ../patches/cosmic-comp/0006-win7-aero-peek-hook.patch
      ))
      (final.writeText "0007-win7-x11-workarea-and-toast-clamp.patch" (
        builtins.readFile ../patches/cosmic-comp/0007-win7-x11-workarea-and-toast-clamp.patch
      ))
      (final.writeText "0008-win7-popup-drop-shadows.patch" (
        builtins.readFile ../patches/cosmic-comp/0008-win7-popup-drop-shadows.patch
      ))
    ];
  });

  cosmic-panel = prev.cosmic-panel.overrideAttrs (old: {
    doCheck = false;
    separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ [
      (final.writeText "0001-win7-superbar-gloss-background.patch" (
        builtins.readFile ../patches/cosmic-panel/0001-win7-superbar-gloss-background.patch
      ))
      (final.writeText "0002-win7-panel-edge-cursor-and-fitts-hitbox.patch" (
        builtins.readFile ../patches/cosmic-panel/0002-win7-panel-edge-cursor-and-fitts-hitbox.patch
      ))
    ];
  });

  cosmic-applets = prev.cosmic-applets.overrideAttrs (
    old:
    let
      statusAreaPatch = final.writeText "0001-status-area-white-symbolic-and-spacing.patch" (
        builtins.readFile ../patches/cosmic-applets/0001-status-area-white-symbolic-and-spacing.patch
      );
      libcosmicPatch = final.writeText "0002-libcosmic-aero-glass-applet-hover-and-width.patch" (
        builtins.readFile ../patches/cosmic-applets/0002-libcosmic-aero-glass-applet-hover-and-width.patch
      );
      libcosmicTrayHoverPatch = final.writeText "0003-libcosmic-win7-tray-widget-hover-glow.patch" (
        builtins.readFile ../patches/cosmic-applets/0003-libcosmic-win7-tray-widget-hover-glow.patch
      );
      libcosmicTrayIconSizePatch = final.writeText "0004-libcosmic-win7-tray-volume-notifications-icon-size.patch" (
        builtins.readFile ../patches/cosmic-applets/0004-libcosmic-win7-tray-volume-notifications-icon-size.patch
      );
    in
    {
      doCheck = false;
      separateDebugInfo = false;
      patches = (old.patches or [ ]) ++ [ statusAreaPatch ];
      postConfigure = (old.postConfigure or "") + ''
        libcosmic_crate=$(find "$NIX_BUILD_TOP"/cosmic-applets-*-vendor -maxdepth 2 -type d -name 'libcosmic-*' | head -n 1)
        if [ -z "$libcosmic_crate" ] || [ ! -d "$libcosmic_crate" ]; then
          echo "ERROR: could not locate vendored libcosmic crate under $NIX_BUILD_TOP" >&2
          exit 1
        fi
        chmod -R u+w "$libcosmic_crate"
        patch -d "$libcosmic_crate" -p1 < ${libcosmicPatch}
        patch -d "$libcosmic_crate" -p1 < ${libcosmicTrayHoverPatch}
        patch -d "$libcosmic_crate" -p1 < ${libcosmicTrayIconSizePatch}
        if [ -f "$libcosmic_crate/.cargo-checksum.json" ]; then
          printf '{"files":{}}' > "$libcosmic_crate/.cargo-checksum.json"
        fi
      '';
    }
  );

  # Vendored libcosmic: hide the inner headerbar close button when SSD captions are active.
  cosmic-settings = patchVendoredLibcosmicHeaderbar "cosmic-settings" prev.cosmic-settings;
  cosmic-files = patchVendoredLibcosmicHeaderbar "cosmic-files" prev.cosmic-files;
}

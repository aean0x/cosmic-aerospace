final: prev:
let
  mkPatch = dir: name: final.writeText name (builtins.readFile (../patches + "/${dir}/${name}"));
  patchVendoredLibcosmic = name: patches: pkg: pkg.overrideAttrs (old: {
    postConfigure = (old.postConfigure or "") + ''
      lc=$(find "$NIX_BUILD_TOP"/${name}-*-vendor -maxdepth 2 -type d -name 'libcosmic-*' | head -n 1)
      [ -n "$lc" ] && [ -d "$lc" ] || { echo "ERROR: could not locate vendored libcosmic crate under $NIX_BUILD_TOP" >&2; exit 1; }
      chmod -R u+w "$lc"
      ${final.lib.concatMapStringsSep "\n" (p: ''patch -d "$lc" -p1 < ${p}'') patches}
      [ -f "$lc/.cargo-checksum.json" ] && printf '{"files":{}}' > "$lc/.cargo-checksum.json" || true
    '';
  });
  hideHeaderbarPatch = mkPatch "cosmic-apps" "0001-libcosmic-hide-headerbar-close-when-ssd.patch";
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

  cosmic-comp = patchVendoredCrate "smithay" [ (mkPatch "smithay" "0001-output-logical-size-ceil.patch") ] (prev.cosmic-comp.overrideAttrs (old: {
    CARGO_PROFILE_RELEASE_LTO = "thin";
    doCheck = false; separateDebugInfo = false;
    cargoBuildFlags = [ "--bin" "cosmic-comp" ];
    patches = (old.patches or [ ]) ++ map (mkPatch "cosmic-comp") [
      "0001-aero-glass-blur-and-reflection.patch"
      "0002-win7-ssd-glass-frame-and-captions.patch"
      "0003-win7-enforce-ssd-and-no-active-hint.patch"
      "0004-win7-aero-window-animations.patch"
      "0005-win7-layer-scale-and-minimize-order.patch"
      "0006-win7-aero-peek-hook.patch"
      "0007-win7-x11-workarea-and-toast-clamp.patch"
      "0008-win7-popup-drop-shadows.patch"
      "0009-gtk3-advertise-ssd-default.patch"
      "0010-aero-popup-fade-in.patch"
      "0011-restore-blur-capture-gl-target.patch"
      "0012-browser-tab-strip-halo.patch"
      "0013-keep-popup-shadow-on-last-blur-rect.patch"
      "0014-aero-minimize-button-origin.patch"
      "0015-clip-corner-glow-damage.patch"
      "0016-universal-aero-glass-parity.patch"
      "0017-aero-caption-hover-glow.patch"
      "0018-config-driven-glass-layer-frames.patch"
      "0019-unify-caption-glow-shadow-cutout-browser-halo.patch"
      "0020-honor-workspace-rename.patch"
      "0021-dragged-windows-below-top-layer-panel.patch"
      "0022-aero-perf-hotpaths.patch"
      "0024-aero-firefox-alt-menubar-titlebar-height.patch"
      "0025-aero-layer-popup-glass-frame.patch"
      "0026-aero-fractional-output-and-popup-workarea.patch"
      "0027-aero-window-close-animation.patch"
      "0028-aero-snap-csd-frame-inset.patch"
      # Upstream candidate (not Aerospace-specific): hold KMS client buffers until vblank.
      # Submit upstream after shell polishing stabilizes; remove when merged.
      "0029-hold-client-buffers-until-vblank.patch"
    ];
  }));

  cosmic-panel = prev.cosmic-panel.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ map (mkPatch "cosmic-panel") [
      "0001-win7-superbar-gloss-background.patch"
      "0002-win7-tray-hover-framing.patch"
      "0003-fix-inverted-blur-hook-and-unset.patch"
      "0004-decouple-popup-dirty-and-render-order.patch"
      "0005-dmabuf-v4-default-feedback.patch"
      "0006-focus-start-popup-and-preserve-popup-focus.patch"
      "0007-recreate-popup-egl-surface.patch"
    ];
  });

  cosmic-workspaces-epoch = prev.cosmic-workspaces-epoch.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ map (mkPatch "cosmic-workspaces") [
      "0001-aero-glass-overview.patch"
      "0002-inline-workspace-rename.patch"
    ];
  });

  # Stock COSMIC audio applet: middle-click on the tray icon toggles output mute.
  cosmic-applets = prev.cosmic-applets.overrideAttrs (old: {
    doCheck = false; separateDebugInfo = false;
    patches = (old.patches or [ ]) ++ map (mkPatch "cosmic-applets") [
      "0001-audio-middle-click-mute.patch"
    ];
  });

  cosmic-settings = patchVendoredLibcosmic "cosmic-settings" [ hideHeaderbarPatch ] prev.cosmic-settings;
  cosmic-files = patchVendoredLibcosmic "cosmic-files" [ hideHeaderbarPatch ] prev.cosmic-files;
}

{ lib }:
{
  # Apply patches to the vendored iced workspace and copy the patched subcrate
  # sources into the per-crate vendor directories that Cargo builds.
  applyIcedPatches = patches: ''
    iced_file=$(find "$NIX_BUILD_TOP" -path '*/iced-0.14.0/tiny_skia/src/window/compositor.rs' | head -n 1)
    [ -n "$iced_file" ] || { echo "ERROR: could not locate vendored iced workspace under $NIX_BUILD_TOP" >&2; exit 1; }
    iced_root="''${iced_file%/tiny_skia/src/window/compositor.rs}"
    iced_vendor=$(dirname "$iced_root")
    chmod -R u+w "$iced_root"
    ${lib.concatMapStringsSep "\n" (p: ''patch -d "$iced_root" -p1 < ${p}'') patches}
    for pair in tiny_skia:iced_tiny_skia wgpu:iced_wgpu winit:iced_winit; do
      sub="''${pair%%:*}"
      crate="''${pair#*:}"
      crate_dir=$(find "$iced_vendor" -maxdepth 1 -type d -name "$crate-*" | head -n 1)
      if [ -n "$crate_dir" ]; then
        chmod -R u+w "$crate_dir/src"
        cp -a "$iced_root/$sub/src/." "$crate_dir/src/"
      fi
    done
    for f in "$iced_vendor"/iced*-0.14.0/.cargo-checksum.json; do
      [ -f "$f" ] || continue
      chmod u+w "$f"
      printf '%s' '{"files":{}}' > "$f"
    done
  '';
}

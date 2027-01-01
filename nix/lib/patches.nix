{ lib, root }:
let
  patchData = builtins.fromTOML (builtins.readFile (root + "/packaging/patches.toml"));
  component =
    name:
    let
      found = builtins.filter (c: c.name == name) patchData.components;
    in
    if found == [ ] then
      throw "packaging/patches.toml: missing component ${name}"
    else
      builtins.head found;
  mkPatchPath =
    rel:
    builtins.path {
      path = root + "/patches/${rel}";
      name = baseNameOf rel;
    };
  componentPatches = name: map mkPatchPath ((component name).patches or [ ]);
  # Patches cannot touch Cargo.toml, so compile shared aero-common modules into
  # the greeter as `aero_common` by copying them from crates/aero-common.
  # builtins.path copies only the aero-common src dir and the frame asset into
  # the store, dropping the flake source context, so unrelated repo edits do
  # not change the aerospace-src or cosmic-greeter derivations.
  greeterAeroCommonModules = [ "animation" "color" "context_menu" "dwm" "process" "radial_glow" "theme" "ui" ];
  aeroCommonSrc = builtins.path {
    path = root + "/crates/aero-common/src";
    name = "src";
  };
  startUserFrame = builtins.path {
    path = root + "/assets/start-user-frame.png";
    name = "start-user-frame.png";
  };
  copyAeroCommonModules = modules: dest: ''
    mkdir -p "${dest}/aero_common"
    for m in ${lib.concatStringsSep " " modules}; do
      sed "s/crate::/crate::aero_common::/g" ${aeroCommonSrc}/$m.rs > "${dest}/aero_common/$m.rs"
    done
    cat > "${dest}/aero_common/mod.rs" <<'EOF'
${lib.concatMapStringsSep "\n" (m: "pub mod ${m};") modules}
EOF
  '';
  copyGreeterAeroCommon = dest: ''
    cp ${startUserFrame} "${dest}/start-user-frame.png"
  '' + copyAeroCommonModules greeterAeroCommonModules dest;
  vendoredPatches =
    comp: project: subdir:
    lib.concatMap (
      v:
      if v.project == project && (v.subdir or "") == subdir then
        map mkPatchPath (v.patches or [ ])
      else
        [ ]
    ) ((component comp).vendored or [ ]);
in
{
  inherit patchData component componentPatches vendoredPatches mkPatchPath copyAeroCommonModules copyGreeterAeroCommon;
}

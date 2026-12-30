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
  inherit patchData component componentPatches vendoredPatches mkPatchPath;
}

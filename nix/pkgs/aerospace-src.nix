{ lib, stdenvNoCC, fetchurl, patch }:

let
  root = ../..;
  patchLib = import ../lib/patches.nix {
    inherit lib;
    root = root;
  };
  patchData = patchLib.patchData;
  manifestData = builtins.fromTOML (builtins.readFile (root + "/packaging/manifest.toml"));
  pins = builtins.fromJSON (builtins.readFile (root + "/packaging/sha256sums.json"));
  workspaceSrc = lib.fileset.toSource {
    root = root;
    fileset = lib.fileset.difference
      (lib.fileset.unions [
        (root + "/Cargo.toml")
        (root + "/Cargo.lock")
        (root + "/crates")
      ])
      (root + "/crates/AGENTS.md");
  };
  sri =
    name:
    builtins.convertHash {
      hash = pins.${name};
      hashAlgo = "sha256";
      toHashFormat = "sri";
    };
  components = lib.map (c: {
    name = c.name;
    src = fetchurl {
      url = c.source;
      hash = sri c.name;
    };
    patches = patchLib.componentPatches c.name;
  }) (builtins.filter (c: (c.source or null) != null) patchData.components);
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-src";
  version = manifestData.package_version;
  dontUnpack = true;
  nativeBuildInputs = [ patch ];
  buildPhase = ''
    runHook preBuild
    mkdir -p "$out/aero-applets"
    cp -a ${workspaceSrc}/. "$out/aero-applets/"
    ${lib.concatMapStringsSep "\n" (c: ''
      mkdir -p "$out/${c.name}"
      tar -xzf ${c.src} --strip-components=1 -C "$out/${c.name}"
      chmod -R u+w "$out/${c.name}"
      ${lib.concatMapStringsSep "\n" (p: ''patch -d "$out/${c.name}" -p1 --batch --no-backup-if-mismatch < ${p}'') c.patches}

      ${lib.optionalString (c.name == "cosmic-greeter") ''
        ${patchLib.copyGreeterAeroCommon "$out/cosmic-greeter/src"}
      ''}
    '') components}
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    runHook postInstall
  '';
}

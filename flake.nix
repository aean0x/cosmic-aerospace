{
  description = "COSMIC Aerospace: Windows 7 Aero for COSMIC DE (epoch-1.12.0)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/23bf3288d87fd6d46b0f2ef6e7050b770839f5d6";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    let
      overlay = import ./nix/overlays.nix;
      nixosModule = import ./nix/modules/nixos.nix { inherit self; };
      homeManagerModule = import ./nix/modules/home-manager.nix { inherit self; };
    in
    {
      overlays.default = overlay;
      nixosModules.default = nixosModule;
      homeManagerModules.default = homeManagerModule;
    }
    // flake-utils.lib.eachSystem [ "x86_64-linux" "aarch64-linux" ] (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ overlay ];
        };
        multiHostChecks = import ./nix/checks/multi-host-eval.nix {
          inherit nixpkgs system;
          aerospace = self;
        };
      pkgNames = [ "cosmic-comp" "cosmic-panel" "cosmic-settings" "cosmic-files" "cosmic-workspaces-epoch" "aero-applets" "openxplorer" "atp-assets" "aero-glass-assets" ];
      checkPkgNames = [ "aero-glass-assets" "atp-assets" "aero-applets" "cosmic-panel" "cosmic-settings" "cosmic-files" "cosmic-comp" ];
      in
      {
        packages = pkgs.lib.genAttrs pkgNames (n: pkgs.${n}) // { default = pkgs.aero-applets; };
        devShells.default = import ./nix/devshell.nix { inherit pkgs; };
        devShells.distro-test-env = import ./nix/distro-test-env.nix { inherit pkgs; };
        checks = pkgs.lib.genAttrs checkPkgNames (n: pkgs.${n}) // { inherit (multiHostChecks) laptop-eval desktop-pc-eval; };
      }
    );
}

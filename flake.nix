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
      in
      {
        packages = {
          cosmic-comp = pkgs.cosmic-comp;
          cosmic-panel = pkgs.cosmic-panel;
          cosmic-applets = pkgs.cosmic-applets;
          cosmic-settings = pkgs.cosmic-settings;
          cosmic-files = pkgs.cosmic-files;
          aero-applets = pkgs.aero-applets;
          atp-assets = pkgs.atp-assets;
          aero-glass-assets = pkgs.aero-glass-assets;
          default = pkgs.aero-applets;
        };

        devShells.default = import ./nix/devshell.nix { inherit pkgs; };

        checks = {
          inherit (multiHostChecks) laptop-eval desktop-pc-eval;
          aero-glass-assets = pkgs.aero-glass-assets;
          atp-assets = pkgs.atp-assets;
          aero-applets = pkgs.aero-applets;
          cosmic-panel = pkgs.cosmic-panel;
          cosmic-applets = pkgs.cosmic-applets;
          cosmic-settings = pkgs.cosmic-settings;
          cosmic-files = pkgs.cosmic-files;
          cosmic-comp = pkgs.cosmic-comp;
        };
      }
    );
}

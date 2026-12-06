{
  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-26.11/nixexprs.tar.zst";
  };

  outputs =
    {
      nixpkgs,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      # forAllSystems :: (String -> Any) -> AttrSet
      forAllSystems = nixpkgs.lib.genAttrs systems;
      systemPkgs = system: nixpkgs.legacyPackages.${system};
    in
    {
      devShells = forAllSystems (system: {
        default = (systemPkgs system).callPackage ./nix/dev.nix { };
      });

      packages = forAllSystems (system: {
        default = (systemPkgs system).callPackage ./nix/package.nix { };
      });

      nixosModules.default = {
        imports = [ ./nix/module.nix ];
      };
    };
}

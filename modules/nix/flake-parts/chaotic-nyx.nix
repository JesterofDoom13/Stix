{ inputs, ... }:
{
  flake-file.inputs.chaotic.url = "github:chaotic-cx/nyx/nyxpkgs-unstable";

  flake-file.nixConfig = {
    extra-substituters = [ "https://nyx.chaotic.cx/" ];
    extra-trusted-public-keys = [
      "nyx.chaotic.cx-1:HfnXSw4pj95iI/n17rIDy40agHj12WfF+Gqk6SonIT8="
    ];
  };
  flake.modules.nixos.chaotic = {
    imports = [ inputs.chaotic.nixosModules.default ];
  };

  # optional, only if you want its packages/options in Home Manager
  flake.modules.homeManager.chaotic = {
    imports = [ inputs.chaotic.homeManagerModules.default ];
  };
}

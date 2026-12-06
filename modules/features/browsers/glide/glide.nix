{ inputs, ... }:
{
  flake.modules.homeManager.glide = {
    imports = [ inputs.glide.homeModules.default ];
    programs.glide-browser.enable = true;
  };
}

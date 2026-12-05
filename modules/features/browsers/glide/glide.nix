{ inputs, ... }:
{
  flake.modules.homeManager.browsers = {
    imports = [ inputs.glide.homeModules.default ];
    programs.glide-browser.enable = true;
  };
}

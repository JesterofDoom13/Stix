{
  flake.modules.homeManager.music = { pkgs, ... }:
    {
      home.packages = [
        pkgs.pear-desktop
      ];
    };
}

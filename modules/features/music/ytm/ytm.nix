{ inputs, ... }:
{
  flake.modules.homeManager.ytm = { pkgs, ... }: {
    home.packages = [
      inputs.ytm-player.packages.${pkgs.stdenv.hostPlatform.system}.ytm-player-full # all features (Discord, Last.fm, Spotify import)
    ];
  };
}

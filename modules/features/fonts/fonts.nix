{ lib, config, ... }:
{
  options.flake.fonts = lib.mkOption {
    type = lib.types.lazyAttrsOf lib.types.str;
    default = { };
  };

  config.flake.fonts = {
    sans = "Inter";
    serif = "Noto Serif";
    mono = "FiraCode Nerd Font";
    emoji = "Noto Color Emoji";
  };

  config.flake.modules.nixos.fonts =
    { pkgs, ... }:
    let
      f = config.flake.fonts;
    in
    {
      fonts = {
        fontDir.enable = true;
        enableDefaultPackages = true;
        packages = with pkgs; [
          corefonts
          inter
          noto-fonts
          noto-fonts-color-emoji
          nerd-fonts.jetbrains-mono
          nerd-fonts.fira-code
          nerd-fonts.symbols-only
        ];
        fontconfig.defaultFonts = {
          sansSerif = [ f.sans "Noto Sans" ];
          serif = [ f.serif ];
          monospace = [ f.mono ];
          emoji = [ f.emoji ];
        };
      };
    };
}

{ inputs, ... }:
let m = inputs.self.modules; in
{
  flake.modules.nixos.gaming.imports = with m.nixos; [
    flatpak
  ];
  flake.modules.homeManager.gaming = { pkgs, ... }: {
    imports = with m.homeManager; [
      lichii
      eden
      retrodeck
      srm
      xbox-cloud-gaming

    ];
    home.packages = with pkgs; [
      discord
      lutris
      protonup-qt
      protontricks
      (bottles.override { removeWarningPopup = true; })
    ];
  };
}

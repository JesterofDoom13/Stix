{ inputs, ... }: {
  flake.modules.nixos.kharon =
    { pkgs, ... }:
    {
      imports =
        with inputs.self.modules.nixos;
        with inputs.self.factory;
        [
          Jester
          disko
          openlogi
          gaming
          printing
          umbriel-desktop
          (jovian "Jester" "umbriel")
        ];
      #-- For openlogi to use the haptic button as a ctrl+middleclick ----
      services.keyd = {
        enable = true;
        keyboards.default = {
          ids = [ "*" ];
          settings.main.f13 = "C-middlemouse";
        };
      };
      #--------------------------------------------------------------------

      home-manager.users.Jester = { ... }:
        {
          imports =
            with inputs.self.modules.homeManager;
            [
              syncthing
              umbriel-desktop
              keepassxc
              music
            ];
          programs.xbox-cloud-gaming.enable = true;
          home.packages = [
            pkgs.moonlight-qt
            pkgs.termusic
            (pkgs.symlinkJoin {
              name = "freecad-portal";
              paths = [ pkgs.freecad ];
              nativeBuildInputs = [ pkgs.makeWrapper ];
              postBuild = ''
                wrapProgram $out/bin/FreeCAD \
                  --set QT_QPA_PLATFORMTHEME xdgdesktopportal
                # freecad may be a separate binary rather than a symlink
                if [ -e $out/bin/freecad ] && [ ! -L $out/bin/freecad ]; then
                  wrapProgram $out/bin/freecad \
                    --set QT_QPA_PLATFORMTHEME xdgdesktopportal
                fi
              '';
            })
          ];
        };
    };
}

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
            (
              let
                freecad-26 = pkgs.freecad.overrideAttrs (old: {
                  version = "26.3";
                  src = pkgs.fetchFromGitHub {
                    owner = "FreeCAD";
                    repo = "FreeCAD";
                    tag = "26.3";
                    hash = "sha256-1k41ieCuHppbJJ1obbg0FowaMXXGGFhwaO1qUvRQgQo=";
                    fetchSubmodules = true;
                  };
                  # keep nixpkgs' PYTHONPATH patch; 26.3 already has the PySide include fix
                  patches = [ (builtins.head old.patches) ];
                  # 26.3 bundles Coin and pivy by default; use the nixpkgs ones
                  cmakeFlags = old.cmakeFlags ++ [
                    "-DFREECAD_USE_EXTERNAL_COIN_PIVY=ON"
                    "-DENABLE_DEVELOPER_TESTS=OFF"
                  ];
                });
              in
              pkgs.symlinkJoin {
                name = "freecad-portal";
                paths = [ freecad-26 ];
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
              }
            )
          ];
        };
    };
}

{ inputs, ... }:
{
  flake-file.inputs.ytmdesktop2-appimage = {
    url = "https://github.com";
    flake = false;
  };

  flake.modules.homeManager.music =
    { pkgs, ... }:
    let
      pname = "ytmdesktop2";
      version = "1.9.1";
      src = inputs.ytmdesktop2-appimage;

      appimageContents = pkgs.appimageTools.extract { inherit pname version src; };

      ytmdesktop2 = pkgs.appimageTools.wrapAppImage {
        inherit pname version;
        src = appimageContents;
        extraBwrapArgs = [ "--setenv NIXOS_OZONE_WL 1" ];
        extraInstallCommands = ''
          install -m 444 -D ${appimageContents}/*.desktop $out/share/applications/${pname}.desktop
          substituteInPlace $out/share/applications/${pname}.desktop \
            --replace-warn 'Exec=AppRun' 'Exec=${pname} --ozone-platform-hint=auto --enable-features=WaylandWindowDecorations'
          cp -r ${appimageContents}/usr/share/icons $out/share/
        '';
      };
    in
    {
      home.packages = [
        (pkgs.symlinkJoin {
          name = "ytmdesktop2-cdp";
          paths = [ ytmdesktop2 ]; # the package you already build
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postBuild = ''
            wrapProgram $out/bin/ytmdesktop2 --add-flags "--remote-debugging-port=9222"
          '';
        })
      ];
    };
}

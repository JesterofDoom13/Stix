{ lib, appimageTools, src, version }:
let
  pname = "ytmdesktop2";
  contents = appimageTools.extract { inherit pname version src; };
in
appimageTools.wrapType2 {
  inherit pname version src;

  extraInstallCommands = ''
    install -Dm444 ${contents}/*.desktop -t $out/share/applications
    substituteInPlace $out/share/applications/*.desktop \
      --replace-quiet 'Exec=AppRun' 'Exec=${pname}'
    cp -r ${contents}/usr/share/icons $out/share/ 2>/dev/null || true
  '';

  meta = {
    description = "Unofficial YouTube Music desktop app";
    homepage = "https://github.com/Venipa/ytmdesktop2";
    license = lib.licenses.cc0;
    mainProgram = pname;
    platforms = [ "x86_64-linux" ];
  };
}

let
  version = import ./_version.nix;
in
{
  flake-file.inputs.ytmdesktop2-appimage = {
    url = "file+https://github.com/Venipa/ytmdesktop2/releases/download/v${version}/YouTube-Music-for-Desktop-${version}.AppImage";
    flake = false;
  };
}

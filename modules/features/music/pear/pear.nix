{ inputs, ... }:
{
  flake.modules.homeManager.music = { pkgs, ... }:
    let
      pear-desktop-noctalia = pkgs.pear-desktop.overrideAttrs (oldAttrs: {
        postPatch = (oldAttrs.postPatch or "") + ''
          mkdir -p src/plugins/noctalia-live-theme
          cp ${inputs.self}/assets/ytm/noctalia-live-theme.ts src/plugins/noctalia-live-theme/index.ts
        '';
      });
    in
    {
      # Replace your existing package reference in ytm.nix with `pear-desktop-noctalia`
      # (e.g., `home.packages = [ pear-desktop-noctalia ];` or `package = pear-desktop-noctalia;`)
      home.packages = [ pear-desktop-noctalia ];
    };
}

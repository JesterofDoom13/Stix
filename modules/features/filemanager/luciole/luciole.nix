{ inputs, ... }:
{
  flake.modules.nixos.luciole = {
    imports = [ inputs.luciole.nixosModules.default ];

    programs.luciole.enable = true;
    services.gvfs.enable = true;

    xdg.portal.config.umbriel."org.freedesktop.impl.portal.FileChooser" = [ "luciole" "gtk" ];
    # plus the same entries umbriel's shipped config has for its other interfaces   services.gvfs.enable = true;
  };

  flake.modules.homeManager.luciole = {
    imports = [ inputs.luciole.homeModules.default ];

    programs.luciole = {
      enable = true;
      settings = {
        browser = {
          view_mode = "grid";
          show_hidden = false;
        };
      };
    };
  };
}





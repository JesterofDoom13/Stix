# modules/features/media/lyre/lyre.nix
#
# Expects the Rust project at ~/Stix/pkgs/lyre (the `lyre/` directory from the
# tarball). If you move it to its own repo later, make it a flake-file input
# with `flake = false` and use `inputs.lyre` in place of the path below.
{ inputs, ... }:
{
  flake.modules.homeManager.music =
    { pkgs, ... }:
    {
      home.packages = [ (pkgs.callPackage (inputs.self + "/pkgs/lyre") { }) ];

      # Noctalia fills this in and writes it to the output_path registered
      # in its settings (see below). lyre watches that file.
      home.file.".config/noctalia/templates/lyre.toml".text = ''
        [colors]
        surface = "{{colors.surface.default.hex}}"
        surface_container = "{{colors.surface_container.default.hex}}"
        surface_container_high = "{{colors.surface_container_high.default.hex}}"
        surface_container_highest = "{{colors.surface_container_highest.default.hex}}"
        on_surface = "{{colors.on_surface.default.hex}}"
        on_surface_variant = "{{colors.on_surface_variant.default.hex}}"
        outline = "{{colors.outline.default.hex}}"
        primary = "{{colors.primary.default.hex}}"
        secondary = "{{colors.secondary.default.hex}}"
        tertiary = "{{colors.tertiary.default.hex}}"
        primary_container = "{{colors.primary_container.default.hex}}"
        error = "{{colors.error.default.hex}}"

        [options]
        # true leaves the background to the terminal, so window opacity works
        transparent = true
      '';
    };
}

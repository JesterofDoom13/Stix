{
  flake.modules.nixos.universal = {
    nixpkgs.config.allowUnfree = true;
    boot.loader.systemd-boot.configurationLimit = 3;
  };
}

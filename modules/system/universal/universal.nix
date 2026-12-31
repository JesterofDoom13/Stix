{
  flake.modules.nixosConfiguration.universal = {
    boot.loader.systemd-boot.configurationLimit = 3;
  };
}

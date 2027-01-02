{ inputs, ... }: {
  flake.modules.nixos.live = { modulesPath, pkgs, lib, ... }:
    let
      kharon = inputs.self.nixosConfigurations.kharon.config.system.build.toplevel;
    in
    {
      imports = [
        inputs.self.modules.nixos.kharon
        (modulesPath + "/installer/cd-dvd/iso-image.nix")
      ];

      isoImage.makeEfiBootable = true;
      isoImage.makeUsbBootable = true;
      isoImage.squashfsCompression = "zstd -Xcompression-level 6";
      isoImage.storeContents = [ kharon ];

      boot.loader.systemd-boot.enable = lib.mkForce false;

      environment.systemPackages = [
        (pkgs.writeShellScriptBin "install-kharon" ''
          exec sudo nixos-install --root /mnt --system ${kharon}
        '')
      ];
    };
}

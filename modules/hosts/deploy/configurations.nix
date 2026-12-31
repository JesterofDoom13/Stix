{ inputs, ... }: {
  flake.modules.nixos.deploy = { modulesPath, ... }:
    {
      imports = with inputs.self.modules.nixos;
        [
          home-manager
          (modulesPath + "/virtualisation/proxmox-lxc.nix")
        ];

      nix.settings.experimental-features = [ "nix-command" "flakes" ];
      nix.gc.automatic = true;
      nix.gc.dates = "weekly";

      services.openssh.enable = true;
      services.tailscale.enable = true;

      services.harmonia = {
        cache.enable = true;
        signKeyPaths = [ "/var/lib/harmonia/cache-priv-key.pem" ];
      };
      services.caddy = {
        enable = true;
        virtualHosts.":80".extraConfig = "reverse_proxy 127.0.0.1:5000";
      };
      networking.firewall.allowedTCPPorts = [ 80 ];
    };
}

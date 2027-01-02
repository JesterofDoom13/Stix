{
  flake.modules.nixos.forgejo = { pkgs, ... }: {
    services.forgejo = {
      enable = true;
      settings.server.ROOT_URL = "http://deploy:3000/";
    };
    networking.firewall.allowedTCPPorts = [ 3000 ]; # merge with [ 80 ]: [ 80 3000 ]
    services.forgejo-runner.instances.default = {
      enable = true;
      runtimes.host = true;
      hostPackages = with pkgs; [ bash coreutils git nodejs nix ];
      settings.runner.labels = [ "nixos:host" ];
      settings.server.connections.forgejo = {
        url = "http://localhost:3000";
        uuid = "93c59f4c-1579-4b6c-abb4-2b9d1a86d3ff";
      };
      secrets.server.connections.forgejo.token_url = "/var/lib/forgejo-runner-token";
    };
  };
}

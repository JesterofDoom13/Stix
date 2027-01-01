{ inputs, ... }: {
  flake.modules.nixos.deploy = { modulesPath, ... }:
    {
      imports = with inputs.self.modules.nixos;
        [
          home-manager
          (modulesPath + "/virtualisation/proxmox-lxc.nix")
        ];

      nixpkgs.overlays = [
        (final: prev: {
          openldap = prev.openldap.overrideAttrs (_: {
            doCheck = false;
          });
        })
        (final: prev: {
          pythonPackagesExtensions = prev.pythonPackagesExtensions ++ [
            (pyFinal: pyPrev: {
              pyrate-limiter = pyPrev.pyrate-limiter.overridePythonAttrs (old: {
                disabledTests = (old.disabledTests or [ ]) ++ [
                  "test_limiter_async_factory_get"
                  "test_bucket_factory"
                ];
              });
            })
          ];
        })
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
      nix.settings = {
        inherit ((import "${inputs.self}/flake.nix").nixConfig)
          extra-substituters
          extra-trusted-public-keys;
        # your other settings
        trusted-users = [
          "root"
          "@wheel"
        ];
        experimental-features = [
          "nix-command"
          "flakes"
        ];
        auto-optimise-store = true;
      };
    };
}

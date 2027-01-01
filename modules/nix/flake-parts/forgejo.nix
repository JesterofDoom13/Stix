{ ... }:
{
  flake-file.nixConfig = {
    extra-substituters = [ "http://deploy" ];
    extra-trusted-public-keys = [ "stix-cache-1:1wiFSVA2PVTBRnSlPb+JuGtH7YoqlIkgTgOwYq+Hl4A=" ];
  };
}

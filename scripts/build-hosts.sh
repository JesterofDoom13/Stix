#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$HOME/profiles"
for host in kharon gamix; do
  p="$HOME/profiles/$host"
  nix build ".#nixosConfigurations.$host.config.system.build.toplevel" --profile "$p"
  nix-env --profile "$p" --delete-generations +3
done

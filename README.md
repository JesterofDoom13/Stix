# Stix

My NixOS flake, mainly for my Steam Deck (`kharon`).

## Includes

- Jovian-NixOS
- Noctalia
- Umbriel
- RetroDeck
- Syncthing

## Hosts

| Host     | Purpose                                          |
| -------- | ------------------------------------------------ |
| `kharon` | Steam Deck                                       |
| `gamix`  | Proxmox LXC for gaming and streaming             |
| `deploy` | Proxmox LXC: Forgejo, CI runner and binary cache |

## CI

Forgejo builds the hosts on push, and `deploy` serves the results as a binary
cache. The GitHub repo is a mirror.

To update a machine:

```bash
git pull
nh os switch
```

## Install from a NixOS Live USB

> [!WARNING]
> This partitions and formats disks. Check the device in the disko configuration
> first.

### Clone

```bash
nix-shell -p git
git clone https://github.com/JesterofDoom13/Stix.git
cd Stix
```

### Format and Install

```bash
# Partition, format and mount
sudo nix --extra-experimental-features "nix-command flakes" \
    run github:nix-community/disko -- --mode format,mount <path-to-disko-config>

# Install
## For min install
sudo nixos-install --flake .#min

## for kharon install on Local LAN
sudo nixos-install --flake .#kharon \
    --option extra-substituters http://<deploy-lan-ip> \ # Have to discover this
    --option extra-trusted-public-keys "stix-cache-1:1wiFSVA2PVTBRnSlPb+JuGtH7YoqlIkgTgOwYq+Hl4A="

## Or just run a full install without the help of the local cache server
sudo nixos-install --flake .#kharon \

# Then reboot
sudo reboot
```

## Live ISO

A bootable USB version of `kharon`, with an `install-kharon` command included.
It doesn't include home folder data such as games, logins, or SSH keys.

### Get the Image

The `iso.yml` workflow builds it every Sunday, or on demand from the **Actions**
tab.
Then, on a machine that uses the `deploy` cache, from the same commit:

```bash
nix build .#nixosConfigurations.live.config.system.build.isoImage
```

This downloads the finished image from the cache, or builds it locally if it
isn't there.

### Write It to USB

> [!WARNING]
> `dd` erases the target drive. Check the device name with `lsblk` first.

```bash
lsblk
sudo dd if="$(echo result/iso/*.iso)" of=/dev/sdX bs=4M status=progress conv=fsync
```

### Install from the Live Session

Partition, format, and mount the target at `/mnt` as above, then run:

```bash
install-kharon
```

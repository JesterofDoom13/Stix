# Stix

My NixOS flake, mainly for my Steam Deck (`kharon`).

## Includes

- Jovian-NixOS
- Noctalia Shell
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

Forgejo builds the hosts on push, and `deploy` serves the results as a binary cache. The GitHub repo is a mirror.

To update a machine:

```bash
git pull
nh os switch
```

## Install from a NixOS live USB

> [!WARNING]
> This partitions and formats disks. Check the device in the disko config first.

### Clone

```bash
nix-shell -p git
git clone https://github.com/JesterofDoom13/Stix.git
cd Stix
```

### Format and install

```bash
# Partition, format and mount
sudo nix --extra-experimental-features "nix-command flakes" \
    run github:nix-community/disko -- --mode format,mount <path-to-disko-config>

# Install
sudo mkdir -p /mnt/tmp
sudo bash -c 'ulimit -n 65536; TMPDIR=/mnt/tmp nixos-install --flake .#min --option download-buffer-size 536870912'
sudo reboot
```

## Live ISO

A bootable USB version of `kharon`, with an `install-kharon` command included. It doesn't include home folder data such as games, logins or SSH keys.

### Get the image

The `iso.yml` workflow builds it every Sunday, or on demand from the **Actions** tab. Then, on a machine that uses the `deploy` cache, from the same commit:

```bash
nix build .#nixosConfigurations.live.config.system.build.isoImage
```

This downloads the finished image from the cache, or builds it locally if it isn't there.

### Write it to USB

> [!WARNING]
> `dd` erases the target drive. Check the device name with `lsblk` first.

```bash
lsblk
sudo dd if="$(echo result/iso/*.iso)" of=/dev/sdX bs=4M status=progress conv=fsync
```

### Install from the live session

Partition, format and mount the target at `/mnt` as above, then run:

```bash
install-kharon
```

# CachyOS / Arch Linux packaging

LRfiles ships an AUR package template for **`lrfiles-bin`** (prebuilt release
binary, no compile step on the user's machine).

## 1. Build the release assets and AUR files

```bash
./packaging/build-packages.sh
```

This creates the release tarball and `dist/aur/lrfiles-bin/PKGBUILD` +
`.SRCINFO` with the exact SHA-256 of the tarball. To generate only the AUR
files from an existing tarball:

```bash
./packaging/build-aur.sh dist/lrfiles-1.1.0-linux-amd64.tar.gz 1.1.0
```

The PKGBUILD downloads:

```
https://github.com/AminHuseein/LRfiles/releases/download/v<version>/lrfiles-<version>-linux-amd64.tar.gz
```

so push the GitHub release with that tarball **before** publishing/updating the
AUR package.

## 2. Publish to the AUR (one-time setup)

1. Create an AUR account at <https://aur.archlinux.org> and add an SSH public
   key under **My Account** (use a dedicated key, e.g. `~/.ssh/aur`).
2. Configure `~/.ssh/config`:

   ```
   Host aur.archlinux.org
     User aur
     IdentityFile ~/.ssh/aur
   ```

3. Clone the empty package repository and push `PKGBUILD` + `.SRCINFO`:

   ```bash
   git -c init.defaultBranch=master clone ssh://aur@aur.archlinux.org/lrfiles-bin.git
   cd lrfiles-bin
   cp ../LRfiles/dist/aur/lrfiles-bin/PKGBUILD .
   cp ../LRfiles/dist/aur/lrfiles-bin/.SRCINFO .
   git add PKGBUILD .SRCINFO
   git commit -m "lrfiles-bin 1.1.0-1"
   git push
   ```

## 3. Users install / update with minimal effort

- **CachyOS Package Installer:** Settings → **Sources** → enable **AUR**
  (install `paru` if prompted), then search for `lrfiles-bin`, review the
  PKGBUILD and install. Updates appear on the **AUR** page; use **Review and
  update all** together with system updates (or `paru -Syu`).
- **Terminal on CachyOS/Arch:** `paru -S lrfiles-bin`, then updates come with
  normal `paru -Syu` / `cachy-update` (enable AUR in its config; it supports
  `paru`).
- **When adopted into the CachyOS repository:** the package appears under
  Browse in CachyOS Package Installer and updates on the normal **Updates**
  page together with `sudo pacman -Syu`. To request adoption, after the AUR
  package is published, open a package request on
  <https://github.com/CachyOS/CachyOS-PKGBUILDS> or the CachyOS forum
  (Package Requests). CachyOS reviewers can then take the AUR PKGBUILD into
  the `[cachyos]` repository and build it on their build server.

## 4. Updating the AUR package for a new release

1. Bump `version` in `Cargo.toml` and update `CHANGELOG.md`.
2. Push the GitHub release including `lrfiles-<version>-linux-amd64.tar.gz`.
3. Run `./packaging/build-packages.sh` to regenerate
   `dist/aur/lrfiles-bin/PKGBUILD` and `.SRCINFO` with the new checksum.
4. Copy both files into the `lrfiles-bin` AUR clone, commit and push.

Users then see the update in `paru -Syu`, CachyOS Package Installer's AUR page,
or `cachy-update` — no manual downloads.

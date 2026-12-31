#!/usr/bin/env bash
# Build distributable packages for LRfiles:
#   - dist/lrfiles_<version>_<arch>.deb            (Debian / Ubuntu / Mint / ...)
#   - dist/lrfiles-<version>-1.<arch>.rpm          (Fedora / RHEL / openSUSE / ...)
#   - dist/lrfiles-<version>-linux-<arch>.tar.gz   (portable tarball)
#   - dist/lrfiles-linux-<arch>.tar.gz             (stable-name tarball used by install.sh)
#   - dist/lrfiles-installer.sh                    (single self-contained installer file)
#   - dist/SHA256SUMS                              (checksums for the files above)
#
# Requirements:
#   - Rust toolchain + GTK 4.10+ development packages (to build the binary)
#   - nfpm (https://nfpm.goreleaser.com) for .deb/.rpm creation:
#       CachyOS/Arch: yay -S nfpm   (or download the static release binary)
#       Go:           go install github.com/goreleaser/nfpm/v2/cmd/nfpm@latest
#     Set NFPM=/path/to/nfpm to use a specific binary. If nfpm is missing,
#     the tarballs, self-contained installer and SHA256SUMS are still built.
#   - rsvg-convert (optional, for PNG icons inside the tarball)

set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)"
case "$(uname -m)" in
    x86_64|amd64) ARCH="amd64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    armv7l|armhf) ARCH="armhf" ;;
    *) ARCH="$(uname -m)" ;;
esac
NFPM="${NFPM:-$(command -v nfpm || true)}"
DIST="$ROOT/dist"
STAGE="$ROOT/target/package-stage"
mkdir -p "$DIST"

echo "==> Building LRfiles $VERSION ($ARCH)…"
cargo build --release

# --- Portable tarball (works on any distro when the runtime deps are present) ---
echo "==> Creating portable tarball…"
rm -rf "$STAGE"
mkdir -p "$STAGE/lrfiles-$VERSION/usr/bin" \
         "$STAGE/lrfiles-$VERSION/usr/share/applications" \
         "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/scalable/apps" \
         "$STAGE/lrfiles-$VERSION/usr/share/licenses/lrfiles" \
         "$STAGE/lrfiles-$VERSION/usr/share/metainfo"
install -m 0755 target/release/lrfiles "$STAGE/lrfiles-$VERSION/usr/bin/lrfiles"
install -m 0644 assets/org.lrfiles.LRfiles.desktop "$STAGE/lrfiles-$VERSION/usr/share/applications/"
install -m 0644 assets/org.lrfiles.LRfiles.svg "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/scalable/apps/"
install -m 0644 assets/org.lrfiles.LRfiles.metainfo.xml "$STAGE/lrfiles-$VERSION/usr/share/metainfo/"
install -m 0644 LICENSE "$STAGE/lrfiles-$VERSION/usr/share/licenses/lrfiles/LICENSE"
install -m 0644 README.md "$STAGE/lrfiles-$VERSION/README.md"
if command -v rsvg-convert >/dev/null 2>&1; then
    for size in 128 256; do
        mkdir -p "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/${size}x${size}/apps"
        rsvg-convert -w "$size" -h "$size" assets/org.lrfiles.LRfiles.svg \
            -o "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/${size}x${size}/apps/org.lrfiles.LRfiles.png"
    done
fi
TARBALL_NAME="lrfiles-${VERSION}-linux-${ARCH}.tar.gz"
TARBALL="$DIST/$TARBALL_NAME"
tar -C "$STAGE" -czf "$TARBALL" "lrfiles-$VERSION"
echo "    $TARBALL"

# Stable-named copy so the one-line installer can always use
#   .../releases/latest/download/lrfiles-linux-<arch>.tar.gz
STABLE_TARBALL_NAME="lrfiles-linux-${ARCH}.tar.gz"
STABLE_TARBALL="$DIST/$STABLE_TARBALL_NAME"
cp -f "$TARBALL" "$STABLE_TARBALL"

# --- .deb and .rpm (optional, needs nfpm) ---
DEB_NAME="lrfiles_${VERSION}_${ARCH}.deb"
RPM_NAME="lrfiles-${VERSION}-1.${ARCH}.rpm"
if [[ -n "$NFPM" && -x "$NFPM" ]]; then
    TMP_CFG="$(mktemp --suffix=.yaml)"
    trap 'rm -f "$TMP_CFG"' EXIT
    sed -e "s/__VERSION__/$VERSION/g" -e "s/__ARCH__/$ARCH/g" packaging/nfpm.yaml > "$TMP_CFG"

    echo "==> Building .deb (Debian/Ubuntu)…"
    "$NFPM" package --config "$TMP_CFG" --packager deb --target "$DIST/$DEB_NAME"
    echo "==> Building .rpm (Fedora/openSUSE/RHEL)…"
    "$NFPM" package --config "$TMP_CFG" --packager rpm --target "$DIST/$RPM_NAME"
    rm -f "$TMP_CFG"
    trap - EXIT
else
    echo
    echo "note: nfpm was not found, so .deb and .rpm packages were skipped."
    echo "      Install nfpm (https://nfpm.goreleaser.com) or set NFPM=/path/to/nfpm, then rerun."
    rm -f "$DIST/$DEB_NAME" "$DIST/$RPM_NAME" 2>/dev/null || true
fi

# --- Checksums ---
ASSETS=("$TARBALL_NAME" "$STABLE_TARBALL_NAME")
if [[ -f "$DIST/$DEB_NAME" ]]; then ASSETS+=("$DEB_NAME"); fi
if [[ -f "$DIST/$RPM_NAME" ]]; then ASSETS+=("$RPM_NAME"); fi
(
    cd "$DIST"
    sha256sum "${ASSETS[@]}" > SHA256SUMS
)
echo "==> SHA256SUMS written"

# --- Single self-contained installer (everything embedded in one file) ---
echo "==> Building self-contained installer…"
TARBALL_SHA="$(sha256sum "$STABLE_TARBALL" | awk '{print $1}')"
PAYLOAD_B64="$STAGE/payload.b64"
base64 "$STABLE_TARBALL" > "$PAYLOAD_B64"
INSTALLER="$DIST/lrfiles-installer.sh"
awk -v version="$VERSION" -v arch="$ARCH" -v sha="$TARBALL_SHA" -v payload_file="$PAYLOAD_B64" '
    $0 == "__PAYLOAD__" {
        while ((getline line < payload_file) > 0) print line
        close(payload_file)
        next
    }
    {
        gsub(/__VERSION__/, version)
        gsub(/__ARCH__/, arch)
        gsub(/__TARBALL_SHA256__/, sha)
        print
    }
' packaging/selfextract.sh > "$INSTALLER"
chmod 0755 "$INSTALLER"
rm -f "$PAYLOAD_B64"
echo "    $INSTALLER"

# --- Arch / CachyOS AUR packaging (lrfiles-bin) ---
if [[ "$ARCH" == "amd64" ]]; then
    echo "==> Generating AUR package files (lrfiles-bin)…"
    packaging/build-aur.sh "$STABLE_TARBALL" "$VERSION" "$DIST/aur/lrfiles-bin"
fi

echo
echo "Build artifacts written to $DIST:"
ls -lh "$DIST" | sed 's/^/    /'

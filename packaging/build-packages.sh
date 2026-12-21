#!/usr/bin/env bash
# Build distributable packages for LRfiles:
#   - dist/lrfiles_<version>_<arch>.deb        (Debian / Ubuntu / Mint / ...)
#   - dist/lrfiles-<version>-1.<arch>.rpm      (Fedora / RHEL / openSUSE / ...)
#   - dist/lrfiles-<version>-linux-<arch>.tar.gz (portable tarball)
#
# Requirements:
#   - Rust toolchain + GTK 4.10+ development packages (to build the binary)
#   - nfpm (https://nfpm.goreleaser.com) for .deb/.rpm creation:
#       CachyOS/Arch: yay -S nfpm   (or download the static release binary)
#       Go:           go install github.com/goreleaser/nfpm/v2/cmd/nfpm@latest
#     Set NFPM=/path/to/nfpm to use a specific binary.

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
         "$STAGE/lrfiles-$VERSION/usr/share/licenses/lrfiles"
install -m 0755 target/release/lrfiles "$STAGE/lrfiles-$VERSION/usr/bin/lrfiles"
install -m 0644 assets/org.lrfiles.LRfiles.desktop "$STAGE/lrfiles-$VERSION/usr/share/applications/"
install -m 0644 assets/org.lrfiles.LRfiles.svg "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/scalable/apps/"
install -m 0644 LICENSE "$STAGE/lrfiles-$VERSION/usr/share/licenses/lrfiles/LICENSE"
install -m 0644 README.md "$STAGE/lrfiles-$VERSION/README.md"
if command -v rsvg-convert >/dev/null 2>&1; then
    for size in 128 256; do
        mkdir -p "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/${size}x${size}/apps"
        rsvg-convert -w "$size" -h "$size" assets/org.lrfiles.LRfiles.svg \
            -o "$STAGE/lrfiles-$VERSION/usr/share/icons/hicolor/${size}x${size}/apps/org.lrfiles.LRfiles.png"
    done
fi
TARBALL="$DIST/lrfiles-$VERSION-linux-$ARCH.tar.gz"
tar -C "$STAGE" -czf "$TARBALL" "lrfiles-$VERSION"
echo "    $TARBALL"

if [[ -z "$NFPM" || ! -x "$NFPM" ]]; then
    echo
    echo "note: nfpm was not found, so .deb and .rpm packages were skipped."
    echo "      Install nfpm (https://nfpm.goreleaser.com) or set NFPM=/path/to/nfpm, then rerun."
    exit 0
fi

TMP_CFG="$(mktemp --suffix=.yaml)"
trap 'rm -f "$TMP_CFG"' EXIT
sed -e "s/__VERSION__/$VERSION/g" -e "s/__ARCH__/$ARCH/g" packaging/nfpm.yaml > "$TMP_CFG"

echo "==> Building .deb (Debian/Ubuntu)…"
"$NFPM" package --config "$TMP_CFG" --packager deb --target "$DIST/lrfiles_${VERSION}_${ARCH}.deb"
echo "==> Building .rpm (Fedora/openSUSE/RHEL)…"
"$NFPM" package --config "$TMP_CFG" --packager rpm --target "$DIST/lrfiles-${VERSION}-1.${ARCH}.rpm"

echo
echo "Packages written to $DIST:"
ls -lh "$DIST" | sed 's/^/    /'

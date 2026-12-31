#!/usr/bin/env bash
# Generate an AUR-ready package directory for lrfiles-bin from a built
# release tarball.
#
# Usage:
#   packaging/build-aur.sh [TARBALL] [VERSION] [OUTDIR]
#
# Defaults:
#   TARBALL = dist/lrfiles-<VERSION>-linux-amd64.tar.gz
#   VERSION = version from Cargo.toml
#   OUTDIR  = dist/aur/lrfiles-bin
#
# The generated directory contains PKGBUILD and .SRCINFO with the exact
# SHA-256 of the release tarball, ready to push to the AUR:
#   git clone ssh://aur@aur.archlinux.org/lrfiles-bin.git
#   cp dist/aur/lrfiles-bin/{PKGBUILD,.SRCINFO} lrfiles-bin/
#   cd lrfiles-bin && git add PKGBUILD .SRCINFO && git commit -m "lrfiles-bin <version>" && git push

set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${2:-$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)}"
TARBALL="${1:-$ROOT/dist/lrfiles-${VERSION}-linux-amd64.tar.gz}"
OUT="${3:-$ROOT/dist/aur/lrfiles-bin}"

if [[ ! -f "$TARBALL" ]]; then
    echo "error: release tarball not found: $TARBALL" >&2
    echo "       Run packaging/build-packages.sh first or pass the tarball path." >&2
    exit 1
fi

SHA256="$(sha256sum "$TARBALL" | awk '{print $1}')"
rm -rf "$OUT"
mkdir -p "$OUT"

sed -e "s/__VERSION__/$VERSION/g" -e "s/__SHA256__/$SHA256/g" \
    packaging/aur/lrfiles-bin/PKGBUILD.in > "$OUT/PKGBUILD"
sed -e "s/__VERSION__/$VERSION/g" -e "s/__SHA256__/$SHA256/g" \
    packaging/aur/lrfiles-bin/.SRCINFO.in > "$OUT/.SRCINFO"
chmod 0644 "$OUT/PKGBUILD" "$OUT/.SRCINFO"

# If makepkg is available, verify that the generated .SRCINFO matches what
# makepkg itself derives from the PKGBUILD.
if command -v makepkg >/dev/null 2>&1; then
    TMP_SRCINFO="$(mktemp)"
    if (cd "$OUT" && makepkg --printsrcinfo > "$TMP_SRCINFO" 2>/dev/null); then
        if ! diff -u "$OUT/.SRCINFO" "$TMP_SRCINFO" >/dev/null 2>&1; then
            cp "$TMP_SRCINFO" "$OUT/.SRCINFO"
        fi
    fi
    rm -f "$TMP_SRCINFO"
fi

echo "AUR package files written to $OUT"
echo "  PKGBUILD, .SRCINFO  (sha256: $SHA256)"

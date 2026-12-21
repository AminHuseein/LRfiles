#!/usr/bin/env bash
# LRfiles installer / uninstaller — works on CachyOS, Arch, Debian, Ubuntu,
# Fedora, openSUSE and other Linux distributions with a Rust toolchain and
# GTK 4.10+ development packages.
#
#   ./install.sh                     install for the current user (~/.local, no root)
#   ./install.sh --uninstall         remove the per-user installation
#   ./install.sh --system            install system-wide under /usr/local (uses sudo if needed)
#   ./install.sh --system --uninstall
#
# The application, launcher entry and icon are installed; your configuration
# in ~/.config/lrfiles is never touched.

set -euo pipefail

APP_ID="org.lrfiles.LRfiles"
BIN_NAME="lrfiles"
APP_NAME="LRfiles"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
SRC_DESKTOP="$SCRIPT_DIR/assets/$APP_ID.desktop"
SRC_ICON="$SCRIPT_DIR/assets/$APP_ID.svg"

usage() {
    cat <<EOF
Usage: ./install.sh [OPTIONS]

Install $APP_NAME with its application-menu launcher and icon.

Options:
  (no option)     Install for the current user under ~/.local (no root needed)
  --uninstall     Remove the installation (combine with --system for system-wide)
  --system        Install system-wide under /usr/local (uses sudo if not root)
  -h, --help      Show this help

After installing, look for "$APP_NAME" / "ملفات LR" in your application menu
or launcher. Run ./install.sh --uninstall to remove it.
EOF
}

suggest_deps() {
    echo "Install a Rust toolchain and the GTK 4.10+ development files, for example:" >&2
    if command -v pacman >/dev/null 2>&1; then
        echo "  CachyOS / Arch:   sudo pacman -S --needed base-devel rust gtk4 pkgconf" >&2
        echo "  Optional extras:  sudo pacman -S --needed udisks2 p7zip unzip" >&2
    elif command -v apt-get >/dev/null 2>&1; then
        echo "  Debian / Ubuntu:  sudo apt install build-essential cargo rustc libgtk-4-dev pkg-config" >&2
        echo "                    (needs GTK 4.10+: Debian 13+, Ubuntu 23.04+ / 24.04+)" >&2
        echo "  Optional extras:  sudo apt install udisks2 p7zip-full unzip" >&2
    elif command -v dnf >/dev/null 2>&1; then
        echo "  Fedora:           sudo dnf install gcc cargo rust pkgconf-pkg-config gtk4-devel" >&2
        echo "  Optional extras:  sudo dnf install udisks2 p7zip p7zip-plugins unzip" >&2
    elif command -v zypper >/dev/null 2>&1; then
        echo "  openSUSE:         sudo zypper install gcc cargo rust pkg-config gtk4-devel" >&2
        echo "  Optional extras:  sudo zypper install udisks2 7zip unzip" >&2
    else
        echo "  Install Rust, pkg-config and your distribution's GTK 4.10+ development package." >&2
        echo "  Optional runtime extras: udisks2 (udisksctl), util-linux (lsblk), 7zip/p7zip or zip, unzip." >&2
    fi
}

SCOPE="user"
ACTION="install"
for arg in "$@"; do
    case "$arg" in
        --system) SCOPE="system" ;;
        --uninstall) ACTION="uninstall" ;;
        -h|--help) usage; exit 0 ;;
        *)
            echo "error: unknown option '$arg'" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [[ "$SCOPE" == "system" ]]; then
    PREFIX="${PREFIX:-/usr/local}"
    BIN_DIR="$PREFIX/bin"
    DATA_DIR="$PREFIX/share"
    SUDO=""
    if [[ "$(id -u)" -ne 0 ]]; then
        if command -v sudo >/dev/null 2>&1; then
            SUDO="sudo"
        else
            echo "error: system-wide installation needs root (or sudo)." >&2
            exit 1
        fi
    fi
else
    BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
    SUDO=""
fi

APP_DIR="$DATA_DIR/applications"
ICON_BASE="$DATA_DIR/icons/hicolor"
ICON_DIR="$ICON_BASE/scalable/apps"
DESKTOP_FILE="$APP_DIR/$APP_ID.desktop"
BIN_PATH="$BIN_DIR/$BIN_NAME"

run() {
    if [[ -n "$SUDO" ]]; then
        "$SUDO" "$@"
    else
        "$@"
    fi
}

refresh_caches() {
    if [[ -d "$APP_DIR" ]] && command -v update-desktop-database >/dev/null 2>&1; then
        run update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
    fi
    if [[ -d "$ICON_BASE" ]] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
        run gtk-update-icon-cache -q -t "$ICON_BASE" >/dev/null 2>&1 || true
    fi
}

# Quote a single executable path for the Exec= key of a desktop entry.
desktop_exec_quote() {
    local p="$1"
    if [[ "$p" =~ [[:space:]] ]]; then
        p="${p//\\/\\\\}"
        p="${p//\"/\\\"}"
        p="${p//\$/\\\$}"
        p="${p//\`/\\\`}"
        printf '"%s"' "$p"
    else
        printf '%s' "$p"
    fi
}

if [[ "$ACTION" == "uninstall" ]]; then
    run rm -f "$BIN_PATH" "$DESKTOP_FILE" "$ICON_DIR/$APP_ID.svg"
    for size in 128 256; do
        run rm -f "$ICON_BASE/${size}x${size}/apps/$APP_ID.png" 2>/dev/null || true
    done
    refresh_caches
    echo "$APP_NAME uninstalled ($SCOPE)."
    echo "Your settings in ${XDG_CONFIG_HOME:-$HOME/.config}/lrfiles were left untouched."
    exit 0
fi

if [[ ! -f "$SRC_DESKTOP" || ! -f "$SRC_ICON" ]]; then
    echo "error: assets missing; run this script from the LRfiles source folder." >&2
    exit 1
fi

# Early, distro-aware checks so a missing dependency produces a useful hint.
MISSING_BUILD_TOOLS=0
if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo (Rust) was not found." >&2
    MISSING_BUILD_TOOLS=1
fi
if command -v pkg-config >/dev/null 2>&1; then
    if ! pkg-config --exists gtk4; then
        echo "error: the GTK 4 development package (gtk4.pc) was not found." >&2
        MISSING_BUILD_TOOLS=1
    fi
fi
if [[ "$MISSING_BUILD_TOOLS" -ne 0 ]]; then
    suggest_deps
    exit 1
fi

echo "==> Building $APP_NAME (cargo build --release)…"
if ! (cd "$SCRIPT_DIR" && cargo build --release); then
    echo >&2
    echo "error: build failed. Make sure Rust and GTK 4.10+ development packages are installed." >&2
    suggest_deps
    exit 1
fi

echo "==> Installing files ($SCOPE)…"
run install -d "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
run install -m 0755 "$SCRIPT_DIR/target/release/$BIN_NAME" "$BIN_PATH"

# Point Exec= at the installed binary so the launcher works even when
# ~/.local/bin is not in the desktop session's PATH.
EXEC_VALUE="$(desktop_exec_quote "$BIN_PATH")"
TMP_DESKTOP="$(mktemp --suffix=.desktop)"
awk -v exec_line="Exec=$EXEC_VALUE" '{ if ($0 ~ /^Exec=/) print exec_line; else print }' "$SRC_DESKTOP" > "$TMP_DESKTOP"
if command -v desktop-file-validate >/dev/null 2>&1; then
    if ! desktop-file-validate "$TMP_DESKTOP" >/dev/null; then
        echo "error: generated desktop entry failed validation." >&2
        rm -f "$TMP_DESKTOP"
        exit 1
    fi
fi
run install -m 0644 "$TMP_DESKTOP" "$DESKTOP_FILE"
rm -f "$TMP_DESKTOP"
run install -m 0644 "$SRC_ICON" "$ICON_DIR/$APP_ID.svg"

# Also install common PNG sizes for launchers/docks that prefer bitmaps.
if command -v rsvg-convert >/dev/null 2>&1; then
    for size in 128 256; do
        TMP_PNG="$(mktemp --suffix=.png)"
        if rsvg-convert -w "$size" -h "$size" "$SRC_ICON" -o "$TMP_PNG" 2>/dev/null; then
            run install -d "$ICON_BASE/${size}x${size}/apps"
            run install -m 0644 "$TMP_PNG" "$ICON_BASE/${size}x${size}/apps/$APP_ID.png"
        fi
        rm -f "$TMP_PNG"
    done
fi

refresh_caches

echo
echo "$APP_NAME installed ($SCOPE):"
echo "  binary:   $BIN_PATH"
echo "  launcher: $DESKTOP_FILE"
echo "  icon:     $ICON_DIR/$APP_ID.svg"
echo
if [[ "$SCOPE" == "user" ]]; then
    case ":$PATH:" in
        *":$BIN_DIR:"*) ;;
        *)
            echo "Note: $BIN_DIR is not in your current shell PATH."
            echo "  You can launch it from the application menu or launcher as \"$APP_NAME\","
            echo "  or run it with the full path: $BIN_PATH"
            echo "  To use the 'lrfiles' command in a terminal, add this to ~/.bashrc or ~/.zshrc:"
            echo "      export PATH=\"\$HOME/.local/bin:\$PATH\""
            echo
            ;;
    esac
fi
echo "Look for \"$APP_NAME\" (Arabic: \"ملفات LR\") in your application menu or launcher."
if [[ "$SCOPE" == "system" ]]; then
    echo "To uninstall later, run: ./install.sh --system --uninstall"
else
    echo "To uninstall later, run: ./install.sh --uninstall"
fi

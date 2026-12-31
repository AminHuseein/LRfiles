#!/usr/bin/env bash
# LRfiles installer / uninstaller.
#
# Works in two ways:
#   1. From a source checkout (this file sits next to assets/):
#        ./install.sh [--system] [--uninstall]
#      Builds the release binary with Cargo and installs it with the launcher
#      entry and icons.  Needs Rust + GTK 4.10+ development packages.
#
#   2. Standalone / one line (no source checkout needed):
#        curl -fsSL https://raw.githubusercontent.com/AminHuseein/LRfiles/main/install.sh | bash
#      Downloads the latest prebuilt release for x86_64 Linux, verifies its
#      SHA-256 checksum, installs GTK 4 runtime automatically if it is missing,
#      and installs the app for the current user (~/.local, no root needed).
#      Pass options after `--`, e.g. `| bash -s -- --system` or `--uninstall`.
#
# The app, launcher entry and icon are installed; your configuration in
# ~/.config/lrfiles is never touched.
#
# For a single self-contained file that embeds the program, launcher and
# icons (no download during install), use the `lrfiles-installer.sh` asset
# attached to each GitHub release:
#        curl -fsSL https://github.com/AminHuseein/LRfiles/releases/latest/download/lrfiles-installer.sh | bash

set -euo pipefail

# When this script is piped to bash (curl ... | bash), early exits (--help,
# --uninstall, errors) would close the pipe while curl is still writing the
# rest of the file. Drain stdin on exit so curl finishes cleanly without EPIPE.
if [[ -z "${BASH_SOURCE[0]:-}" || ! -f "${BASH_SOURCE[0]:-}" ]] && [[ ! -t 0 ]]; then
    trap 'cat >/dev/null 2>&1 || true' EXIT
fi

APP_ID="org.lrfiles.LRfiles"
BIN_NAME="lrfiles"
APP_NAME="LRfiles"
REPO="AminHuseein/LRfiles"
GH_BASE="https://github.com/$REPO"

if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]:-}" ]]; then
    SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
else
    SCRIPT_DIR=""
fi
SRC_DESKTOP="${SCRIPT_DIR:+$SCRIPT_DIR/assets/$APP_ID.desktop}"
SRC_ICON="${SCRIPT_DIR:+$SCRIPT_DIR/assets/$APP_ID.svg}"

usage() {
    cat <<EOF
Usage: install.sh [OPTIONS]

Install $APP_NAME with its application-menu launcher and icon.

Options:
  (no option)     Install for the current user under ~/.local (no root needed)
  --uninstall     Remove the installation (combine with --system for system-wide)
  --system        Install system-wide under /usr/local (uses sudo if not root)
  -h, --help      Show this help

One-line install without cloning the repository:
  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash
  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- --system

Self-contained single-file installer (embeds the binary, launcher and icons):
  curl -fsSL $GH_BASE/releases/latest/download/lrfiles-installer.sh | bash

After installing, look for "$APP_NAME" / "ملفات LR" in your application menu
or launcher. Run with --uninstall to remove it.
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

if [[ "$(id -u)" -eq 0 ]]; then
    ROOT_SUDO=""
elif command -v sudo >/dev/null 2>&1; then
    ROOT_SUDO="sudo"
else
    ROOT_SUDO="__none__"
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

run_root() {
    if [[ -z "$ROOT_SUDO" ]]; then
        "$@"
    elif [[ "$ROOT_SUDO" == "__none__" ]]; then
        echo "error: administrator privileges (sudo) are required to install the missing GTK 4 runtime." >&2
        return 1
    else
        sudo "$@"
    fi
}

refresh_caches() {
    if [[ -d "$APP_DIR" ]] && command -v update-desktop-database >/dev/null 2>&1; then
        run update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
    fi
    if [[ -d "$ICON_BASE" ]] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
        run gtk-update-icon-cache -q -t "$ICON_BASE" >/dev/null 2>&1 || true
    fi
    # KDE caches MIME associations and application menus; refresh so LRfiles is
    # registered as an inode/directory handler right away (no logout needed).
    if [[ "$(id -u)" -ne 0 ]]; then
        if command -v kbuildsycoca6 >/dev/null 2>&1; then
            kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
        elif command -v kbuildsycoca5 >/dev/null 2>&1; then
            kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
        fi
    fi
}

# Install the org.freedesktop.FileManager1 D-Bus service. Browsers such as
# Chromium/Brave use this interface for "Show in folder"; our on-demand service
# opens LRfiles when it is the default handler for inode/directory and
# delegates to the configured default file manager otherwise.
install_file_manager1_service() {
    local svc_dir="$DATA_DIR/dbus-1/services"
    local exec_quoted tmp
    exec_quoted="$(desktop_exec_quote "$BIN_PATH")"
    tmp="$(mktemp)"
    {
        echo "[D-BUS Service]"
        echo "Name=org.freedesktop.FileManager1"
        echo "Exec=$exec_quoted --file-manager1"
    } > "$tmp"
    run install -d "$svc_dir"
    run install -m 0644 "$tmp" "$svc_dir/org.freedesktop.FileManager1.service"
    rm -f "$tmp"

    # KDE starts plasma-dolphin.service at login and that daemon permanently owns
    # org.freedesktop.FileManager1, bypassing the default file manager. Redirect
    # that user service to our on-demand FileManager1 handler via a drop-in
    # override (reversible on uninstall). Our handler opens LRfiles when it is
    # the default and otherwise delegates to the configured default file manager.
    if [[ "$(id -u)" -ne 0 ]] && command -v systemctl >/dev/null 2>&1; then
        if systemctl --user list-unit-files --no-legend plasma-dolphin.service 2>/dev/null | grep -q '^plasma-dolphin\.service'; then
            local cfg_base="${XDG_CONFIG_HOME:-$HOME/.config}"
            local dropin_dir="$cfg_base/systemd/user/plasma-dolphin.service.d"
            mkdir -p "$dropin_dir"
            {
                echo "[Service]"
                echo "ExecStart="
                echo "ExecStart=$exec_quoted --file-manager1"
                echo "KillMode=process"
            } > "$dropin_dir/lrfiles.conf"
            systemctl --user unmask plasma-dolphin.service >/dev/null 2>&1 || true
            systemctl --user daemon-reload >/dev/null 2>&1 || true
            systemctl --user stop plasma-dolphin.service >/dev/null 2>&1 || true
            echo "    KDE Dolphin background service redirected so 'Show in folder' follows your default file manager"
        fi
    fi
}

remove_file_manager1_service() {
    local svc_dir="$DATA_DIR/dbus-1/services"
    run rm -f "$svc_dir/org.freedesktop.FileManager1.service"
    if [[ "$(id -u)" -ne 0 ]] && command -v systemctl >/dev/null 2>&1; then
        local cfg_base="${XDG_CONFIG_HOME:-$HOME/.config}"
        local dropin_dir="$cfg_base/systemd/user/plasma-dolphin.service.d"
        if [[ -f "$dropin_dir/lrfiles.conf" ]]; then
            rm -f "$dropin_dir/lrfiles.conf"
            rmdir "$dropin_dir" 2>/dev/null || true
            if systemctl --user list-unit-files --no-legend plasma-dolphin.service 2>/dev/null | grep -q '^plasma-dolphin\.service'; then
                systemctl --user daemon-reload >/dev/null 2>&1 || true
                systemctl --user unmask plasma-dolphin.service >/dev/null 2>&1 || true
                systemctl --user start plasma-dolphin.service >/dev/null 2>&1 || true
            fi
        fi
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

fetch_url() {
    local url="$1" out="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 3 --connect-timeout 20 -o "$out" "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$out" "$url"
    else
        echo "error: curl or wget is required to download LRfiles." >&2
        return 1
    fi
}

has_gtk4_runtime() {
    if command -v ldconfig >/dev/null 2>&1 && ldconfig -p 2>/dev/null | grep -q 'libgtk-4\.so\.1'; then
        return 0
    fi
    local d
    for d in /usr/lib /usr/lib64 /usr/lib/x86_64-linux-gnu /usr/lib/aarch64-linux-gnu /usr/lib/arm-linux-gnueabihf /lib /lib64; do
        if [[ -e "$d/libgtk-4.so.1" ]]; then
            return 0
        fi
    done
    return 1
}

ensure_gtk4_runtime() {
    if has_gtk4_runtime; then
        return 0
    fi
    echo "==> GTK 4 runtime was not found; installing it…"
    if command -v apt-get >/dev/null 2>&1; then
        run_root apt-get update
        run_root apt-get install -y libgtk-4-1
    elif command -v dnf >/dev/null 2>&1; then
        run_root dnf install -y gtk4
    elif command -v yum >/dev/null 2>&1; then
        run_root yum install -y gtk4
    elif command -v pacman >/dev/null 2>&1; then
        run_root pacman -S --needed --noconfirm gtk4
    elif command -v zypper >/dev/null 2>&1; then
        run_root zypper --non-interactive install gtk4
    else
        echo "error: GTK 4 runtime (libgtk-4.so.1) is missing and no supported package manager was found." >&2
        echo "Install the GTK 4.10+ runtime for your distribution and re-run the installer." >&2
        return 1
    fi
    if ! has_gtk4_runtime; then
        echo "error: GTK 4 runtime is still missing after installation." >&2
        return 1
    fi
}

print_path_note() {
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
}

print_done() {
    echo
    echo "$APP_NAME installed ($SCOPE):"
    echo "  binary:   $BIN_PATH"
    echo "  launcher: $DESKTOP_FILE"
    echo "  icon:     $ICON_DIR/$APP_ID.svg"
    echo
    print_path_note
    echo "Look for \"$APP_NAME\" (Arabic: \"ملفات LR\") in your application menu or launcher."
    if [[ "$SCOPE" == "system" ]]; then
        echo "To uninstall later, run: ./install.sh --system --uninstall"
    else
        echo "To uninstall later, run: ./install.sh --uninstall"
    fi
}

# Install an already-built/unpacked tree:
#   install_tree <binary> <desktop> <svg-icon> [png-128] [png-256]
install_tree() {
    local src_bin="$1" src_desktop="$2" src_icon="$3" src_png128="${4:-}" src_png256="${5:-}"
    if [[ ! -f "$src_bin" || ! -f "$src_desktop" || ! -f "$src_icon" ]]; then
        echo "error: installation files are missing." >&2
        return 1
    fi
    echo "==> Installing files ($SCOPE)…"
    run install -d "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
    run install -m 0755 "$src_bin" "$BIN_PATH"

    # Point Exec= at the installed binary so the launcher works even when
    # ~/.local/bin is not in the desktop session's PATH.
    local exec_value tmp_desktop
    exec_value="$(desktop_exec_quote "$BIN_PATH")"
    tmp_desktop="$(mktemp --suffix=.desktop)"
    awk -v exec_line="Exec=$exec_value %U" '{ if ($0 ~ /^Exec=/) print exec_line; else print }' "$src_desktop" > "$tmp_desktop"
    if command -v desktop-file-validate >/dev/null 2>&1; then
        if ! desktop-file-validate "$tmp_desktop" >/dev/null; then
            echo "error: generated desktop entry failed validation." >&2
            rm -f "$tmp_desktop"
            return 1
        fi
    fi
    run install -m 0644 "$tmp_desktop" "$DESKTOP_FILE"
    rm -f "$tmp_desktop"
    run install -m 0644 "$src_icon" "$ICON_DIR/$APP_ID.svg"

    # Common PNG sizes for launchers/docks that prefer bitmaps.
    local size src tmp_png
    for size in 128 256; do
        if [[ "$size" == "128" ]]; then src="$src_png128"; else src="$src_png256"; fi
        run install -d "$ICON_BASE/${size}x${size}/apps"
        if [[ -n "$src" && -f "$src" ]]; then
            run install -m 0644 "$src" "$ICON_BASE/${size}x${size}/apps/$APP_ID.png"
        elif command -v rsvg-convert >/dev/null 2>&1; then
            tmp_png="$(mktemp --suffix=.png)"
            if rsvg-convert -w "$size" -h "$size" "$src_icon" -o "$tmp_png" 2>/dev/null; then
                run install -m 0644 "$tmp_png" "$ICON_BASE/${size}x${size}/apps/$APP_ID.png"
            fi
            rm -f "$tmp_png"
        fi
    done
    install_file_manager1_service
    refresh_caches
}

if [[ "$ACTION" == "uninstall" ]]; then
    run rm -f "$BIN_PATH" "$DESKTOP_FILE" "$ICON_DIR/$APP_ID.svg"
    for size in 128 256; do
        run rm -f "$ICON_BASE/${size}x${size}/apps/$APP_ID.png" 2>/dev/null || true
    done
    remove_file_manager1_service
    refresh_caches
    echo "$APP_NAME uninstalled ($SCOPE)."
    echo "Your settings in ${XDG_CONFIG_HOME:-$HOME/.config}/lrfiles were left untouched."
    exit 0
fi

# ======================================================================
# Mode 1: source checkout (assets/ is next to this script) → build & install
# ======================================================================
if [[ -n "$SRC_DESKTOP" && -f "$SRC_DESKTOP" && -f "$SRC_ICON" ]]; then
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
    elif ! has_gtk4_runtime; then
        echo "error: the GTK 4 development package was not found." >&2
        MISSING_BUILD_TOOLS=1
    fi
    if [[ "$MISSING_BUILD_TOOLS" -ne 0 ]]; then
        suggest_deps
        exit 1
    fi

    echo "==> Building $APP_NAME from source (cargo build --release)…"
    if ! (cd "$SCRIPT_DIR" && cargo build --release); then
        echo >&2
        echo "error: build failed. Make sure Rust and GTK 4.10+ development packages are installed." >&2
        suggest_deps
        exit 1
    fi
    install_tree \
        "$SCRIPT_DIR/target/release/$BIN_NAME" \
        "$SRC_DESKTOP" \
        "$SRC_ICON" \
        "" \
        ""
    print_done
    exit 0
fi

# ======================================================================
# Mode 2: standalone installer → download the latest prebuilt release
# ======================================================================
echo "==> LRfiles quick installer (no source checkout detected)"

case "$(uname -m)" in
    x86_64|amd64) ARCH="amd64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    armv7l|armhf) ARCH="armhf" ;;
    *) ARCH="$(uname -m)" ;;
esac

TMP_WORK="$(mktemp -d "${TMPDIR:-/tmp}/lrfiles-install.XXXXXX")"
trap 'rm -rf "$TMP_WORK"' EXIT

build_from_source_fallback() {
    if command -v cargo >/dev/null 2>&1 && command -v pkg-config >/dev/null 2>&1 && pkg-config --exists gtk4; then
        echo "==> Building LRfiles from source instead…"
        if ! fetch_url "$GH_BASE/archive/refs/heads/main.tar.gz" "$TMP_WORK/src.tar.gz"; then
            echo "error: could not download the LRfiles source archive." >&2
            return 1
        fi
        tar -xzf "$TMP_WORK/src.tar.gz" -C "$TMP_WORK"
        local src_dir
        src_dir="$(find "$TMP_WORK" -maxdepth 1 -mindepth 1 -type d -name 'LRfiles-*' | head -n 1)"
        if [[ -z "$src_dir" ]]; then
            echo "error: source archive layout is unexpected." >&2
            return 1
        fi
        local args=()
        if [[ "$SCOPE" == "system" ]]; then args+=(--system); fi
        ( cd "$src_dir" && bash ./install.sh "${args[@]}" )
        return $?
    fi
    return 1
}

ASSET_TARBALL="lrfiles-linux-$ARCH.tar.gz"
DOWNLOAD_OK=0
if [[ "$ARCH" == "amd64" ]]; then
    ensure_gtk4_runtime
    echo "==> Downloading the latest LRfiles release…"
    if fetch_url "$GH_BASE/releases/latest/download/$ASSET_TARBALL" "$TMP_WORK/$ASSET_TARBALL"; then
        if fetch_url "$GH_BASE/releases/latest/download/SHA256SUMS" "$TMP_WORK/SHA256SUMS" 2>/dev/null; then
            expected="$(awk -v f="$ASSET_TARBALL" '$2 == f || $2 == ("*" f) { print $1; exit }' "$TMP_WORK/SHA256SUMS")"
            if [[ -n "$expected" ]]; then
                actual="$(sha256sum "$TMP_WORK/$ASSET_TARBALL" | awk '{print $1}')"
                if [[ "$actual" != "$expected" ]]; then
                    echo "error: SHA-256 checksum mismatch for $ASSET_TARBALL." >&2
                    exit 1
                fi
                echo "    checksum verified"
            fi
        fi
        DOWNLOAD_OK=1
    fi
fi

if [[ "$DOWNLOAD_OK" -ne 1 ]]; then
    echo "Prebuilt $APP_NAME binaries are currently available for x86_64 Linux only (detected: $(uname -m))." >&2
    if build_from_source_fallback; then
        exit 0
    fi
    echo "error: no prebuilt binary is available for this system and the source build prerequisites are missing." >&2
    suggest_deps
    exit 1
fi

echo "==> Extracting…"
tar -xzf "$TMP_WORK/$ASSET_TARBALL" -C "$TMP_WORK"
SRC_ROOT="$(find "$TMP_WORK" -maxdepth 1 -mindepth 1 -type d -name 'lrfiles-*' | head -n 1)"
if [[ -z "$SRC_ROOT" ]]; then
    echo "error: downloaded archive layout is unexpected." >&2
    exit 1
fi

if ! install_tree \
    "$SRC_ROOT/usr/bin/$BIN_NAME" \
    "$SRC_ROOT/usr/share/applications/$APP_ID.desktop" \
    "$SRC_ROOT/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg" \
    "$SRC_ROOT/usr/share/icons/hicolor/128x128/apps/$APP_ID.png" \
    "$SRC_ROOT/usr/share/icons/hicolor/256x256/apps/$APP_ID.png"; then
    exit 1
fi

if ! command -v udisksctl >/dev/null 2>&1; then
    echo "Note: udisks2 (udisksctl) was not found. Optional This PC drive mounting/ejecting needs it."
fi
print_done

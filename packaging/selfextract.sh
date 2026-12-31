#!/usr/bin/env bash
# LRfiles __VERSION__ — self-contained single-file installer for Linux (__ARCH__).
#
# This one file embeds the LRfiles program, desktop launcher and icons, so it
# needs no source checkout and no separate downloads.
#
#   curl -fsSL https://github.com/AminHuseein/LRfiles/releases/latest/download/lrfiles-installer.sh | bash
#   curl -fsSL https://github.com/AminHuseein/LRfiles/releases/latest/download/lrfiles-installer.sh | bash -s -- --system
#   curl -fsSL https://github.com/AminHuseein/LRfiles/releases/latest/download/lrfiles-installer.sh | bash -s -- --uninstall
#
# By default it installs for the current user under ~/.local (no root needed).
# Requires GTK 4.10+ at runtime; if the GTK 4 library is missing, the installer
# tries to install it with the system package manager (sudo).
#
# Your settings in ~/.config/lrfiles are never touched.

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
VERSION="__VERSION__"
ARCH="__ARCH__"
EXPECTED_SHA256="__TARBALL_SHA256__"
REPO="AminHuseein/LRfiles"

usage() {
    cat <<EOF
Usage: lrfiles-installer.sh [OPTIONS]

Self-contained LRfiles $VERSION installer for Linux ($ARCH).

Options:
  (no option)     Install for the current user under ~/.local (no root needed)
  --uninstall     Remove the installation (combine with --system for system-wide)
  --system        Install system-wide under /usr/local (uses sudo if not root)
  -h, --help      Show this help

Examples:
  curl -fsSL https://github.com/$REPO/releases/latest/download/lrfiles-installer.sh | bash
  curl -fsSL https://github.com/$REPO/releases/latest/download/lrfiles-installer.sh | bash -s -- --system

After installing, look for "$APP_NAME" / "ملفات LR" in your application menu or
launcher, or run ~/.local/bin/lrfiles. Run with --uninstall to remove it.
EOF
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
    if [[ "$(id -u)" -ne 0 ]]; then
        if command -v kbuildsycoca6 >/dev/null 2>&1; then
            kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
        elif command -v kbuildsycoca5 >/dev/null 2>&1; then
            kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
        fi
    fi
}

# org.freedesktop.FileManager1 D-Bus service (used by Chromium/Brave "Show in
# folder" and similar apps). It delegates to whichever file manager is set as
# the default for inode/directory, so LRfiles handles it when it is the default
# and other file managers keep working when the user switches back.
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

print_done() {
    echo
    echo "$APP_NAME $VERSION installed ($SCOPE):"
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
        echo "To uninstall later, run the installer again with --system --uninstall."
    else
        echo "To uninstall later, run the installer again with --uninstall."
    fi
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

for tool in base64 tar sha256sum; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: required tool '$tool' is not installed." >&2
        exit 1
    fi
done

ensure_gtk4_runtime

TMP_WORK="$(mktemp -d "${TMPDIR:-/tmp}/lrfiles-install.XXXXXX")"
trap 'rm -rf "$TMP_WORK"' EXIT

echo "==> Extracting embedded LRfiles $VERSION files…"
base64 -d > "$TMP_WORK/payload.tar.gz" <<'__LRFILES_PAYLOAD__'
__PAYLOAD__
__LRFILES_PAYLOAD__

ACTUAL_SHA256="$(sha256sum "$TMP_WORK/payload.tar.gz" | awk '{print $1}')"
if [[ "$ACTUAL_SHA256" != "$EXPECTED_SHA256" ]]; then
    echo "error: embedded payload checksum mismatch (expected $EXPECTED_SHA256, got $ACTUAL_SHA256)." >&2
    exit 1
fi
tar -xzf "$TMP_WORK/payload.tar.gz" -C "$TMP_WORK"
SRC_ROOT="$(find "$TMP_WORK" -maxdepth 1 -mindepth 1 -type d -name 'lrfiles-*' | head -n 1)"
if [[ -z "$SRC_ROOT" ]]; then
    echo "error: embedded archive layout is unexpected." >&2
    exit 1
fi

SRC_BIN="$SRC_ROOT/usr/bin/$BIN_NAME"
SRC_DESKTOP="$SRC_ROOT/usr/share/applications/$APP_ID.desktop"
SRC_ICON="$SRC_ROOT/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"
SRC_PNG128="$SRC_ROOT/usr/share/icons/hicolor/128x128/apps/$APP_ID.png"
SRC_PNG256="$SRC_ROOT/usr/share/icons/hicolor/256x256/apps/$APP_ID.png"

if [[ ! -f "$SRC_BIN" || ! -f "$SRC_DESKTOP" || ! -f "$SRC_ICON" ]]; then
    echo "error: embedded installation files are missing." >&2
    exit 1
fi

echo "==> Installing files ($SCOPE)…"
run install -d "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
run install -m 0755 "$SRC_BIN" "$BIN_PATH"

# Point Exec= at the installed binary so the launcher works even when
# ~/.local/bin is not in the desktop session's PATH.
EXEC_VALUE="$(desktop_exec_quote "$BIN_PATH")"
TMP_DESKTOP="$(mktemp --suffix=.desktop)"
awk -v exec_line="Exec=$EXEC_VALUE %U" '{ if ($0 ~ /^Exec=/) print exec_line; else print }' "$SRC_DESKTOP" > "$TMP_DESKTOP"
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

for size in 128 256; do
    if [[ "$size" == "128" ]]; then SRC_PNG="$SRC_PNG128"; else SRC_PNG="$SRC_PNG256"; fi
    run install -d "$ICON_BASE/${size}x${size}/apps"
    if [[ -f "$SRC_PNG" ]]; then
        run install -m 0644 "$SRC_PNG" "$ICON_BASE/${size}x${size}/apps/$APP_ID.png"
    elif command -v rsvg-convert >/dev/null 2>&1; then
        TMP_PNG="$(mktemp --suffix=.png)"
        if rsvg-convert -w "$size" -h "$size" "$SRC_ICON" -o "$TMP_PNG" 2>/dev/null; then
            run install -m 0644 "$TMP_PNG" "$ICON_BASE/${size}x${size}/apps/$APP_ID.png"
        fi
        rm -f "$TMP_PNG"
    fi
done
install_file_manager1_service
refresh_caches

if ! command -v udisksctl >/dev/null 2>&1; then
    echo "Note: udisks2 (udisksctl) was not found. Optional This PC drive mounting/ejecting needs it."
fi
print_done

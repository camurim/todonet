#!/usr/bin/env bash
set -euo pipefail

# NetTodo Linux Installer / Uninstaller (User-level & System-level)
# Follows Freedesktop / XDG specifications (binary, hicolor icon, .desktop launcher).

APP_ID="nettodo"
APP_NAME="NetTodo"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SCOPE="user"
ACTION="install"
AUTO_BUILD=1

usage() {
    cat <<EOF
Usage: $0 [OPTIONS]

Options:
  --user          Install/uninstall for the current user only (default, no sudo)
                  Bin:     ~/.local/bin/nettodo
                  Icon:    ~/.local/share/icons/hicolor/256x256/apps/nettodo.png
                  Desktop: ~/.local/share/applications/nettodo.desktop

  --system        Install/uninstall system-wide for all users (requires sudo/root)
                  Bin:     /usr/local/bin/nettodo
                  Icon:    /usr/local/share/icons/hicolor/256x256/apps/nettodo.png
                  Desktop: /usr/local/share/applications/nettodo.desktop

  --uninstall     Remove installed binary, icon, and desktop launcher
  --no-build      Fail instead of building automatically if binary is missing
  -h, --help      Show this help message

Examples:
  ./install.sh --user
  sudo ./install.sh --system
  ./install.sh --uninstall --user
  sudo ./install.sh --uninstall --system
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --user)
            SCOPE="user"
            shift
            ;;
        --system)
            SCOPE="system"
            shift
            ;;
        --uninstall)
            ACTION="uninstall"
            shift
            ;;
        --no-build)
            AUTO_BUILD=0
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "ERROR: Unknown option: $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

if [[ "$SCOPE" == "system" ]]; then
    if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
        echo "ERROR: System-wide $ACTION requires root privileges." >&2
        echo "Run: sudo $0 --system$([[ "$ACTION" == "uninstall" ]] && echo " --uninstall")" >&2
        exit 1
    fi
    BIN_DIR="/usr/local/bin"
    SHARE_DIR="/usr/local/share"
    PIXMAPS_DIR="/usr/share/pixmaps"
else
    BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
    SHARE_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
    PIXMAPS_DIR=""
fi

ICON_DIR="$SHARE_DIR/icons/hicolor/256x256/apps"
APPS_DIR="$SHARE_DIR/applications"

BIN_TARGET="$BIN_DIR/$APP_ID"
ICON_TARGET="$ICON_DIR/$APP_ID.png"
DESKTOP_TARGET="$APPS_DIR/$APP_ID.desktop"

refresh_desktop_caches() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -f -t "$SHARE_DIR/icons/hicolor" 2>/dev/null || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$APPS_DIR" 2>/dev/null || true
    fi
}

find_or_build_binary() {
    if [[ -x "$SCRIPT_DIR/dist/nettodo-linux-x64" ]]; then
        echo "$SCRIPT_DIR/dist/nettodo-linux-x64"
        return 0
    fi
    if [[ -x "$SCRIPT_DIR/target/release/nettodo" ]]; then
        echo "$SCRIPT_DIR/target/release/nettodo"
        return 0
    fi
    if [[ "$AUTO_BUILD" -eq 1 ]]; then
        echo "==> Release binary not found. Building with ./build.sh linux..." >&2
        (cd "$SCRIPT_DIR" && ./build.sh linux) >&2
        echo "$SCRIPT_DIR/dist/nettodo-linux-x64"
        return 0
    fi
    echo "ERROR: Release binary not found (run './build.sh linux' first)." >&2
    exit 1
}

do_install() {
    local src_bin
    src_bin="$(find_or_build_binary)"
    local src_icon="$SCRIPT_DIR/assets/icon.png"

    if [[ ! -f "$src_icon" ]]; then
        echo "ERROR: Icon file not found: $src_icon" >&2
        exit 1
    fi

    echo "==> Installing $APP_NAME ($SCOPE scope)..."
    install -d "$BIN_DIR" "$ICON_DIR" "$APPS_DIR"
    install -m 0755 "$src_bin" "$BIN_TARGET"
    install -m 0644 "$src_icon" "$ICON_TARGET"

    if [[ -n "$PIXMAPS_DIR" && -d "$(dirname "$PIXMAPS_DIR")" ]]; then
        install -d "$PIXMAPS_DIR"
        install -m 0644 "$src_icon" "$PIXMAPS_DIR/$APP_ID.png"
    fi

    cat > "$DESKTOP_TARGET" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=NetTodo
GenericName=To-Do List
Comment=Portable retro Todo.txt manager inspired by The Net (1995)
Exec=$BIN_TARGET %f
Icon=$APP_ID
Terminal=false
Categories=Office;ProjectManagement;
Keywords=todo;todotxt;gtd;tasks;notes;
StartupNotify=true
StartupWMClass=$APP_ID
Actions=gtd-matrix;

[Desktop Action gtd-matrix]
Name=Open Full GTD Matrix
Exec=$BIN_TARGET --gtd %f
EOF
    chmod 0644 "$DESKTOP_TARGET"

    refresh_desktop_caches

    echo "    Binary:   $BIN_TARGET"
    echo "    Icon:     $ICON_TARGET"
    echo "    Launcher: $DESKTOP_TARGET"

    if [[ "$SCOPE" == "user" && ":$PATH:" != *":$BIN_DIR:"* ]]; then
        echo ""
        echo "NOTE: '$BIN_DIR' is not in your PATH."
        echo "      Add this line to your ~/.bashrc or ~/.zshrc:"
        echo "      export PATH=\"\$HOME/.local/bin:\$PATH\""
    fi

    echo "==> $APP_NAME installed successfully!"
}

do_uninstall() {
    echo "==> Uninstalling $APP_NAME ($SCOPE scope)..."
    rm -f "$BIN_TARGET" "$ICON_TARGET" "$DESKTOP_TARGET"
    if [[ -n "$PIXMAPS_DIR" ]]; then
        rm -f "$PIXMAPS_DIR/$APP_ID.png"
    fi
    refresh_desktop_caches
    echo "==> $APP_NAME removed."
}

if [[ "$ACTION" == "uninstall" ]]; then
    do_uninstall
else
    do_install
fi

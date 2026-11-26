#!/usr/bin/env bash
set -euo pipefail

# NetTodo Portable Build Script (Linux x64 + Windows x64 cross-compile)
# Fonts and assets are embedded directly into the binary via include_bytes!().
# Output binaries in ./dist/ require NO external asset folders or DLLs.

MODE="${1:-all}"
DIST_DIR="dist"
mkdir -p "$DIST_DIR"

verify_embedded_assets() {
    for asset in "assets/fonts/LiberationSans-Bold.ttf" "assets/fonts/DejaVuSansMono-Bold.ttf" "assets/icon.png"; do
        if [[ ! -f "$asset" ]]; then
            echo "ERROR: Missing embedded asset: $asset" >&2
            exit 1
        fi
    done
}

build_linux() {
    echo "==> Building portable Linux binary (nettodo-linux-x64)..."
    cargo build --release
    cp target/release/nettodo "$DIST_DIR/nettodo-linux-x64"
    chmod +x "$DIST_DIR/nettodo-linux-x64"
    echo "    Created: $DIST_DIR/nettodo-linux-x64 ($(du -h "$DIST_DIR/nettodo-linux-x64" | cut -f1))"
}

build_windows() {
    echo "==> Cross-compiling portable Windows binary (nettodo-windows-x64.exe)..."
    if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
        echo "ERROR: MinGW-w64 cross-compiler (x86_64-w64-mingw32-gcc) not found." >&2
        echo "Install it on Debian/Ubuntu with: sudo apt-get install mingw-w64" >&2
        exit 1
    fi
    if ! rustup target list --installed | grep -qx "x86_64-pc-windows-gnu"; then
        echo "Installing Rust target x86_64-pc-windows-gnu..."
        rustup target add x86_64-pc-windows-gnu
    fi

    cargo build --release --target x86_64-pc-windows-gnu
    cp target/x86_64-pc-windows-gnu/release/nettodo.exe "$DIST_DIR/nettodo-windows-x64.exe"
    echo "    Created: $DIST_DIR/nettodo-windows-x64.exe ($(du -h "$DIST_DIR/nettodo-windows-x64.exe" | cut -f1))"
}

verify_embedded_assets

case "$MODE" in
    linux)
        build_linux
        ;;
    windows)
        build_windows
        ;;
    all)
        build_linux
        if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
            build_windows
        else
            echo "NOTE: Skipping Windows cross-compile (x86_64-w64-mingw32-gcc not installed)."
            echo "      Install mingw-w64 and run './build.sh windows' to produce dist/nettodo-windows-x64.exe."
        fi
        ;;
    *)
        echo "Usage: $0 [linux|windows|all]" >&2
        exit 1
        ;;
esac

echo "==> Build complete. Artifacts in ./$DIST_DIR/:"
ls -lh "$DIST_DIR"

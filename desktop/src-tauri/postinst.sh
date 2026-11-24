#!/bin/bash
# Post-installation script for FluentRead Desktop
# Copies frontend assets from updater staging directory to main directory

set -e

APP_DIR="/usr/lib/FluentRead"
UP_DIR="$APP_DIR/_up_"
DIST_DIR="$APP_DIR/dist"

# If updater staging directory exists, copy assets to main dist directory
if [ -d "$UP_DIR/dist" ]; then
    echo "Copying frontend assets from updater staging directory..."
    mkdir -p "$DIST_DIR"
    cp -r "$UP_DIR/dist/"* "$DIST_DIR/"
    echo "Frontend assets copied successfully."
fi

# Update desktop database
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database /usr/share/applications
fi

# Update icon cache
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f /usr/share/icons/hicolor 2>/dev/null || true
fi

exit 0
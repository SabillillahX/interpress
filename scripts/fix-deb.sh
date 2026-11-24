#!/bin/bash
# Post-build script to add maintainer scripts to .deb package
# Tauri v2's deb bundler doesn't include postInstallScript/preRemoveScript properly

set -e

DEB_PATH="/home/brown-mayers/Documents/kerjaan/FluentRead/desktop/src-tauri/target/release/bundle/deb/FluentRead_0.0.1_amd64.deb"
WORK_DIR="/tmp/fluentread-deb-fix"

echo "Fixing .deb package: $DEB_PATH"

# Clean up previous work directory
rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR"

# Extract the .deb
dpkg-deb -R "$DEB_PATH" "$WORK_DIR"

# Create DEBIAN directory if not exists
mkdir -p "$WORK_DIR/DEBIAN"

# Copy maintainer scripts
cp /home/brown-mayers/Documents/kerjaan/FluentRead/desktop/src-tauri/postinst.sh "$WORK_DIR/DEBIAN/postinst"
cp /home/brown-mayers/Documents/kerjaan/FluentRead/desktop/src-tauri/prerm.sh "$WORK_DIR/DEBIAN/prerm"

# Make scripts executable
chmod 755 "$WORK_DIR/DEBIAN/postinst"
chmod 755 "$WORK_DIR/DEBIAN/prerm"

# Also ensure the dist directory exists in the main app directory (not just _up_)
# The postinst.sh will copy from _up_/dist to dist/ on install
mkdir -p "$WORK_DIR/usr/lib/FluentRead/dist"

# Rebuild the .deb
dpkg-deb -b "$WORK_DIR" "$DEB_PATH"

echo "Fixed .deb package created at: $DEB_PATH"

# Verify
echo "Verifying DEBIAN directory:"
dpkg -c "$DEB_PATH" | grep -i debian

echo "Verifying scripts:"
dpkg -e "$DEB_PATH" /tmp/deb-control
cat /tmp/deb-control/postinst
cat /tmp/deb-control/prerm
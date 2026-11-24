#!/bin/bash
# Pre-removal script for FluentRead Desktop

set -e

# Stop the application if running
systemctl --user stop fluentread-desktop 2>/dev/null || true
pkill -f "fluentread-desktop" 2>/dev/null || true

exit 0
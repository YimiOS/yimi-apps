#!/bin/sh
# 用户级安装 AppImage 的“双击 → 安装器”关联（不需要 root）。
# 前提：yimi-installer 已在 PATH（例如装到 /usr/local/bin）。
set -eu

here=$(cd "$(dirname "$0")" && pwd)
data="${XDG_DATA_HOME:-$HOME/.local/share}"

mkdir -p "$data/mime/packages" "$data/applications"
cp "$here/mime/yimi-appimage.xml" "$data/mime/packages/yimi-appimage.xml"
cp "$here/apps/yimi-installer.desktop" "$data/applications/yimi-installer.desktop"

update-mime-database "$data/mime" 2>/dev/null || true
update-desktop-database "$data/applications" 2>/dev/null || true
xdg-mime default yimi-installer.desktop application/x-appimage 2>/dev/null || true

echo "已安装用户级 AppImage 关联；双击 .AppImage 会打开 Yimi 安装器。"
echo "如需恢复原行为：rm $data/mime/packages/yimi-appimage.xml $data/applications/yimi-installer.desktop"

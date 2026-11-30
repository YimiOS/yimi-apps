#!/usr/bin/env bash
# 在没有 root（或不想装系统包）的开发机上，把 libadwaita 的 dev 头文件
# 解包到 .tools/libadwaita，供 apps/native 构建使用。
#
# 正常开发机优先：
#   sudo apt install libadwaita-1-dev
#
# 这个脚本只写仓库内的 .tools/（已 gitignore），不碰系统目录。
set -euo pipefail

root=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
local="$root/.tools/libadwaita"
rootfs="$local/root"
pc="$rootfs/usr/lib/x86_64-linux-gnu/pkgconfig/libadwaita-1.pc"

if [ -f /usr/include/libadwaita-1/adwaita.h ]; then
    echo "系统已安装 libadwaita-1-dev，不需要本地解包。"
    exit 0
fi

if [ ! -f "$pc" ]; then
    mkdir -p "$local/download"
    (
        cd "$local/download"
        apt-get download libadwaita-1-dev
        deb=$(find . -maxdepth 1 -name 'libadwaita-1-dev*.deb' -print -quit)
        if [ -z "$deb" ]; then
            echo "apt-get download 没有产出 .deb" >&2
            exit 1
        fi
        dpkg-deb -x "$deb" "$rootfs"
        rm -f "$deb"
    )
fi

# .pc 只做参考；env.sh 用 SYSTEM_DEPS_* 直接传路径。仍然把 prefix 修正，
# 方便手工 pkg-config 检查。
sed -i "s|^prefix=.*|prefix=$rootfs/usr|" "$pc"
sed -i 's|^Requires.private:.*|Requires.private: glib-2.0, fribidi, gio-2.0|' "$pc"

libdir=$(pkg-config --variable=libdir gtk4)
if [ -n "$libdir" ] && [ -e "$libdir/libadwaita-1.so.0" ]; then
    ln -sf "$libdir/libadwaita-1.so.0" "$rootfs/usr/lib/x86_64-linux-gnu/libadwaita-1.so.0"
fi

echo "已解包 libadwaita 到 $rootfs"
echo "下一步：source apps/native/scripts/env.sh"

#!/usr/bin/env bash
# 为 apps/native 的构建准备 libadwaita。
#
# 正常情况：sudo apt install libadwaita-1-dev 后什么都不用做。
# 没有 root / 没装 dev 包时：先跑 scripts/bootstrap-adw.sh，再
# `source apps/native/scripts/env.sh`。
#
# 用法（从仓库任意位置）：
#   source apps/native/scripts/env.sh

self=${BASH_SOURCE[0]:-$0}
root=$(CDPATH= cd -- "$(dirname -- "$self")/../../.." && pwd)
local_root="$root/.tools/libadwaita/root"

if [ -f /usr/include/libadwaita-1/adwaita.h ]; then
    return 0 2>/dev/null || exit 0
fi

if [ ! -d "$local_root/usr/include/libadwaita-1" ]; then
    echo "找不到 libadwaita 头文件：先 sudo apt install libadwaita-1-dev，或运行 apps/native/scripts/bootstrap-adw.sh" >&2
    return 1 2>/dev/null || exit 1
fi

# system-deps 允许绕过 pkg-config；路径里含中文时 pkg-config 会把非 ASCII
# 转义成八进制，gcc 就找不到头文件。环境变量不经过 pkg-config，直接传给 rustc。
export SYSTEM_DEPS_LIBADWAITA_1_NO_PKG_CONFIG=1
export SYSTEM_DEPS_LIBADWAITA_1_LIB=adwaita-1
export SYSTEM_DEPS_LIBADWAITA_1_SEARCH_NATIVE="$local_root/usr/lib/x86_64-linux-gnu"
export SYSTEM_DEPS_LIBADWAITA_1_INCLUDE="$local_root/usr/include/libadwaita-1"
echo "apps/native: 使用本地 libadwaita 头文件（$local_root）" >&2

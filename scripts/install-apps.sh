#!/usr/bin/env bash
# 构建并安装 apps/native 里的原生应用。
#
# 默认安装为 `.mapp` 应用包（系统：/Applications，用户：~/Applications）。
# `--desktop` 是旧式兼容入口（/usr/local/bin + /usr/share/applications），
# 只给还不是 .mapp 的应用/工具用。
#
# 用法：
#   ./scripts/install-apps.sh --dry-run          # 默认 dry-run，只打印计划
#   ./scripts/install-apps.sh --apply             # 装到 ~/Applications/<Name>.mapp
#   sudo ./scripts/install-apps.sh --apply --system
#   sudo ./scripts/install-apps.sh --apply --system --no-build  # 用已构建的 release
#   ./scripts/install-apps.sh --dry-run terminal  # 只处理 apps.list 里叫 terminal 的项
#
# 清单：apps/native/apps.list。桌面入口模板（仅 --desktop）：session/apps/yimi-app.desktop.in。
# 不自动 sudo：--system --apply 必须由 root 运行。
set -euo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
if [[ -d "$ROOT/../yimi-shell/crates/desktop-index" ]]; then
    bash "$ROOT/scripts/check-app-catalog.sh" "$ROOT/../yimi-shell"
fi
LIST="$ROOT/apps/native/apps.list"
TEMPLATE="$ROOT/session/apps/yimi-app.desktop.in"
APPLY=0
SYSTEM=0
NO_BUILD=0
MODE=mapp
SELECTED=()

usage() {
    sed -n '2,16p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) APPLY=0 ;;
        --apply) APPLY=1 ;;
        --system) SYSTEM=1 ;;
        --user) SYSTEM=0 ;;
        --mapp) MODE=mapp ;;
        --desktop) MODE=desktop ;;
        --no-build) NO_BUILD=1 ;;
        -h|--help) usage; exit 0 ;;
        --*) echo "未知选项：$1" >&2; usage >&2; exit 2 ;;
        *) SELECTED+=("$1") ;;
    esac
    shift
done

if [ "$SYSTEM" -eq 1 ] && [ "$APPLY" -eq 1 ] && [ "${EUID:-$(id -u)}" -ne 0 ]; then
    echo "--system --apply 需要 root：sudo $0 --apply --system" >&2
    exit 1
fi

if [ ! -f "$LIST" ]; then
    echo "找不到应用清单：$LIST" >&2
    exit 1
fi

# 没有 libadwaita-1-dev 时使用 .tools 里的本地头文件（见 scripts/bootstrap-adw.sh）。
if [ -f "$ROOT/apps/native/scripts/env.sh" ]; then
    # shellcheck disable=SC1091
    if ! . "$ROOT/apps/native/scripts/env.sh"; then
        echo "警告：libadwaita 构建环境未就绪，继续只会打印安装计划。" >&2
    fi
fi

if [ ${#SELECTED[@]} -eq 0 ]; then
    while IFS= read -r line; do
        [ -n "$line" ] && SELECTED+=("$line")
    done < <(awk -F'|' '!/^[[:space:]]*#/ && NF > 0 {print $1}' "$LIST")
fi

if [ ${#SELECTED[@]} -eq 0 ]; then
    echo "apps.list 里没有登记任何应用。" >&2
    exit 1
fi

if [ "$MODE" = mapp ]; then
    if [ "$SYSTEM" -eq 1 ]; then
        DEST_DIR=/Applications
        DEST_LABEL="/Applications（系统 .mapp）"
    else
        DEST_DIR="${YIMI_APPLICATIONS_DIR:-$HOME/Applications}"
        DEST_LABEL="$DEST_DIR（用户 .mapp）"
    fi
else
    if [ "$SYSTEM" -eq 1 ]; then
        BIN_DIR=/usr/local/bin
        APP_DIR=/usr/share/applications
    else
        BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
        APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    fi
    DEST_LABEL="$BIN_DIR + $APP_DIR（--desktop 兼容模式）"
fi

echo "apps/native → $DEST_LABEL（$([ "$APPLY" -eq 1 ] && echo apply || echo dry-run)）"

toml_escape() {
    printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'
}

find_icon() {
    local icon="$1"
    if [ -f "$icon" ]; then
        printf '%s\n' "$icon"
        return
    fi
    # 优先 PNG；.mapp 的图标解析器目前按文件路径加载。
    find /usr/share/icons -type f -name "$icon.png" 2>/dev/null | sort -V | tail -n 1
}

install_mapp() {
    local name=$1 package=$2 binary=$3 icon=$4 display=$5 comment=$6 bundle_id=$7 bundle_name=$8
    local binary_path="$ROOT/apps/native/target/release/$binary"
    local stage_root="$ROOT/apps/native/target/mapp"
    local stage="$stage_root/$bundle_name.mapp"
    local dest="$DEST_DIR/$bundle_name.mapp"
    local icon_src icon_rel=""
    if [ -f "$ROOT/apps/native/$package/data/icons/$binary.png" ]; then
        icon_src="$ROOT/apps/native/$package/data/icons/$binary.png"
    else
        icon_src=$(find_icon "$icon" || true)
    fi
    if [ -n "$icon_src" ]; then
        icon_rel="Resources/icon.png"
    fi

    if [ "$APPLY" -eq 0 ]; then
        echo "[mapp]   $stage"
        echo "[install] $dest"
        echo "[icon]   ${icon_src:-（找不到 $icon.png，省略图标）}"
        return
    fi

    # A previous system installation may have left a root-owned staging bundle.
    # Use a fresh directory so ordinary user builds never need to delete it.
    mkdir -p "$stage_root"
    stage=$(mktemp -d "$stage_root/$bundle_name.mapp.XXXXXXXX")
    mkdir -p "$stage/bin" "$stage/Resources"
    install -m755 "$binary_path" "$stage/bin/$binary"
    if [ -n "$icon_src" ]; then
        install -m644 "$icon_src" "$stage/Resources/icon.png"
    fi

    cat > "$stage/Info.toml" <<EOF
schema = 1

id = "$(toml_escape "$bundle_id")"
bundle_name = "$(toml_escape "$bundle_name")"
exec = "bin/$(toml_escape "$binary")"
icon = "$(toml_escape "$icon_rel")"
kind = "native"
window_ids = ["$(toml_escape "$binary")"]
comment = "$(toml_escape "$comment")"

[names]
default = "$(toml_escape "$display")"
en = "$(toml_escape "$bundle_name")"
zh_CN = "$(toml_escape "$display")"
EOF
    python3 -c 'import sys, tomllib; tomllib.load(open(sys.argv[1], "rb"))' "$stage/Info.toml"

    install -d "$DEST_DIR"
    rm -rf "$dest"
    mkdir -p "$dest"
    cp -a "$stage/." "$dest/"
    if [ "${EUID:-$(id -u)}" -eq 0 ]; then
        chown -R root:root "$dest"
    fi
    chmod -R a+rX "$dest"
    chmod 755 "$dest/bin/$binary"
    rm -rf "$stage"
    echo "[done]   $dest"
}

install_desktop() {
    local name=$1 binary=$2 app_id=$3 icon=$4 categories=$5 display=$6 comment=$7
    local binary_path="$ROOT/apps/native/target/release/$binary"
    local desktop_path="$APP_DIR/$name.desktop"

    if [ "$APPLY" -eq 0 ]; then
        echo "[install] $BIN_DIR/$binary"
        echo "[desktop] $desktop_path"
        return
    fi

    install -Dm755 "$binary_path" "$BIN_DIR/$binary"
    local tmp_desktop
    tmp_desktop=$(mktemp)
    trap 'rm -f "$tmp_desktop"' EXIT
    sed \
        -e "s|@DISPLAY@|$display|g" \
        -e "s|@COMMENT@|$comment|g" \
        -e "s|@EXEC@|$BIN_DIR/$binary|g" \
        -e "s|@ICON@|$icon|g" \
        -e "s|@CATEGORIES@|$categories|g" \
        -e "s|@APP_ID@|$app_id|g" \
        "$TEMPLATE" > "$tmp_desktop"
    install -Dm644 "$tmp_desktop" "$desktop_path"
    rm -f "$tmp_desktop"
    trap - EXIT
    update-desktop-database "$APP_DIR" 2>/dev/null || true
    echo "[done]   $BIN_DIR/$binary"
    echo "[done]   $desktop_path"
}

for requested in "${SELECTED[@]}"; do
    entry=$(awk -F'|' -v name="$requested" '$1 == name {print; exit}' "$LIST")
    if [ -z "$entry" ]; then
        echo "错误：apps.list 里没有 $requested" >&2
        exit 1
    fi
    IFS='|' read -r name package binary app_id icon categories display comment bundle_id bundle_name <<< "$entry"
    if [ -z "$name" ] || [ -z "$package" ] || [ -z "$binary" ]; then
        echo "错误：apps.list 的条目缺少 name/package/binary：$entry" >&2
        exit 1
    fi
    bundle_id=${bundle_id:-"org.yimi.${name//-/}"}
    bundle_name=${bundle_name:-"${name^}"}

    echo
    echo "== $display ($name)"
    if [ "$NO_BUILD" -eq 1 ]; then
        echo "[build]  skipped（--no-build）"
    elif [ "$APPLY" -eq 1 ]; then
        (cd "$ROOT/apps/native" && cargo build --release -p "$package" --bin "$binary")
    else
        echo "[build]  cd apps/native && cargo build --release -p $package --bin $binary"
    fi

    binary_path="$ROOT/apps/native/target/release/$binary"
    if [ "$APPLY" -eq 1 ] && [ ! -x "$binary_path" ]; then
        if [ "$NO_BUILD" -eq 1 ]; then
            echo "错误：没有 release 二进制：$binary_path" >&2
            echo "先在普通用户下构建：cd apps/native && cargo build --release -p $package --bin $binary" >&2
        else
            echo "构建后找不到可执行文件：$binary_path" >&2
        fi
        exit 1
    fi

    if [ "$MODE" = mapp ]; then
        install_mapp "$name" "$package" "$binary" "$icon" "$display" "$comment" "$bundle_id" "$bundle_name"
    else
        install_desktop "$name" "$binary" "$app_id" "$icon" "$categories" "$display" "$comment"
    fi
done

if [ "$APPLY" -eq 0 ]; then
    echo
    echo "这只是 dry-run；确认后加 --apply。"
fi

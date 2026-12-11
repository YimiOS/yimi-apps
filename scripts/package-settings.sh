#!/usr/bin/env bash
# Build a Settings.mapp; --apply installs it for the current user.
set -euo pipefail
ROOT=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
APPLY=0
SYSTEM=0
BUILD=1
for arg in "$@"; do
    case "$arg" in
        --apply) APPLY=1 ;;
        --dry-run) APPLY=0 ;;
        --system) SYSTEM=1 ;;
        --no-build) BUILD=0 ;;
        *) echo "用法：$0 [--apply|--dry-run] [--system] [--no-build]" >&2; exit 2 ;;
    esac
done
STAGE="$ROOT/apps/settings/src-tauri/target/mapp/Settings.mapp"
BINARY="$ROOT/apps/settings/src-tauri/target/release/yimi-settings"
DEST="${YIMI_APPLICATIONS_DIR:-$HOME/Applications}/Settings.mapp"
if [[ $SYSTEM == 1 ]]; then DEST=/Applications/Settings.mapp; fi
if [[ $APPLY == 0 ]]; then
    printf '构建：pnpm --filter @yimi/settings build + cargo build --release --features custom-protocol\n打包：%s\n安装：%s\n' "$STAGE" "$DEST"
    exit 0
fi
if [[ $SYSTEM == 1 && $EUID != 0 ]]; then
    echo '系统安装需要 root；先以普通用户构建，再 sudo 使用 --apply --system --no-build。' >&2
    exit 1
fi
if [[ $BUILD == 1 ]]; then
    pnpm --dir "$ROOT" --filter @yimi/settings build
    cargo build --manifest-path "$ROOT/apps/settings/src-tauri/Cargo.toml" --release --features custom-protocol
fi
[[ -x "$BINARY" ]] || { echo "缺少构建产物：$BINARY" >&2; exit 1; }
mkdir -p "$STAGE/bin" "$STAGE/Resources"
install -m755 "$BINARY" "$STAGE/bin/yimi-settings"
install -m644 "$ROOT/apps/settings/src-tauri/icons/yimi-settings.png" "$STAGE/Resources/icon.png"
cat > "$STAGE/Info.toml" <<'EOF'
schema = 1
id = "org.yimi.Settings"
bundle_name = "Settings"
exec = "bin/yimi-settings"
icon = "Resources/icon.png"
kind = "native"
window_ids = ["settings"]
comment = "Yimi 系统设置"
[names]
default = "设置"
en = "Settings"
zh_CN = "设置"
EOF
python3 -c 'import sys,tomllib;tomllib.load(open(sys.argv[1],"rb"))' "$STAGE/Info.toml"
mkdir -p "$(dirname -- "$DEST")"
# Copy beside the destination, then rename; preserve the previous app as a backup.
PENDING=$(mktemp -d "$(dirname -- "$DEST")/.Settings-install-XXXXXXXX")
trap 'rm -rf -- "$PENDING"' EXIT
cp -a "$STAGE/." "$PENDING/"
if [[ -e "$DEST" ]]; then
    BACKUP="${DEST}.backup-$(date +%Y%m%d-%H%M%S)-$$"
    mv -- "$DEST" "$BACKUP"
    if ! mv -- "$PENDING" "$DEST"; then mv -- "$BACKUP" "$DEST"; exit 1; fi
    printf '旧版备份：%s\n' "$BACKUP"
else
    mv -- "$PENDING" "$DEST"
fi
printf '已安装：%s\n' "$DEST"

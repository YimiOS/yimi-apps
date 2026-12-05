# Yimi Terminal 的 shell 集成（只做 OSC 7：让终端知道当前目录）。
#
# 不自动修改用户配置；需要时在 ~/.bashrc 或 ~/.zshrc 里显式 source：
#   source /path/to/yimi-shell-integration.sh
#
# 有了 OSC 7，新标签会继承当前目录；没有它时 yimi-terminal 会退回到
# 读 /proc/<pid>/cwd，所以这个脚本是可选增强。

_yimi_osc7() {
    # 把空格、井号、问号和百分号转义，避免 file:// URI 解析失败。
    local encoded
    encoded=$(printf '%s' "$PWD" | sed 's/%/%25/g; s/ /%20/g; s/#/%23/g; s/?/%3F/g')
    printf '\033]7;file://%s%s\033\\' "${HOSTNAME:-localhost}" "$encoded"
}

if [ -n "${BASH_VERSION:-}" ]; then
    case ";${PROMPT_COMMAND:-};" in
        *";_yimi_osc7;"*) ;;
        *) PROMPT_COMMAND="_yimi_osc7${PROMPT_COMMAND:+; $PROMPT_COMMAND}" ;;
    esac
elif [ -n "${ZSH_VERSION:-}" ]; then
    autoload -Uz add-zsh-hook 2>/dev/null && add-zsh-hook precmd _yimi_osc7
fi

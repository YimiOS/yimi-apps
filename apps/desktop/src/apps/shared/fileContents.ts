/*
 * 假文件内容的唯一来源。
 *
 * 终端的 `cat` 和文本编辑器都读这里，这样「在终端里 cat 一个文件」和
 * 「在编辑器里打开同一个文件」看到的是同一份内容。
 */

export const FILE_CONTENTS: Record<string, string> = {
  '.bashrc': [
    '# ~/.bashrc',
    'export PS1="\\u@\\h:\\w\\$ "',
    'alias ll="ls -alF"',
    'alias gs="git status"',
    '',
    '# 让终端里的历史记录更好用',
    'export HISTSIZE=10000',
    'export HISTFILESIZE=20000',
  ].join('\n'),

  '项目说明.md': [
    '# Semi Desktop',
    '',
    '一个用 Semi Design 搭出来的、类 Ubuntu 的桌面演示。',
    '',
    '## 目标',
    '',
    '- 交互上像 Ubuntu：顶栏、左侧 Dock、Activities 概览、快速设置',
    '- 视觉上像 Semi：所有自定义样式只消费 Semi 的 CSS 变量',
    '',
    '## 已内置的应用',
    '',
    '1. 文件',
    '2. 终端',
    '3. 文本编辑器',
    '4. 设置',
    '5. 计算器',
    '6. 系统监视器',
    '',
    '> 窗口支持拖拽、八向缩放、贴靠半屏与最大化。',
  ].join('\n'),

  '会议纪要.txt': [
    '第 12 次产品评审 · 2026-10-09',
    '',
    '议题一：桌面外壳的动效',
    '  结论：窗口开合统一走 200ms，贴靠走 250ms，',
    '        拖拽过程中必须关掉 transition。',
    '',
    '议题二：暗色模式',
    '  结论：先逐屏核对顶栏、Dock、窗口、各应用，',
    '        不允许出现「漏白」的地方。',
    '',
    '议题三：无障碍',
    '  结论：尊重 prefers-reduced-motion。',
  ].join('\n'),

  'package.json': [
    '{',
    '  "name": "semi-desktop",',
    '  "private": true,',
    '  "version": "1.0.0",',
    '  "type": "module",',
    '  "scripts": {',
    '    "dev": "vite",',
    '    "build": "tsc -b && vite build",',
    '    "preview": "vite preview"',
    '  }',
    '}',
  ].join('\n'),

  'vite.config.ts': [
    "import { defineConfig } from 'vite';",
    "import react from '@vitejs/plugin-react';",
    '',
    'export default defineConfig({',
    '  plugins: [react()],',
    '});',
  ].join('\n'),

  'README.md': [
    '# semi-desktop',
    '',
    '```bash',
    'pnpm install',
    'pnpm dev',
    '```',
    '',
    '打开浏览器，点左上角的「活动」可以看到概览。',
  ].join('\n'),

  '待办.txt': [
    '- 把窗口吸附的动画调顺',
    '- 补上概览里工作区缩略图',
    '- 终端的 neofetch 换一版更漂亮的',
    '- 计算器加键盘支持',
  ].join('\n'),

  hostname: 'ubuntu',
  hosts: ['127.0.0.1\tlocalhost', '127.0.1.1\tubuntu', '', '::1\tip6-localhost ip6-loopback'].join('\n'),
};

/** 取文件内容；没有内容时给一句人话，而不是空白。 */
export function contentForFile(name: string): string {
  const known = FILE_CONTENTS[name];
  if (known !== undefined && known !== '') return known;
  return [`# ${name}`, '', '（这是一个演示文件，内容可以随意编辑。）', ''].join('\n');
}

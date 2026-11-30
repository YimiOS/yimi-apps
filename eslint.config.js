import js from '@eslint/js'
import globals from 'globals'
import reactHooks from 'eslint-plugin-react-hooks'
import reactRefresh from 'eslint-plugin-react-refresh'
import tseslint from 'typescript-eslint'
import { defineConfig, globalIgnores } from 'eslint/config'

/*
 * 配置放在仓库根，覆盖 apps/ 与 packages/ 两处。
 *
 * 之前只有 apps/desktop 那一份，`eslint .` 的遍历以该目录为界，够不到 packages/ ——
 * 代码抽进工作区包后会被静默漏掉。放在根之后，每个包照旧跑自己的 `eslint .`，
 * ESLint 会从被检查文件向上找到这份配置。
 *
 * 忽略模式是相对本文件（仓库根）解析的：原来的裸 `dist` 到这一层不再命中，
 * 必须写成带 `**` 前缀的 glob（不能在这里写出那个具体的模式串——它的中间两个
 * 字符正好是块注释的结束符，会把注释提前闭合，然后整份配置语法错误）。
 */
export default defineConfig([
  globalIgnores(['**/dist', '**/src-tauri']),
  {
    files: ['**/*.{ts,tsx}'],
    extends: [
      js.configs.recommended,
      tseslint.configs.recommended,
      reactHooks.configs.flat.recommended,
      reactRefresh.configs.vite,
    ],
    languageOptions: {
      globals: globals.browser,
    },
  },
])

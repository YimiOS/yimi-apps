/*
 * CSS 导入的环境声明。
 *
 * app 那边是靠 `types: ["vite/client"]` 里的 `*.css` 声明过的，但 vite 只装在
 * apps/desktop，包自己的 `tsc -p` 解析不到它 —— 而为了这一条 import 给每个包
 * 塞一份 vite 依赖太重。
 *
 * 所以改成包内自证。这份声明只进包自己的 program：app 的 include 限死在
 * apps/desktop/src，不会把这里拉进去，因此不会和 vite/client 的同名声明撞车。
 */
declare module '*.css' {
  const css: string;
  export default css;
}

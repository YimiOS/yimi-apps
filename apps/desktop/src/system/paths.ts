/*
 * 系统层的路径词汇表。
 *
 * 这些常量不属于任何应用，也不属于外壳 —— 「文件」和「桌面」都得知道主目录在
 * 哪儿，但它不该由其中任何一方拥有。将来整个 system/ 会搬进 packages/system。
 */

/*
 * 声明为 string[] 而非 readonly string[] 是有意的：DesktopIconDef.path 与
 * OpenTarget.path 都是 string[]，HOME_PATH 会被直接当作 path 传进去。改成
 * readonly 会连带要改 desktop/ 的接口和 wm/types.ts 的 OpenTarget，为一个
 * 本次用不上的不变量扩大 diff。要收紧的话应当三处一起改。
 */
export const HOME_PATH: string[] = ['home', 'yuany'];

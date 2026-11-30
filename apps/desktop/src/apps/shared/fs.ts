/*
 * 假文件系统：目录树与路径解析。
 * 纯数据，不含任何 React 依赖。
 *
 * 放在 shared/ 而不是 files/：终端也用它。归给「文件」应用会让应用之间互相
 * 伸手 —— 应用共用的数据一律归 shared/。
 */
import { HOME_PATH } from '../../system/paths';

export interface FsEntry {
  name: string;
  kind: 'folder' | 'file';
  /** 文件夹为 0 */
  size: number;
  modified: string;
  mime?: string;
  children?: FsEntry[];
}

const f = (name: string, size: number, modified: string, mime: string): FsEntry => ({
  name,
  kind: 'file',
  size,
  modified,
  mime,
});

const d = (name: string, modified: string, children: FsEntry[]): FsEntry => ({
  name,
  kind: 'folder',
  size: 0,
  modified,
  mime: '文件夹',
  children,
});

export const ROOT: FsEntry = d('/', '2026-10-13 09:02', [
  d('home', '2026-10-13 09:02', [
    d('yuany', '2026-10-13 16:04', [
      d('文档', '2026-10-12 21:40', [
        f('项目说明.md', 8421, '2026-10-12 21:40', 'Markdown 文档'),
        f('会议纪要.txt', 3277, '2026-10-09 14:12', '纯文本文档'),
        d('归档', '2026-08-30 10:05', [
          f('2025 年度总结.odt', 184320, '2026-01-08 17:36', 'OpenDocument 文档'),
        ]),
      ]),
      d('下载', '2026-10-13 11:20', [
        f('semi-design-2.104.0.tgz', 5242880, '2026-10-13 11:20', '压缩包'),
        f('ubuntu-24.04.1-desktop-amd64.iso', 5905580032, '2026-10-11 20:55', '光盘映像'),
        f('设计稿-v3.sketch', 10485760, '2026-10-07 09:48', 'Sketch 文件'),
      ]),
      d('图片', '2026-10-10 18:26', [
        f('壁纸-紫罗兰.png', 3651584, '2026-10-10 18:26', 'PNG 图片'),
        f('桌面截图.png', 1572864, '2026-10-10 18:24', 'PNG 图片'),
        d('相机', '2026-09-22 08:15', [
          f('IMG_2401.jpg', 4718592, '2026-09-22 08:15', 'JPEG 图片'),
          f('IMG_2402.jpg', 5033164, '2026-09-22 08:16', 'JPEG 图片'),
        ]),
      ]),
      d('音乐', '2026-07-19 22:03', [
        f('夜航.flac', 41943040, '2026-07-19 22:03', 'FLAC 音频'),
        f('城市漫游.mp3', 9437184, '2026-07-19 22:01', 'MP3 音频'),
      ]),
      d('视频', '2026-06-02 15:44', [
        f('产品演示.mp4', 262144000, '2026-06-02 15:44', 'MP4 视频'),
      ]),
      d('桌面', '2026-10-13 08:31', [
        f('待办.txt', 512, '2026-10-13 08:31', '纯文本文档'),
      ]),
      d('项目', '2026-10-13 16:04', [
        d('semi-desktop', '2026-10-13 16:04', [
          f('package.json', 715, '2026-10-13 16:04', 'JSON 文件'),
          f('README.md', 2345, '2026-10-13 16:04', 'Markdown 文档'),
          f('vite.config.ts', 161, '2026-10-13 16:04', 'TypeScript 源文件'),
        ]),
      ]),
      f('.bashrc', 3771, '2026-05-14 10:22', '配置文件'),
    ]),
  ]),
  d('etc', '2026-09-30 12:00', [
    f('hostname', 12, '2026-09-30 12:00', '配置文件'),
    f('hosts', 221, '2026-09-30 12:00', '配置文件'),
  ]),
  d('usr', '2026-09-30 12:00', [d('share', '2026-09-30 12:00', [])]),
  d('var', '2026-10-13 03:15', [d('log', '2026-10-13 03:15', [])]),
]);

/** 按路径（从根开始的名字数组）查找目录；找不到时回退到根。 */
export function resolvePath(path: string[]): FsEntry {
  let node = ROOT;
  for (const segment of path) {
    const next = node.children?.find((c) => c.name === segment && c.kind === 'folder');
    if (!next) return node;
    node = next;
  }
  return node;
}

/** 侧边栏与「其他位置」的入口 */
export interface PlaceEntry {
  /** 用作 Tree 的 key */
  key: string;
  label: string;
  /** 空数组代表计算机（根） */
  path: string[];
}

export const PLACES: PlaceEntry[] = [
  { key: 'home', label: '主目录', path: HOME_PATH },
  { key: 'docs', label: '文档', path: [...HOME_PATH, '文档'] },
  { key: 'downloads', label: '下载', path: [...HOME_PATH, '下载'] },
  { key: 'pictures', label: '图片', path: [...HOME_PATH, '图片'] },
  { key: 'music', label: '音乐', path: [...HOME_PATH, '音乐'] },
  { key: 'videos', label: '视频', path: [...HOME_PATH, '视频'] },
  { key: 'desktop', label: '桌面', path: [...HOME_PATH, '桌面'] },
  { key: 'computer', label: '计算机', path: [] },
];

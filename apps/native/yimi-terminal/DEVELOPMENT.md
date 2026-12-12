# Yimi Terminal 开发进度

更新日期：2026-12-12。以当前工作区源码及本次验证为准；历史规划见 [终端分册](../../../docs/apps/terminal.md)。

## 维护边界

- 终端位置：yimi-apps/apps/native/yimi-terminal；GTK4 + VTE4，每标签独立 PTY。
- 基础组件唯一维护入口：相邻 yimi-shell/shell/yimi-gtk，通过 yimi_appkit::components 使用。接口见 [组件速查](../../../../yimi-shell/shell/yimi-gtk/COMPONENTS.md)。
- 新界面优先复用公共组件，不在终端复制控件 CSS、配色 token 或重新实现组件外观。缺 API、变体或组件先向组件库维护者提出需求。
- 终端负责 PTY、子进程、cwd、OSC、查找语义和关闭策略；VTE 字符网格、ANSI 配色、等宽字体和内容留白属于终端配置。
- 保留系统标题栏协商，不在应用绘制窗口控制按钮。

## 当前基线

| 能力 | 源码状态 / 验收范围 |
| --- | --- |
| Shell / PTY / 命令启动 | 已实现默认 shell、-e、工作目录、终端环境变量及子进程退出处理 |
| 标签页 | 本次从 AdwTabView / appkit tab_bar 切换至公共 CardTabs；新建、关闭、切换、重排、标题跟随已接线 |
| 图标操作与菜单 | 已使用 icon_button / menu_button，动作与快捷键由终端维护 |
| 查找 | 已使用 SearchToolbar；正则、上一处/下一处、无效正则反馈、关闭后焦点恢复及切页联动 |
| 运行中关闭确认 | 空闲默认 shell 直接关闭；有前台/后台任务或显式 -e 命令时确认；标签、窗口与退出共用判断，复用 appkit 确认框 |
| 进程退出 | 退出后关闭标签，或按 keep_open_on_exit 保留输出并禁用输入；spawn_async 自带 watcher，不重复注册 |
| 复制粘贴 / URL | VTE 剪贴板、选中即复制配置、Ctrl+Click、VTE 原生右键菜单；旧版桌面实测记录见终端分册 |
| 标题与 cwd | OSC 0/2 标题，OSC 7 目录及 /proc/<pid>/cwd 兜底；可选 shell 集成脚本 |
| 配置 | 字体、字号、光标、ANSI 配色、滚动行数、初始网格、shell 等已有配置 |
| 打包 | 历史已安装 /Applications/Terminal.mapp；本次未安装、未替换用户正在使用的终端 |

本次开始前工作区已包含组件库接入、terminal.css 删除、查找及 watcher 修复等未提交改动；本次在此基础上替换 Tabs 并补充回归和文档，不将既有改动重复计为本次成果。

## 本次 Tabs 替换

- 使用 CardTabs / CardTab，实际分页与溢出由组件内部 GtkNotebook 负责，无新增终端私有样式。
- 新增按钮使用 CardTabs 自带按钮；应用菜单使用 Notebook 原生 action widget 插槽。
- 运行时按 CardTab.child 识别页面；拖动排序后关闭及异步进程退出均重新查询页索引。
- Ctrl+Tab / Ctrl+Shift+Tab 循环切换，Ctrl+Shift+T 新建，Ctrl+Shift+W 请求关闭。
- 标签按钮和快捷键共享关闭策略，运行中先确认，已退出直接关闭；最后一页移除后关闭窗口。
- 标题更新、选页标题、查找目标和 cwd 查找均迁移至新页面模型。
- 关闭按钮回调使用弱运行时引用，避免运行时与页按钮相互持有。

## 本次验证

在 yimi-apps 根目录执行（本机依赖缓存位于 apps/native/target/cargo-home）：

~~~bash
cargo fmt --manifest-path apps/native/Cargo.toml -p yimi-terminal -- --check
CARGO_HOME=$PWD/apps/native/target/cargo-home cargo test --offline --manifest-path apps/native/Cargo.toml -p yimi-terminal
CARGO_HOME=$PWD/apps/native/target/cargo-home cargo clippy --offline --manifest-path apps/native/Cargo.toml -p yimi-terminal --all-targets -- -D warnings
GSK_RENDERER=cairo GSETTINGS_BACKEND=memory ADW_DISABLE_PORTAL=1 CARGO_HOME=$PWD/apps/native/target/cargo-home cargo test --offline --manifest-path apps/native/Cargo.toml -p yimi-terminal terminal_component_flow -- --ignored --test-threads=1
~~~

- 单元测试：9 项通过；需要桌面显示的组件集成测试单独运行通过。
- clippy：通过，包含测试目标，警告视为错误。
- 集成测试使用 printf 和受控 /bin/cat 子进程，不启动交互 shell；覆盖真实 VTE 输出、查找反馈、菜单明暗主题、默认取消的确认框属性，以及新标签模型的循环切页、重排后关闭目标、重复关闭旧句柄、保留退出输出和后台页面自动退出。
- 本次导出界面截图至 /tmp/yimi-terminal-tabs-20261212；临时证据不作为仓库资产。
- 本机 GTK 仍报告 settings.ini 中 Unknown key gtk-modules；此次最终测试无控件父子关系 critical。
- 以上不等于物理键盘、鼠标拖拽、输入法及系统安装版本已验收。

## 2026-12-12 第二批：窗口关闭与退出确认

- 系统窗口关闭、菜单退出 / Ctrl+Shift+Q、应用级 app.quit 均进入同一窗口关闭检查；清除 app.quit 的默认 Ctrl+Q 绑定，保留终端流控键。
- 有运行中标签时一次确认整个窗口，默认取消；重复关闭请求不会重复打开窗口确认框，取消后恢复当前终端焦点。单标签关闭同样防止重复确认。
- 没有运行中标签时直接关闭。确认期间标签退出、最后一页自动移除，均按当前页面状态清理，不依赖旧索引。
- 确认后标记会话关闭，向 PTY 前台进程组与 shell 发送 SIGHUP，再移除页面和运行时；即使另有控件引用，也不依赖控件销毁才结束受控会话。
- 子进程异步启动尚未完成时保留关闭标志，spawn 成功后立即挂断；启动失败清除运行状态，避免对不存在的进程要求关闭确认。
- 挂断沿用 Unix 会话语义，不递归 SIGKILL；显式脱离会话或忽略 SIGHUP 的程序不承诺被强制终止。
- 本机回归定位到 live VTE 调用 set_pty(None) 可在 libvte 内崩溃，最终实现不调用该路径。新增 libc 直接依赖用于本地进程组查询及信号发送，不修改组件库。

验证：9 项单元测试通过；扩展的 terminal_component_flow 单独通过（约 11 秒）；clippy --all-targets -D warnings、fmt 和 diff 空白检查通过。

本批实际覆盖：两个运行中 PTY 的关闭计数、默认取消、重复窗口关闭、取消后会话保留、确认期间一个进程退出、确认后 /proc 中受控子进程已回收、菜单与 app.quit 的取消/确认入口、最后一个子进程在确认期间退出、启动期间立即关闭、启动失败后直接退出。尚未将这些自动化结果计作中文输入、物理键盘/鼠标及真实交互程序的人工验收。

## 2026-12-12 第三批：空闲 shell 不弹关闭提醒

- 修复将 shell 存活等同于正在执行任务的问题。默认 shell 等待输入且没有子任务时，关闭标签、关闭窗口和退出均不再提醒。
- 使用 PTY 前台进程组、/proc 中的可执行文件身份和 shell 子进程信息判断任务；存在前台命令、后台/挂起任务，或通过 exec 替换了 shell 时继续确认。
- 显式 -e 命令在存活期间按运行中任务处理；已经退出的命令或启动失败仍可直接关闭。无法可靠读取已启动 shell 状态时保守确认。
- 普通 shell 异步启动尚未返回 PID 时允许关闭，沿用关闭标志确保稍后启动的子进程被挂断。
- 不依赖 shell 提示符文本、OSC 133 或安装额外 shell 脚本，不修改组件库。仅依靠操作系统进程状态，不能识别没有子进程的长时间 shell 内建操作与等待提示符的差别。

验证：扩展 terminal_component_flow 已通过，使用不读取用户 rc、不写用户历史的受控交互 bash，覆盖空闲标签直接关闭、全空闲窗口直接关闭、混合标签提醒计数只包含任务标签、前台命令/后台任务确认、Ctrl+C 后恢复空闲、exec 后仍确认，以及原有显式命令和异步关闭回归。本批尚未更新系统安装包。

## 待办优先级

1. P0：实际会话验收物理快捷键、运行中标签关闭确认/取消、确认期间进程退出、最后一页关闭、多标签拖动与溢出、长中文标题及焦点。
2. P0：真实 fcitx5 中文输入与候选框定位、vim/htop/ssh、剪贴板、10 标签长时间运行；不能将旧右键菜单验证直接视为本次 Tabs 的完整回归。
3. 已完成：窗口关闭和退出已统一运行状态确认；仍需物理标题栏关闭按钮与真实快捷键人工验收。
4. P1：配置热重载、会话/标签恢复、性能测量（冷启动/RSS/空闲 CPU）；目前无新验收数据。
5. P1：分屏需先确定交互与公共组件边界，再开发终端会话布局。
6. 暂缓：OSC 133 在当前依赖下尚无可用公开 API 的既有记录；未在本次重新验证上游支持情况。
7. 发布：完成桌面验收后再构建并更新 Terminal.mapp，本次仅源码与文档变更。

## 2026-12-12 图标调整

- 将 data/icons/terminal.png 的蓝色底板改为常规黑底，保留白色终端符号和透明圆角外部；使用内置 imagegen 编辑现有 PNG。
- 编辑要求：只修改蓝色底板为近黑色，保持白色大于号与下划线的位置、形状、线宽及透明外轮廓，不增加文字或装饰。
- 安装脚本会将此文件复制为 Terminal.mapp/Resources/icon.png；已核对系统安装 dry-run 指向 /Applications/Terminal.mapp。尚未执行系统安装。

## 给组件库维护者的需求

**当前 Tabs 替换没有阻塞性缺失组件，不需要另造标签栏。** CardTabs、SearchToolbar、图标按钮、菜单和 appkit 确认/关于已覆盖终端现有界面。

| 优先级 | 候选需求 | 何时需要 / 验收要求 |
| --- | --- | --- |
| 后续 P1，待确认立项 | 可复用分屏容器或 GtkPaned 适配 | 仅在分屏立项后提出：支持嵌套、拖动分隔条、最小尺寸、明暗主题与键盘焦点；PTY 和会话树仍归终端。不要求现在开发 |
| 后续增强，待真实验收 | CardTabs 溢出页选择增强 | 现有 Notebook 已有滚动箭头；只有大量标签实测不足时才申请搜索/列表选择能力，不作为当前缺失 |

若验收发现控件样式或通用键盘/无障碍问题，向组件库反馈具体复现和期望，不在终端覆盖公共 CSS。

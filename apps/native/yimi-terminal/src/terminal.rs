//! 终端窗口与标签页。
//!
//! 每个标签一个 `vte4::Terminal`，PTY、选中、IME、超链接都由 VTE 管理。
//! 窗口只做外壳：标签栏、快捷键、配置应用与退出处理。

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use vte4::prelude::*;
use yimi_appkit::adw;
use yimi_appkit::adw::gio;
use yimi_appkit::adw::gtk;
use yimi_appkit::adw::prelude::*;
use yimi_appkit::{ui, YimiApp, YimiWindow};

use crate::config::TerminalConfig;

type OpenTab = Rc<dyn Fn(Option<PathBuf>, Option<Vec<String>>, Option<String>)>;

/// 标签页的运行时状态：关闭标签前要知道里面的子进程是否还在。
struct TabRuntime {
    page: adw::TabPage,
    running: Rc<Cell<bool>>,
}

/// 命令行传入的启动参数。
#[derive(Debug, Default, Clone)]
pub struct LaunchOptions {
    pub working_directory: Option<PathBuf>,
    pub title: Option<String>,
    /// `-e CMD...`；为空时启动 shell。
    pub command: Vec<String>,
    /// `--help`：打印终端自有参数后直接退出。
    pub help: bool,
}

/// 建窗口、标签栏、快捷键，并打开第一个标签。
pub fn build(app: &YimiApp, config: TerminalConfig, options: &LaunchOptions) -> YimiWindow {
    let title = options.title.clone().unwrap_or_else(|| "终端".to_string());
    let window = YimiWindow::new(app, &title);
    window.set_default_size(960, 640);
    window.window().add_css_class("yimi-terminal");

    let config = Rc::new(config);
    let font_scale = Rc::new(Cell::new(1.0f64));
    let tabs = adw::TabView::new();
    tabs.set_vexpand(true);
    tabs.set_hexpand(true);

    let tab_bar = adw::TabBar::new();
    tab_bar.set_view(Some(&tabs));
    tab_bar.set_autohide(true);
    window.add_top_bar(&tab_bar);

    // 查找条：窗口级，作用于当前选中的标签。VTE 的搜索状态本来就是每个
    // terminal 各自持有的，切换标签时把正则重新设到新标签上即可。
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some("在当前标签中查找"));
    search_entry.set_width_chars(24);
    let search_bar = gtk::SearchBar::builder().child(&search_entry).build();
    search_bar.set_key_capture_widget(Some(window.window()));
    window.add_top_bar(&search_bar);

    let new_button = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("新建标签 (Ctrl+Shift+T)")
        .build();
    window.header().pack_start(&new_button);

    let menu = gio::Menu::new();
    menu.append(Some("新建标签"), Some("win.new-tab"));
    menu.append(Some("关闭标签"), Some("win.close-tab"));
    menu.append(Some("复制"), Some("win.copy"));
    menu.append(Some("粘贴"), Some("win.paste"));
    menu.append(Some("清屏"), Some("win.clear"));
    menu.append(Some("查找"), Some("win.find"));
    menu.append(Some("放大字号"), Some("win.zoom-in"));
    menu.append(Some("缩小字号"), Some("win.zoom-out"));
    menu.append(Some("重置字号"), Some("win.zoom-reset"));
    menu.append(Some("关于终端"), Some("win.about"));
    menu.append(Some("退出"), Some("win.quit"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("菜单")
        .menu_model(&menu)
        .build();
    window.header().pack_end(&menu_button);

    // 每个标签的子进程是否还在运行，关闭标签时用来确认。
    let runtime: Rc<RefCell<Vec<TabRuntime>>> = Rc::new(RefCell::new(Vec::new()));

    // 最后一个标签关闭时窗口关闭；只有 page_detached 才知道“已经空了”。
    {
        let window_weak = window.window().downgrade();
        let runtime = runtime.clone();
        tabs.connect_page_detached(move |tabs, page, _| {
            runtime.borrow_mut().retain(|entry| entry.page != *page);
            if tabs.n_pages() == 0 {
                if let Some(window) = window_weak.upgrade() {
                    window.close();
                }
            }
        });
    }

    // 关闭仍在运行命令的标签时先确认，避免误杀 ssh/vim。
    {
        let window = window.window().clone();
        let tabs_weak = tabs.downgrade();
        let runtime = runtime.clone();
        tabs.connect_close_page(move |_, page| {
            let running = runtime
                .borrow()
                .iter()
                .find(|entry| entry.page == *page)
                .map(|entry| entry.running.get())
                .unwrap_or(false);
            if !running {
                return gtk::glib::Propagation::Proceed;
            }
            let dialog = adw::AlertDialog::builder()
                .heading("标签仍在运行")
                .body("关闭标签会结束其中的进程。确定关闭？")
                .build();
            dialog.add_response("cancel", "取消");
            dialog.add_response("close", "关闭");
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            let page = page.clone();
            let tabs_weak = tabs_weak.clone();
            dialog.connect_response(None, move |_, response| {
                if let Some(tabs) = tabs_weak.upgrade() {
                    tabs.close_page_finish(&page, response == "close");
                }
            });
            dialog.present(Some(&window));
            gtk::glib::Propagation::Stop
        });
    }

    // 查找条与选中标签联动。
    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        search_entry.connect_search_changed(move |entry| {
            if !search_bar.is_search_mode() {
                return;
            }
            if let Some(terminal) = selected_terminal(&tabs) {
                apply_search(&terminal, entry.text().as_str());
            }
        });
    }

    {
        let tabs = tabs.clone();
        search_entry.connect_next_match(move |_| {
            if let Some(terminal) = selected_terminal(&tabs) {
                terminal.search_find_next();
            }
        });
    }

    {
        let tabs = tabs.clone();
        search_entry.connect_previous_match(move |_| {
            if let Some(terminal) = selected_terminal(&tabs) {
                terminal.search_find_previous();
            }
        });
    }

    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        search_bar.connect_search_mode_enabled_notify(move |bar| {
            if bar.is_search_mode() {
                return;
            }
            if let Some(terminal) = selected_terminal(&tabs) {
                terminal.search_set_regex(None, 0);
            }
        });
    }

    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        let search_entry = search_entry.clone();
        tabs.connect_selected_page_notify(move |tabs| {
            if !search_bar.is_search_mode() {
                return;
            }
            let text = search_entry.text();
            if let Some(terminal) = selected_terminal(tabs) {
                apply_search(&terminal, text.as_str());
            }
        });
    }

    {
        let search_bar = search_bar.clone();
        let search_entry = search_entry.clone();
        ui::add_window_action(
            window.window(),
            "find",
            Some("<primary><shift>f"),
            move || {
                search_bar.set_search_mode(true);
                search_entry.grab_focus();
            },
        );
    }

    let config_for_open = config.clone();
    let tabs_for_open = tabs.clone();
    let scale_for_open = font_scale.clone();
    let runtime_for_open = runtime.clone();
    let open_tab: OpenTab = Rc::new(move |cwd, command, title| {
        open_tab(
            &tabs_for_open,
            &config_for_open,
            scale_for_open.get(),
            cwd.as_deref(),
            command,
            title,
            &runtime_for_open,
        );
    });

    {
        let open_tab = open_tab.clone();
        let tabs = tabs.clone();
        let new_button = new_button.clone();
        new_button.connect_clicked(move |_| {
            open_tab(current_directory(&tabs), None, None);
        });
    }

    {
        let open_tab = open_tab.clone();
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "new-tab",
            Some("<primary><shift>t"),
            move || open_tab(current_directory(&tabs), None, None),
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "close-tab",
            Some("<primary><shift>w"),
            move || {
                if let Some(page) = tabs.selected_page() {
                    tabs.close_page(&page);
                }
            },
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "next-tab",
            Some("<primary>Tab"),
            move || {
                tabs.select_next_page();
            },
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "prev-tab",
            Some("<primary><shift>Tab"),
            move || {
                tabs.select_previous_page();
            },
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "copy",
            Some("<primary><shift>c"),
            move || {
                if let Some(terminal) = selected_terminal(&tabs) {
                    terminal.copy_clipboard_format(vte4::Format::Text);
                }
            },
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "paste",
            Some("<primary><shift>v"),
            move || {
                if let Some(terminal) = selected_terminal(&tabs) {
                    terminal.paste_clipboard();
                }
            },
        );
    }

    {
        let tabs = tabs.clone();
        ui::add_window_action(
            window.window(),
            "clear",
            Some("<primary><shift>k"),
            move || {
                if let Some(terminal) = selected_terminal(&tabs) {
                    terminal.reset(true, true);
                }
            },
        );
    }

    for (name, factor) in [("zoom-in", 1.1f64), ("zoom-out", 1.0 / 1.1)] {
        let tabs = tabs.clone();
        let font_scale = font_scale.clone();
        let accel = if name == "zoom-in" {
            "<primary>plus"
        } else {
            "<primary>minus"
        };
        ui::add_window_action(window.window(), name, Some(accel), move || {
            let next = (font_scale.get() * factor).clamp(0.5, 3.0);
            font_scale.set(next);
            if let Some(terminal) = selected_terminal(&tabs) {
                terminal.set_font_scale(next);
            }
        });
    }

    {
        let tabs = tabs.clone();
        let font_scale = font_scale.clone();
        ui::add_window_action(
            window.window(),
            "zoom-reset",
            Some("<primary>0"),
            move || {
                font_scale.set(1.0);
                if let Some(terminal) = selected_terminal(&tabs) {
                    terminal.set_font_scale(1.0);
                }
            },
        );
    }

    {
        let window_for_about = window.window().downgrade();
        ui::add_window_action(window.window(), "about", None, move || {
            if let Some(window) = window_for_about.upgrade() {
                ui::show_about(
                    &window,
                    "终端",
                    env!("CARGO_PKG_VERSION"),
                    "utilities-terminal",
                    None,
                );
            }
        });
    }

    {
        let quit_app = app.clone();
        ui::add_window_action(
            window.window(),
            "quit",
            Some("<primary><shift>q"),
            move || quit_app.application().quit(),
        );
        // appkit 默认 Ctrl+Q 退出；终端的 Ctrl+Q 要留给 XON/XOFF。
        app.application()
            .set_accels_for_action("app.quit", &["<primary><shift>q"]);
    }

    window.set_content(&tabs);
    self::open_tab(
        &tabs,
        &config,
        font_scale.get(),
        options.working_directory.as_deref(),
        if options.command.is_empty() {
            None
        } else {
            Some(options.command.clone())
        },
        None,
        &runtime,
    );
    if let Some(terminal) = selected_terminal(&tabs) {
        if let Some((width, height)) = initial_size(&terminal, &config) {
            window.set_default_size(width, height);
        }
    }
    window.present();
    window
}

#[allow(clippy::too_many_arguments)]
fn open_tab(
    tabs: &adw::TabView,
    config: &TerminalConfig,
    font_scale: f64,
    cwd: Option<&Path>,
    command: Option<Vec<String>>,
    title: Option<String>,
    runtime: &Rc<RefCell<Vec<TabRuntime>>>,
) {
    let terminal = vte4::Terminal::new();
    apply_config(&terminal, config, font_scale);
    terminal.set_hexpand(true);
    terminal.set_vexpand(true);
    let padding = config.window.padding as i32;
    terminal.set_margin_top(padding);
    terminal.set_margin_bottom(padding);
    terminal.set_margin_start(padding);
    terminal.set_margin_end(padding);

    let page = tabs.append(&terminal);
    page.set_title(title.as_deref().unwrap_or("终端"));
    let running = Rc::new(Cell::new(true));
    runtime.borrow_mut().push(TabRuntime {
        page: page.clone(),
        running: running.clone(),
    });
    if config.behavior.copy_on_select {
        terminal.connect_selection_changed(|terminal| {
            if terminal.has_selection() {
                terminal.copy_clipboard_format(vte4::Format::Text);
            }
        });
    }
    page.set_tooltip("终端");
    page.set_icon(Some(&gio::ThemedIcon::new("utilities-terminal")));
    tabs.set_selected_page(&page);
    terminal.grab_focus();

    wire_title(&terminal, &page);

    {
        let page = page.downgrade();
        let tabs = tabs.downgrade();
        let keep_open = config.behavior.keep_open_on_exit;
        terminal.connect_child_exited(move |terminal, status| {
            running.set(false);
            tracing::info!(status, "终端子进程退出");
            if keep_open {
                terminal.set_input_enabled(false);
                if let Some(page) = page.upgrade() {
                    page.set_title(&format!("已退出（{status}）"));
                }
            } else if let (Some(page), Some(tabs)) = (page.upgrade(), tabs.upgrade()) {
                tabs.close_page(&page);
            }
        });
    }

    let argv = command.unwrap_or_else(|| config.shell_argv());
    // 没有显式 cwd（也没有 OSC 7）时，从用户主目录开始，而不是继承
    // yimi-terminal 进程自己的 cwd。
    let cwd = cwd.map(Path::to_path_buf).or_else(home_directory);
    spawn_terminal(&terminal, &argv, cwd.as_deref());
}

fn home_directory() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
}

fn spawn_terminal(terminal: &vte4::Terminal, argv: &[String], cwd: Option<&Path>) {
    if argv.is_empty() {
        terminal.feed("yimi-terminal: 空命令\r\n".as_bytes());
        return;
    }
    let environment = terminal_environment();
    let env_refs: Vec<&str> = environment.iter().map(String::as_str).collect();
    let argv_refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    let working_directory = cwd.and_then(|path| path.to_str());
    let command_name = argv.first().cloned().unwrap_or_default();

    let callback_terminal = terminal.clone();
    terminal.spawn_async(
        vte4::PtyFlags::DEFAULT,
        working_directory,
        &argv_refs,
        &env_refs,
        adw::glib::SpawnFlags::DEFAULT,
        || {},
        -1,
        None::<&gio::Cancellable>,
        move |result| match result {
            Ok(pid) => callback_terminal.watch_child(pid),
            Err(error) => {
                tracing::error!(%error, "启动终端子进程失败");
                callback_terminal.feed(
                    format!("\r\nyimi-terminal: 无法启动 {command_name}：{error}\r\n").as_bytes(),
                );
            }
        },
    );
}

fn terminal_environment() -> Vec<String> {
    let mut environment: Vec<String> = std::env::vars_os()
        .map(|(key, value)| format!("{}={}", key.to_string_lossy(), value.to_string_lossy()))
        .filter(|entry| !entry.starts_with("TERM=") && !entry.starts_with("COLORTERM="))
        .collect();
    environment.push("TERM=xterm-256color".to_string());
    environment.push("COLORTERM=truecolor".to_string());
    environment
}

fn selected_terminal(tabs: &adw::TabView) -> Option<vte4::Terminal> {
    tabs.selected_page()
        .and_then(|page| page.child().downcast::<vte4::Terminal>().ok())
}

/// 把查找文本设成 VTE 的搜索正则；空文本清空搜索。
fn apply_search(terminal: &vte4::Terminal, pattern: &str) {
    if pattern.is_empty() {
        terminal.search_set_regex(None, 0);
        return;
    }
    // VTE 的搜索正则走 PCRE2，0x8 是 PCRE2_CASELESS。
    match vte4::Regex::for_search(pattern, 0x0000_0008) {
        Ok(regex) => {
            terminal.search_set_regex(Some(&regex), 0);
            terminal.search_find_next();
        }
        Err(_) => terminal.search_set_regex(None, 0),
    }
}

/// 按配置的列/行数估算初始窗口尺寸；字体度量还没就绪时回退默认值。
fn initial_size(terminal: &vte4::Terminal, config: &TerminalConfig) -> Option<(i32, i32)> {
    let columns = config.window.columns.clamp(20, 300) as i32;
    let rows = config.window.rows.clamp(5, 200) as i32;
    let (char_width, char_height) = if terminal.char_width() > 0 && terminal.char_height() > 0 {
        (terminal.char_width() as i32, terminal.char_height() as i32)
    } else {
        // 窗口还没 realize 时 VTE 可能给不出cell 尺寸，退回到 Pango 字体度量。
        let metrics = terminal
            .pango_context()
            .metrics(terminal.font().as_ref(), None);
        let scale = gtk::pango::SCALE;
        (
            (metrics.approximate_char_width() / scale).max(1),
            ((metrics.ascent() + metrics.descent()) / scale).max(1),
        )
    };
    let padding = config.window.padding as i32;
    // 标题栏 + 标签栏大约 84px；只能估算，窗口本身仍可自由缩放。
    let width = columns * char_width + padding * 2;
    let height = rows * char_height + padding * 2 + 84;
    Some((width.max(480), height.max(320)))
}

#[allow(deprecated)]
fn wire_title(terminal: &vte4::Terminal, page: &adw::TabPage) {
    let page = page.downgrade();
    terminal.connect_window_title_changed(move |terminal| {
        let Some(page) = page.upgrade() else {
            return;
        };
        if let Some(title) = terminal.window_title() {
            let title = title.trim();
            if !title.is_empty() {
                page.set_title(title);
            }
        }
    });
}

#[allow(deprecated)]
fn current_directory(tabs: &adw::TabView) -> Option<PathBuf> {
    let terminal = selected_terminal(tabs)?;
    let uri = terminal.current_directory_uri()?;
    gio::File::for_uri(uri.as_str()).path()
}

fn apply_config(terminal: &vte4::Terminal, config: &TerminalConfig, font_scale: f64) {
    let family = if config.font.use_system_monospace {
        "Monospace"
    } else {
        config.font.family.as_str()
    };
    let mut font = gtk::pango::FontDescription::new();
    font.set_family(family);
    font.set_size((config.font.size * gtk::pango::SCALE as f64) as i32);
    terminal.set_font(Some(&font));
    terminal.set_font_scale(font_scale);
    terminal.set_scrollback_lines(config.scrollback.lines as _);
    terminal.set_allow_hyperlink(true);
    terminal.set_mouse_autohide(true);
    terminal.set_cursor_shape(match config.cursor.shape.as_str() {
        "ibeam" => vte4::CursorShape::Ibeam,
        "underline" => vte4::CursorShape::Underline,
        _ => vte4::CursorShape::Block,
    });
    terminal.set_cursor_blink_mode(if config.cursor.blink {
        vte4::CursorBlinkMode::On
    } else {
        vte4::CursorBlinkMode::Off
    });

    if let Some(cursor) = parse_color(&config.colors.cursor) {
        terminal.set_color_cursor(Some(&cursor));
    }

    let foreground = parse_color(&config.colors.foreground);
    let background = parse_color(&config.colors.background);
    let palette: Vec<gtk::gdk::RGBA> = config
        .colors
        .palette
        .iter()
        .filter_map(|value| parse_color(value))
        .collect();
    let palette_refs: Vec<&gtk::gdk::RGBA> = palette.iter().collect();
    terminal.set_colors(foreground.as_ref(), background.as_ref(), &palette_refs);
}

fn parse_color(value: &str) -> Option<gtk::gdk::RGBA> {
    gtk::gdk::RGBA::parse(value).ok()
}

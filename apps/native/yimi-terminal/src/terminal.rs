//! 终端窗口与标签页。
//!
//! 每个标签一个 `vte4::Terminal`，PTY、选中、IME、超链接都由 VTE 管理。
//! 窗口只做外壳：标签栏、快捷键、配置应用与退出处理。

use std::cell::{Cell, RefCell};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use vte4::prelude::*;
use yimi_appkit::adw;
use yimi_appkit::adw::gio;
use yimi_appkit::adw::gtk;
use yimi_appkit::adw::prelude::*;
use yimi_appkit::{components, ui, YimiApp};

use crate::window::TerminalWindow;

use crate::config::TerminalConfig;

type OpenTab = Rc<dyn Fn(Option<PathBuf>, Option<Vec<String>>, Option<String>)>;

/// 标签页的运行时状态：关闭标签前要知道里面的子进程是否还在。
struct TabRuntime {
    page: components::CardTab,
    shell_executable: Option<PathBuf>,
    closed: Rc<Cell<bool>>,
    close_pending: Rc<Cell<bool>>,
    running: Rc<Cell<bool>>,
    pid: Rc<Cell<Option<gtk::glib::Pid>>>,
}

impl TabRuntime {
    /// A live login shell alone is not a job worth warning about.
    fn needs_close_confirmation(&self) -> bool {
        if !self.running.get() || self.closed.get() {
            return false;
        }
        let Some(shell) = &self.shell_executable else {
            // An explicit -e command is itself the job, even without children.
            return true;
        };
        let Some(pid) = self.pid.get() else {
            return false;
        };
        let Ok(terminal) = self.page.child.clone().downcast::<vte4::Terminal>() else {
            return true;
        };
        let Some(pty) = terminal.pty() else {
            return true;
        };
        // Job-control shells give foreground commands their own process group.
        let foreground = unsafe { libc::tcgetpgrp(pty.fd().as_raw_fd()) };
        if foreground <= 0 || foreground != pid.0 {
            return true;
        }
        // exec can replace the shell without changing its PID/process group.
        if std::fs::read_link(format!("/proc/{}/exe", pid.0))
            .as_ref()
            .ok()
            != Some(shell)
        {
            return true;
        }
        // Also protect background/stopped jobs when the shell has the prompt.
        std::fs::read_to_string(format!("/proc/{0}/task/{0}/children", pid.0))
            .map(|children| !children.trim().is_empty())
            .unwrap_or(true)
    }

    fn hangup(&self) {
        if self.closed.replace(true) {
            return;
        }
        if let Ok(terminal) = self.page.child.clone().downcast::<vte4::Terminal>() {
            terminal.set_input_enabled(false);
            if self.running.get() {
                if let Some(pid) = self.pid.get() {
                    hangup_process(&terminal, pid);
                }
            }
        }
    }
}

/// End the foreground job and shell without detaching a live PTY from VTE.
fn hangup_process(terminal: &vte4::Terminal, pid: gtk::glib::Pid) {
    // The child watcher owns/reaps this PID; callers use it only while running.
    if let Some(pty) = terminal.pty() {
        unsafe {
            let foreground = libc::tcgetpgrp(pty.fd().as_raw_fd());
            if foreground > 0 && foreground != libc::getpgrp() {
                libc::kill(-foreground, libc::SIGHUP);
            }
            libc::kill(pid.0, libc::SIGHUP);
        }
    }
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
pub fn build(app: &YimiApp, config: TerminalConfig, options: &LaunchOptions) -> TerminalWindow {
    let title = options.title.clone().unwrap_or_else(|| "终端".to_string());
    let window = TerminalWindow::new(app, &title);
    window.set_default_size(960, 640);
    window.window().add_css_class("yimi-terminal");

    let config = Rc::new(config);
    let font_scale = Rc::new(Cell::new(1.0f64));
    let tabs = components::CardTabs::new();

    let search = components::SearchToolbar::new("在当前标签中查找（正则表达式）");
    let search_entry = search.entry.clone();
    let search_bar = search.bar.clone();
    // Deliberately do not capture ordinary terminal typing to open search.
    window.add_top_bar(&search_bar);

    let new_button = tabs.add_button().clone();
    new_button.set_tooltip_text(Some("新建标签 (Ctrl+Shift+T)"));

    let menu = gio::Menu::new();
    menu.append(Some("新建标签"), Some("win.new-tab"));
    menu.append(Some("关闭标签"), Some("win.close-tab"));
    menu.append(Some("复制"), Some("win.copy"));
    menu.append(Some("粘贴"), Some("win.paste"));
    menu.append(Some("全选"), Some("win.select-all"));
    menu.append(Some("清屏"), Some("win.clear"));
    menu.append(Some("查找"), Some("win.find"));
    menu.append(Some("放大字号"), Some("win.zoom-in"));
    menu.append(Some("缩小字号"), Some("win.zoom-out"));
    menu.append(Some("重置字号"), Some("win.zoom-reset"));
    menu.append(Some("关于终端"), Some("win.about"));
    menu.append(Some("退出"), Some("win.quit"));
    let menu_button = components::menu_button(&menu, "终端菜单");
    tabs.widget()
        .set_action_widget(&menu_button, gtk::PackType::Start);
    menu_button.set_visible(true);

    // 每个标签的子进程是否还在运行，关闭标签时用来确认。
    let runtime: Rc<RefCell<Vec<TabRuntime>>> = Rc::new(RefCell::new(Vec::new()));

    let close_state = install_window_close_guard(window.window(), tabs.widget(), &runtime);

    // Stable content identity survives tab reorder.
    {
        let window = window.window().downgrade();
        let runtime = runtime.clone();
        let close_state = close_state.clone();
        tabs.widget().connect_page_removed(move |tabs, child, _| {
            if let Some(entry) = runtime.borrow().iter().find(|e| e.page.child == *child) {
                entry.hangup();
            }
            runtime.borrow_mut().retain(|e| e.page.child != *child);
            if tabs.n_pages() == 0 && !close_state.approved.get() {
                if let Some(window) = window.upgrade() {
                    window.close();
                }
            }
        });
    }
    {
        let window = window.window().downgrade();
        let runtime = runtime.clone();
        tabs.widget().connect_switch_page(move |_, child, _| {
            if let Some(window) = window.upgrade() {
                if let Some(entry) = runtime.borrow().iter().find(|e| e.page.child == *child) {
                    window.set_title(Some(entry.page.title.text().as_str()));
                }
            }
            child.grab_focus();
        });
    }

    // 查找条与选中标签联动。
    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        let search = search.clone();
        search_entry.connect_search_changed(move |_| {
            if !search_bar.is_search_mode() {
                return;
            }
            if let Some(terminal) = selected_terminal(&tabs) {
                update_search(&search, &terminal);
            }
        });
    }

    {
        let tabs = tabs.clone();
        let search = search.clone();
        search_entry.connect_next_match(move |_| {
            if let Some(terminal) = selected_terminal(&tabs) {
                find_match(&search, &terminal, true);
            }
        });
    }

    {
        let tabs = tabs.clone();
        let search = search.clone();
        search_entry.connect_previous_match(move |_| {
            if let Some(terminal) = selected_terminal(&tabs) {
                find_match(&search, &terminal, false);
            }
        });
    }

    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        let search = search.clone();
        search_bar.connect_search_mode_enabled_notify(move |bar| {
            if bar.is_search_mode() {
                if let Some(terminal) = selected_terminal(&tabs) {
                    update_search(&search, &terminal);
                }
                return;
            }
            if let Some(terminal) = selected_terminal(&tabs) {
                terminal.search_set_regex(None, 0);
                terminal.grab_focus();
            }
            search.set_feedback(None, false);
        });
    }

    {
        let tabs = tabs.clone();
        let search_bar = search_bar.clone();
        let search = search.clone();
        tabs.widget().connect_switch_page(move |_, child, _| {
            if !search_bar.is_search_mode() {
                return;
            }
            if let Ok(terminal) = child.clone().downcast::<vte4::Terminal>() {
                update_search(&search, &terminal);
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
    let window_for_open = window.window().downgrade();
    let open_tab: OpenTab = Rc::new(move |cwd, command, title| {
        let Some(window) = window_for_open.upgrade() else {
            return;
        };
        open_tab(
            &tabs_for_open,
            &config_for_open,
            scale_for_open.get(),
            cwd.as_deref(),
            command,
            title,
            &runtime_for_open,
            &window,
        );
    });

    {
        let open_tab = open_tab.clone();
        let tabs = tabs.clone();
        let runtime = runtime.clone();
        let new_button = new_button.clone();
        new_button.connect_clicked(move |_| {
            open_tab(current_directory(&tabs, &runtime), None, None);
        });
    }

    {
        let open_tab = open_tab.clone();
        let tabs = tabs.clone();
        let runtime = runtime.clone();
        ui::add_window_action(
            window.window(),
            "new-tab",
            Some("<primary><shift>t"),
            move || open_tab(current_directory(&tabs, &runtime), None, None),
        );
    }

    {
        let tabs = tabs.clone();
        let runtime = runtime.clone();
        let parent = window.window().downgrade();
        ui::add_window_action(
            window.window(),
            "close-tab",
            Some("<primary><shift>w"),
            move || {
                if let (Some(child), Some(window)) = (
                    tabs.widget().nth_page(tabs.widget().current_page()),
                    parent.upgrade(),
                ) {
                    request_close(tabs.widget(), &child, &runtime, &window);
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
                cycle_tab(tabs.widget(), true);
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
                cycle_tab(tabs.widget(), false);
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
            "select-all",
            Some("<primary><shift>a"),
            move || {
                if let Some(terminal) = selected_terminal(&tabs) {
                    terminal.select_all();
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
        let parent = window.window().downgrade();
        ui::add_window_action(
            window.window(),
            "quit",
            Some("<primary><shift>q"),
            move || {
                if let Some(window) = parent.upgrade() {
                    window.close();
                }
            },
        );
        // Appkit's application action must use the guarded path too.
        let application = app.application().downgrade();
        ui::add_app_action(app.application(), "quit", None, move || {
            if let Some(app) = application.upgrade() {
                for window in app.windows() {
                    window.close();
                }
            }
        });
        // Ctrl+Q belongs to terminal flow control.
        app.application().set_accels_for_action("app.quit", &[]);
    }

    window.set_content(tabs.widget());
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
        window.window(),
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
    tabs: &components::CardTabs,
    config: &TerminalConfig,
    font_scale: f64,
    cwd: Option<&Path>,
    command: Option<Vec<String>>,
    title: Option<String>,
    runtime: &Rc<RefCell<Vec<TabRuntime>>>,
    window: &gtk::ApplicationWindow,
) {
    let terminal = vte4::Terminal::new();
    terminal.search_set_wrap_around(true);
    apply_config(&terminal, config, font_scale);
    if let Ok(regex) = vte4::Regex::for_match(URL_PATTERN, PCRE2_MULTILINE) {
        let tag = terminal.match_add_regex(&regex, 0);
        terminal.match_set_cursor_name(tag, "pointer");
    }
    terminal.set_hexpand(true);
    terminal.set_vexpand(true);
    let padding = config.window.padding as i32;
    terminal.set_margin_top(padding);
    terminal.set_margin_bottom(padding);
    terminal.set_margin_start(padding);
    terminal.set_margin_end(padding);

    let shell_executable = if command.is_none() {
        config
            .shell_argv()
            .first()
            .and_then(gtk::glib::find_program_in_path)
            .and_then(|path| std::fs::canonicalize(path).ok())
    } else {
        None
    };
    let page = tabs.append(title.as_deref().unwrap_or("终端"), &terminal, true);
    let running = Rc::new(Cell::new(true));
    let closed = Rc::new(Cell::new(false));
    let pid = Rc::new(Cell::new(None));
    runtime.borrow_mut().push(TabRuntime {
        page: page.clone(),
        shell_executable,
        closed: closed.clone(),
        close_pending: Rc::new(Cell::new(false)),
        running: running.clone(),
        pid: pid.clone(),
    });
    if config.behavior.copy_on_select {
        terminal.connect_selection_changed(|terminal| {
            if terminal.has_selection() {
                terminal.copy_clipboard_format(vte4::Format::Text);
            }
        });
    }
    tabs.select(&page);
    window.set_title(Some(page.title.text().as_str()));
    terminal.grab_focus();
    wire_title(&terminal, &page.title);
    install_link_gestures(&terminal);
    {
        let window = window.downgrade();
        let tabs = tabs.widget().downgrade();
        let child = page.child.downgrade();
        page.title.connect_label_notify(move |title| {
            title.set_tooltip_text(Some(title.text().as_str()));
            if let (Some(window), Some(tabs), Some(child)) =
                (window.upgrade(), tabs.upgrade(), child.upgrade())
            {
                if tabs.nth_page(tabs.current_page()).as_ref() == Some(&child) {
                    window.set_title(Some(title.text().as_str()));
                }
            }
        });
    }
    {
        let tabs = tabs.widget().downgrade();
        let child = page.child.downgrade();
        let window = window.downgrade();
        let runtime = Rc::downgrade(runtime);
        page.close.connect_clicked(move |_| {
            if let (Some(tabs), Some(child), Some(window)) =
                (tabs.upgrade(), child.upgrade(), window.upgrade())
            {
                if let Some(runtime) = runtime.upgrade() {
                    request_close(&tabs, &child, &runtime, &window);
                }
            }
        });
    }
    {
        let title = page.title.downgrade();
        let child = page.child.downgrade();
        let tabs = tabs.widget().downgrade();
        let keep_open = config.behavior.keep_open_on_exit;
        let running = running.clone();
        terminal.connect_child_exited(move |terminal, status| {
            running.set(false);
            tracing::info!(status, "终端子进程退出");
            if keep_open {
                terminal.set_input_enabled(false);
                if let Some(title) = title.upgrade() {
                    title.set_text(&format!("已退出（{status}）"));
                }
            } else if let (Some(child), Some(tabs)) = (child.upgrade(), tabs.upgrade()) {
                if let Some(index) = tabs.page_num(&child) {
                    tabs.remove_page(Some(index));
                }
            }
        });
    }

    let argv = command.unwrap_or_else(|| config.shell_argv());
    // 没有显式 cwd（也没有 OSC 7）时，从用户主目录开始，而不是继承
    // yimi-terminal 进程自己的 cwd。
    let cwd = cwd.map(Path::to_path_buf).or_else(home_directory);
    spawn_terminal(&terminal, &argv, cwd.as_deref(), pid, running, closed);
}

fn cycle_tab(tabs: &gtk::Notebook, forward: bool) {
    if let Some(current) = tabs.current_page() {
        let count = tabs.n_pages();
        let next = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        tabs.set_current_page(Some(next));
    }
}

/// Shared by the system titlebar and both quit actions.
#[derive(Default)]
struct WindowCloseState {
    approved: Cell<bool>,
    pending: RefCell<Option<adw::AlertDialog>>,
}

fn install_window_close_guard(
    window: &gtk::ApplicationWindow,
    tabs: &gtk::Notebook,
    runtime: &Rc<RefCell<Vec<TabRuntime>>>,
) -> Rc<WindowCloseState> {
    let state = Rc::new(WindowCloseState::default());
    let guard = state.clone();
    let tabs = tabs.downgrade();
    let runtime = runtime.clone();
    window.connect_close_request(move |window| {
        let running = runtime
            .borrow()
            .iter()
            .filter(|e| e.needs_close_confirmation())
            .count();
        if guard.approved.get() || running == 0 {
            guard.approved.set(true);
            if let Some(dialog) = guard.pending.borrow_mut().take() {
                gtk::glib::idle_add_local_once(move || dialog.force_close());
            }
            for entry in runtime.borrow().iter() {
                entry.hangup();
            }
            if let Some(tabs) = tabs.upgrade() {
                while tabs.n_pages() > 0 {
                    tabs.remove_page(Some(0));
                }
            }
            runtime.borrow_mut().clear();
            return gtk::glib::Propagation::Proceed;
        }
        if guard.pending.borrow().is_some() {
            return gtk::glib::Propagation::Stop;
        }
        let dialog = ui::destructive_confirmation(
            "终端仍在运行",
            &format!("有 {running} 个标签仍在运行进程。关闭窗口会结束所有标签中的进程。确定关闭？"),
            "关闭终端",
        );
        let parent = window.downgrade();
        let weak_guard = Rc::downgrade(&guard);
        let tabs = tabs.clone();
        dialog.connect_response(None, move |_, response| {
            let Some(guard) = weak_guard.upgrade() else {
                return;
            };
            guard.pending.borrow_mut().take();
            if response == "confirm" {
                guard.approved.set(true);
                if let Some(window) = parent.upgrade() {
                    window.close();
                }
            } else if let Some(tabs) = tabs.upgrade() {
                if let Some(child) = tabs.nth_page(tabs.current_page()) {
                    child.grab_focus();
                }
            }
        });
        *guard.pending.borrow_mut() = Some(dialog.clone());
        dialog.present(Some(window));
        gtk::glib::Propagation::Stop
    });
    state
}

fn request_close(
    tabs: &gtk::Notebook,
    child: &gtk::Widget,
    runtime: &Rc<RefCell<Vec<TabRuntime>>>,
    window: &gtk::ApplicationWindow,
) {
    let Some((needs_confirmation, pending)) = runtime
        .borrow()
        .iter()
        .find(|e| e.page.child == *child)
        .map(|e| (e.needs_close_confirmation(), e.close_pending.clone()))
    else {
        return;
    };
    if !needs_confirmation {
        if let Some(entry) = runtime.borrow().iter().find(|e| e.page.child == *child) {
            entry.hangup();
        }
        if let Some(index) = tabs.page_num(child) {
            tabs.remove_page(Some(index));
        }
        return;
    }
    if pending.replace(true) {
        return;
    }
    let dialog = ui::destructive_confirmation(
        "标签仍在运行",
        "关闭标签会结束其中的进程。确定关闭？",
        "关闭",
    );
    let runtime = Rc::downgrade(runtime);
    let tabs = tabs.downgrade();
    let child = child.downgrade();
    dialog.connect_response(None, move |_, response| {
        pending.set(false);
        if response == "confirm" {
            if let (Some(tabs), Some(child)) = (tabs.upgrade(), child.upgrade()) {
                if let Some(runtime) = runtime.upgrade() {
                    if let Some(entry) = runtime.borrow().iter().find(|e| e.page.child == child) {
                        entry.hangup();
                    }
                }
                if let Some(index) = tabs.page_num(&child) {
                    tabs.remove_page(Some(index));
                }
            }
        }
    });
    dialog.present(Some(window));
}

fn home_directory() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
}

fn spawn_terminal(
    terminal: &vte4::Terminal,
    argv: &[String],
    cwd: Option<&Path>,
    pid: Rc<Cell<Option<gtk::glib::Pid>>>,
    running: Rc<Cell<bool>>,
    closed: Rc<Cell<bool>>,
) {
    if argv.is_empty() {
        running.set(false);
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
            Ok(child_pid) => {
                pid.set(Some(child_pid));
                if closed.get() {
                    hangup_process(&callback_terminal, child_pid);
                }
                // spawn_async already installs VTE's child watcher.
            }
            Err(error) => {
                running.set(false);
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

fn selected_terminal(tabs: &components::CardTabs) -> Option<vte4::Terminal> {
    tabs.widget()
        .nth_page(tabs.widget().current_page())
        .and_then(|child| child.downcast::<vte4::Terminal>().ok())
}

/// 把查找文本设成 VTE 的搜索正则；空文本清空搜索。
fn update_search(search: &components::SearchToolbar, terminal: &vte4::Terminal) {
    let text = search.entry.text();
    if text.is_empty() {
        terminal.search_set_regex(None, 0);
        search.set_feedback(None, false);
        return;
    }
    match vte4::Regex::for_search(text.as_str(), PCRE2_MULTILINE | 0x0000_0008) {
        Ok(regex) => {
            terminal.search_set_regex(Some(&regex), 0);
            search.set_feedback(None, false);
            find_match(search, terminal, true);
        }
        Err(_) => {
            terminal.search_set_regex(None, 0);
            search.set_feedback(Some("正则表达式无效"), true);
        }
    }
}

fn find_match(search: &components::SearchToolbar, terminal: &vte4::Terminal, forward: bool) {
    if search.entry.text().is_empty() || search.entry.has_css_class("error") {
        return;
    }
    let found = if forward {
        terminal.search_find_next()
    } else {
        terminal.search_find_previous()
    };
    search.set_feedback(
        if found {
            None
        } else {
            Some("没有更多匹配")
        },
        false,
    );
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
fn wire_title(terminal: &vte4::Terminal, page: &gtk::Label) {
    let page = page.downgrade();
    terminal.connect_window_title_changed(move |terminal| {
        let Some(page) = page.upgrade() else {
            return;
        };
        if let Some(title) = terminal.window_title() {
            let title = title.trim();
            if !title.is_empty() {
                page.set_text(title);
            }
        }
    });
}

#[allow(deprecated)]
fn current_directory(
    tabs: &components::CardTabs,
    runtime: &Rc<RefCell<Vec<TabRuntime>>>,
) -> Option<PathBuf> {
    let child = tabs.widget().nth_page(tabs.widget().current_page())?;
    let terminal = child.clone().downcast::<vte4::Terminal>().ok()?;
    if let Some(uri) = terminal.current_directory_uri() {
        if let Some(path) = gio::File::for_uri(uri.as_str()).path() {
            return Some(path);
        }
    }
    // bash 默认不发 OSC 7，退回到子进程的 cwd。
    let pid = runtime
        .borrow()
        .iter()
        .find(|entry| entry.page.child == child)
        .and_then(|entry| entry.pid.get())?;
    std::fs::read_link(format!("/proc/{}/cwd", pid.0)).ok()
}

// VTE requires multiline mode for terminal text matching.
const PCRE2_MULTILINE: u32 = 0x0000_0400;

/// URL 匹配正则（VTE 用 PCRE2）。`Ctrl+Click` 和右键「打开链接」共用。
const URL_PATTERN: &str = r#"(?i)\b(?:https?://|ftp://|mailto:)[^\s"'<>]+"#;

/// 从点击位置取链接：先看 OSC 8 超链接，再看正则匹配到的纯文本 URL。
fn link_at(terminal: &vte4::Terminal, x: f64, y: f64) -> Option<String> {
    if let Some(uri) = terminal.check_hyperlink_at(x, y) {
        let uri = uri.to_string();
        if !uri.is_empty() {
            return Some(uri);
        }
    }
    let (text, tag) = terminal.check_match_at(x, y);
    if tag >= 0 {
        text.map(|value| clean_url(value.to_string()))
    } else {
        None
    }
}

/// 去掉 URL 末尾常见的标点；括号只在没有配对时才去掉。
fn clean_url(mut uri: String) -> String {
    loop {
        let Some(last) = uri.chars().last() else {
            return uri;
        };
        let trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            ')' => uri.matches('(').count() < uri.matches(')').count(),
            ']' => uri.matches('[').count() < uri.matches(']').count(),
            _ => false,
        };
        if !trim {
            return uri;
        }
        uri.pop();
    }
}

fn open_uri(uri: &str) {
    if let Err(error) = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>) {
        tracing::warn!(%error, %uri, "打开链接失败");
    }
}

/// 给一个 terminal 装上 Ctrl+Click 打开链接和右键菜单。
fn install_link_gestures(terminal: &vte4::Terminal) {
    let ctrl_click = gtk::GestureClick::new();
    ctrl_click.set_button(gtk::gdk::BUTTON_PRIMARY);
    {
        let terminal = terminal.clone();
        ctrl_click.connect_pressed(move |gesture, _, x, y| {
            let ctrl = gesture
                .current_event()
                .map(|event| {
                    event
                        .modifier_state()
                        .contains(gtk::gdk::ModifierType::CONTROL_MASK)
                })
                .unwrap_or(false);
            if !ctrl {
                return;
            }
            if let Some(uri) = link_at(&terminal, x, y) {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                open_uri(&uri);
            }
        });
    }
    terminal.add_controller(ctrl_click);

    let group = gio::SimpleActionGroup::new();
    for (name, callback) in [
        (
            "copy",
            Box::new(|terminal: &vte4::Terminal| {
                terminal.copy_clipboard_format(vte4::Format::Text);
            }) as Box<dyn Fn(&vte4::Terminal)>,
        ),
        (
            "paste",
            Box::new(|terminal: &vte4::Terminal| {
                terminal.paste_clipboard();
            }),
        ),
        (
            "select-all",
            Box::new(|terminal: &vte4::Terminal| {
                terminal.select_all();
            }),
        ),
        (
            "clear",
            Box::new(|terminal: &vte4::Terminal| {
                terminal.reset(true, true);
            }),
        ),
    ] {
        let action = gio::SimpleAction::new(name, None);
        let terminal = terminal.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(terminal) = terminal.upgrade() {
                callback(&terminal);
            }
        });
        group.add_action(&action);
    }

    let link: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let open_link = gio::SimpleAction::new("open-link", None);
    open_link.set_enabled(false);
    {
        let link = link.clone();
        open_link.connect_activate(move |_, _| {
            if let Some(uri) = link.borrow().as_deref() {
                open_uri(uri);
            }
        });
    }
    group.add_action(&open_link);
    terminal.insert_action_group("ctx", Some(&group));

    let menu = gio::Menu::new();
    menu.append(Some("复制"), Some("ctx.copy"));
    menu.append(Some("粘贴"), Some("ctx.paste"));
    menu.append(Some("全选"), Some("ctx.select-all"));
    menu.append(Some("打开链接"), Some("ctx.open-link"));
    menu.append(Some("清屏"), Some("ctx.clear"));

    // Let VTE own popup creation, positioning and dismissal. A separate click
    // gesture competes with VTE's own gesture and mouse-reporting handling.
    terminal.set_context_menu_model(Some(&menu));
    let copy = group
        .lookup_action("copy")
        .and_downcast::<gio::SimpleAction>();
    terminal.connect_local("setup-context-menu", false, move |values| {
        use gtk::glib::translate::ToGlibPtr;

        let Ok(terminal) = values[0].get::<vte4::Terminal>() else {
            return None;
        };
        // vte4 0.10 does not wrap VteEventContext. The opaque pointer is borrowed
        // only for this signal emission and must never be retained.
        let context = unsafe {
            gtk::glib::gobject_ffi::g_value_get_pointer(values[1].to_glib_none().0)
                .cast::<vte4::ffi::VteEventContext>()
        };
        let mut x = 0.0;
        let mut y = 0.0;
        let has_position = !context.is_null()
            && unsafe {
                vte4::ffi::vte_event_context_get_coordinates(context, &mut x, &mut y) != 0
            };
        let uri = has_position.then(|| link_at(&terminal, x, y)).flatten();
        open_link.set_enabled(uri.is_some());
        *link.borrow_mut() = uri;
        if let Some(copy) = &copy {
            copy.set_enabled(terminal.has_selection());
        }
        None
    });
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

#[cfg(test)]
mod tests {
    use super::clean_url;

    /// Real VTE + shared controls, isolated settings, no interactive shell.
    #[test]
    #[ignore = "requires a desktop display; run with GSK_RENDERER=cairo and GSETTINGS_BACKEND=memory"]
    fn terminal_component_flow() {
        use super::*;
        fn settle() {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(400);
            while std::time::Instant::now() < until {
                let context = gtk::glib::MainContext::default();
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        fn descendants(widget: &gtk::Widget, all: &mut Vec<gtk::Widget>) {
            all.push(widget.clone());
            let mut child = widget.first_child();
            while let Some(current) = child {
                descendants(&current, all);
                child = current.next_sibling();
            }
        }
        adw::init().unwrap();
        let app = YimiApp::new_non_unique("yimi-terminal-component-check", "终端组件检查");
        app.application()
            .register(None::<&gio::Cancellable>)
            .unwrap();
        let display = gtk::gdk::Display::default().unwrap();
        let theme = components::ThemeProvider::new(&display, components::Theme::Dark);
        let mut config = TerminalConfig::default();
        config.behavior.keep_open_on_exit = true;
        let options = LaunchOptions {
            command: vec![
                "/usr/bin/printf".into(),
                "Yimi terminal component check\n色 组 态 与\n".into(),
            ],
            ..Default::default()
        };
        let window = build(&app, config, &options);
        settle();
        let mut widgets = Vec::new();
        descendants(window.window().upcast_ref(), &mut widgets);
        let bar = widgets
            .iter()
            .find_map(|w| w.clone().downcast::<gtk::SearchBar>().ok())
            .unwrap();
        let entry = widgets
            .iter()
            .find_map(|w| w.clone().downcast::<gtk::SearchEntry>().ok())
            .unwrap();
        let tabs = widgets
            .iter()
            .find_map(|w| w.clone().downcast::<gtk::Notebook>().ok())
            .unwrap();
        let terminal = tabs
            .nth_page(tabs.current_page())
            .unwrap()
            .downcast::<vte4::Terminal>()
            .unwrap();
        assert!(widgets.iter().any(|w| w.has_css_class("yimi-card-tabs")));
        gtk::prelude::WidgetExt::activate_action(window.window(), "win.find", None).unwrap();
        settle();
        assert!(bar.is_search_mode());
        entry.set_text("[");
        entry.emit_by_name::<()>("search-changed", &[]);
        assert!(entry.has_css_class("error"));
        entry.set_text("Yimi");
        entry.emit_by_name::<()>("search-changed", &[]);
        assert!(!entry.has_css_class("error"));
        assert!(terminal.search_get_regex().is_some());
        assert!(!widgets
            .iter()
            .filter_map(|w| w.clone().downcast::<gtk::Label>().ok())
            .any(|l| l.is_visible() && l.text() == "没有更多匹配"));
        for name in ["上一处", "下一处"] {
            let button = widgets
                .iter()
                .filter_map(|w| w.clone().downcast::<gtk::Button>().ok())
                .find(|b| b.tooltip_text().is_some_and(|t| t.starts_with(name)))
                .unwrap();
            button.emit_clicked();
        }
        let dialog = ui::destructive_confirmation("关闭标签", "测试", "关闭");
        assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
        assert_eq!(dialog.close_response().as_str(), "cancel");
        assert_eq!(
            dialog.response_appearance("confirm"),
            adw::ResponseAppearance::Destructive
        );
        let menu = widgets
            .iter()
            .find_map(|w| w.clone().downcast::<gtk::MenuButton>().ok())
            .unwrap();
        for (name, mode) in [
            ("dark", components::Theme::Dark),
            ("light", components::Theme::Light),
        ] {
            theme.set_theme(mode);
            menu.popup();
            settle();
            if let Some(directory) = std::env::var_os("YIMI_TERMINAL_CAPTURE_DIR") {
                let directory = std::path::PathBuf::from(directory);
                std::fs::create_dir_all(&directory).unwrap();
                let paintable = gtk::WidgetPaintable::new(Some(window.window()));
                let snapshot = gtk::Snapshot::new();
                paintable.snapshot(
                    &snapshot,
                    window.window().width() as f64,
                    window.window().height() as f64,
                );
                let node = snapshot.to_node().unwrap();
                window
                    .window()
                    .renderer()
                    .unwrap()
                    .render_texture(&node, None)
                    .save_to_png(directory.join(format!("terminal-{name}.png")))
                    .unwrap();
            }
            if let Some(popover) = menu.popover() {
                assert!(popover.is_visible());
                if let Some(directory) = std::env::var_os("YIMI_TERMINAL_CAPTURE_DIR") {
                    let paintable = gtk::WidgetPaintable::new(Some(&popover));
                    let snapshot = gtk::Snapshot::new();
                    paintable.snapshot(&snapshot, popover.width() as f64, popover.height() as f64);
                    let node = snapshot.to_node().unwrap();
                    window
                        .window()
                        .renderer()
                        .unwrap()
                        .render_texture(&node, None)
                        .save_to_png(
                            std::path::PathBuf::from(directory).join(format!("menu-{name}.png")),
                        )
                        .unwrap();
                }
            }
            menu.popdown();
        }
        let close = widgets
            .iter()
            .filter_map(|w| w.clone().downcast::<gtk::Button>().ok())
            .find(|b| b.tooltip_text().is_some_and(|t| t.starts_with("关闭查找")))
            .unwrap();
        close.emit_clicked();
        assert!(!bar.is_search_mode());
        assert!(terminal.search_get_regex().is_none());
        let cards = components::CardTabs::new();
        let runtime = Rc::new(RefCell::new(Vec::new()));
        let mut cfg = TerminalConfig::default();
        cfg.behavior.keep_open_on_exit = true;
        for title in ["第一页", "第二页", "第三页"] {
            open_tab(
                &cards,
                &cfg,
                1.0,
                None,
                Some(vec!["/usr/bin/printf".into(), title.into()]),
                Some(title.into()),
                &runtime,
                window.window(),
            );
        }
        settle();
        assert_eq!(cards.widget().n_pages(), 3);
        assert!(runtime.borrow().iter().all(|e| !e.running.get()));
        let first = runtime.borrow()[0].page.clone();
        let second = runtime.borrow()[1].page.clone();
        let third = runtime.borrow()[2].page.clone();
        cards.select(&second);
        assert_eq!(
            selected_terminal(&cards).unwrap().upcast::<gtk::Widget>(),
            second.child
        );
        cycle_tab(cards.widget(), true);
        assert_eq!(cards.widget().current_page(), Some(2));
        cycle_tab(cards.widget(), true);
        assert_eq!(cards.widget().current_page(), Some(0));
        cycle_tab(cards.widget(), false);
        assert_eq!(cards.widget().current_page(), Some(2));
        cards.widget().reorder_child(&first.child, Some(2));
        first.close.emit_clicked();
        assert_eq!(cards.widget().n_pages(), 2);
        assert!(cards.widget().page_num(&second.child).is_some());
        assert!(cards.widget().page_num(&third.child).is_some());
        first.close.emit_clicked();
        assert_eq!(cards.widget().n_pages(), 2);
        cfg.behavior.keep_open_on_exit = false;
        open_tab(
            &cards,
            &cfg,
            1.0,
            None,
            Some(vec!["/usr/bin/printf".into(), "done".into()]),
            None,
            &runtime,
            window.window(),
        );
        cards.select(&second);
        settle();
        assert_eq!(cards.widget().n_pages(), 2);
        assert_eq!(
            cards.widget().nth_page(cards.widget().current_page()),
            Some(second.child)
        );
        // Real PTYs verify cancellation preserves the session and confirmation
        // releases it even while this test keeps strong widget references.
        let close_window = TerminalWindow::new(&app, "关闭回归");
        let live_tabs = components::CardTabs::new();
        close_window.set_content(live_tabs.widget());
        let live_runtime = Rc::new(RefCell::new(Vec::new()));
        let close_state =
            install_window_close_guard(close_window.window(), live_tabs.widget(), &live_runtime);
        let cfg = TerminalConfig::default();
        for _ in 0..2 {
            open_tab(
                &live_tabs,
                &cfg,
                1.0,
                None,
                Some(vec!["/bin/cat".into()]),
                None,
                &live_runtime,
                close_window.window(),
            );
        }
        close_window.present();
        settle();
        let children: Vec<_> = live_runtime
            .borrow()
            .iter()
            .map(|e| {
                (
                    e.page.child.clone().downcast::<vte4::Terminal>().unwrap(),
                    e.pid.get().unwrap(),
                    e.running.clone(),
                )
            })
            .collect();
        close_window.window().close();
        settle();
        let pending = close_state.pending.borrow().clone().unwrap();
        assert_eq!(pending.default_response().as_deref(), Some("cancel"));
        assert!(pending.body().contains("2 个标签"));
        close_window.window().close();
        assert_eq!(close_state.pending.borrow().as_ref(), Some(&pending));
        fn respond(dialog: &adw::AlertDialog, label: &str) {
            let mut widgets = Vec::new();
            descendants(dialog.upcast_ref(), &mut widgets);
            let button = widgets
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Button>().ok())
                .find(|b| b.label().as_deref() == Some(label))
                .expect("response button");
            button.emit_clicked();
            settle();
        }
        respond(&pending, "取消");
        assert!(close_state.pending.borrow().is_none());
        assert!(!close_state.approved.get());
        assert_eq!(live_tabs.widget().n_pages(), 2);
        assert!(close_window.window().is_visible());
        assert!(children
            .iter()
            .all(|(t, _, running)| t.pty().is_some() && running.get()));
        // A child exits while the window confirmation is open.
        close_window.window().close();
        settle();
        let pending = close_state.pending.borrow().clone().unwrap();
        children[0].0.feed_child(&[4]);
        settle();
        assert!(!children[0].2.get());
        assert_eq!(live_tabs.widget().n_pages(), 1);
        respond(&pending, "关闭终端");
        assert!(close_state.approved.get());
        assert!(live_runtime.borrow().is_empty());
        assert_eq!(live_tabs.widget().n_pages(), 0);
        assert!(!close_window.window().is_visible());
        assert!(children.iter().all(|(t, _, _)| !t.is_input_enabled()));
        // Session hangup is asynchronous; wait at most two seconds for VTE to reap.
        for _ in 0..5 {
            if children
                .iter()
                .all(|(_, pid, _)| !std::path::Path::new(&format!("/proc/{}", pid.0)).exists())
            {
                break;
            }
            settle();
        }
        assert!(children
            .iter()
            .all(|(_, pid, _)| !std::path::Path::new(&format!("/proc/{}", pid.0)).exists()));
        // Exercise the actual window and application actions, not only helpers.
        fn current_dialog(window: &gtk::ApplicationWindow) -> adw::AlertDialog {
            let mut widgets = Vec::new();
            descendants(window.upcast_ref(), &mut widgets);
            for root in gtk::Window::list_toplevels() {
                if let Some(top) = root.downcast_ref::<gtk::Window>() {
                    if top.transient_for().as_ref() == Some(window.upcast_ref()) {
                        descendants(&root, &mut widgets);
                    }
                }
            }
            widgets
                .into_iter()
                .filter_map(|w| w.downcast::<adw::AlertDialog>().ok())
                .find(|d| d.is_visible())
                .expect("visible close confirmation")
        }
        let live_options = LaunchOptions {
            command: vec!["/bin/cat".into()],
            ..Default::default()
        };
        let action_window = build(&app, TerminalConfig::default(), &live_options);
        settle();
        let mut action_widgets = Vec::new();
        descendants(action_window.window().upcast_ref(), &mut action_widgets);
        let action_terminal = action_widgets
            .into_iter()
            .find_map(|w| w.downcast::<vte4::Terminal>().ok())
            .unwrap();
        gtk::prelude::WidgetExt::activate_action(action_window.window(), "win.quit", None).unwrap();
        settle();
        respond(&current_dialog(action_window.window()), "取消");
        assert!(action_window.window().is_visible());
        assert!(action_terminal.is_input_enabled());
        app.application().activate_action("quit", None);
        settle();
        respond(&current_dialog(action_window.window()), "取消");
        assert!(action_window.window().is_visible());
        assert!(app.application().accels_for_action("app.quit").is_empty());
        assert!(app
            .application()
            .accels_for_action("win.quit")
            .iter()
            .any(|s| gtk::accelerator_parse(s.as_str())
                == gtk::accelerator_parse("<primary><shift>q")));
        // Last child exiting while a dialog is open must also close cleanly.
        action_window.window().close();
        settle();
        action_terminal.feed_child(&[4]);
        settle();
        assert!(!action_window.window().is_visible());

        let confirmed_window = build(&app, TerminalConfig::default(), &live_options);
        settle();
        app.application().activate_action("quit", None);
        settle();
        respond(&current_dialog(confirmed_window.window()), "关闭终端");
        assert!(!confirmed_window.window().is_visible());
        // Closing during asynchronous spawn must hang up the eventual child.
        let early_window = TerminalWindow::new(&app, "启动期间关闭");
        let early_tabs = components::CardTabs::new();
        early_window.set_content(early_tabs.widget());
        let early_runtime = Rc::new(RefCell::new(Vec::new()));
        let early_state =
            install_window_close_guard(early_window.window(), early_tabs.widget(), &early_runtime);
        open_tab(
            &early_tabs,
            &TerminalConfig::default(),
            1.0,
            None,
            Some(vec!["/bin/cat".into()]),
            None,
            &early_runtime,
            early_window.window(),
        );
        let early_pid = early_runtime.borrow()[0].pid.clone();
        let early_running = early_runtime.borrow()[0].running.clone();
        assert!(early_pid.get().is_none());
        early_window.present();
        early_window.window().close();
        let pending = early_state.pending.borrow().clone().unwrap();
        respond(&pending, "关闭终端");
        for _ in 0..5 {
            if !early_running.get() {
                break;
            }
            settle();
        }
        assert!(!early_window.window().is_visible());
        assert!(early_runtime.borrow().is_empty());
        assert!(!early_running.get());
        if let Some(pid) = early_pid.get() {
            assert!(!std::path::Path::new(&format!("/proc/{}", pid.0)).exists());
        }

        // A failed spawn has no running child and must not ask to terminate one.
        let failed_options = LaunchOptions {
            command: vec!["/definitely/not/a/yimi-test-command".into()],
            ..Default::default()
        };
        let failed_window = build(&app, TerminalConfig::default(), &failed_options);
        settle();
        assert!(failed_window.window().is_visible());
        gtk::prelude::WidgetExt::activate_action(failed_window.window(), "win.quit", None).unwrap();
        settle();
        assert!(!failed_window.window().is_visible());
        // Controlled interactive bash: do not read rc/inputrc or save user history.
        fn open_test_shell(
            tabs: &components::CardTabs,
            runtime: &Rc<RefCell<Vec<TabRuntime>>>,
            window: &gtk::ApplicationWindow,
        ) -> components::CardTab {
            open_tab(
                tabs,
                &TerminalConfig::default(),
                1.0,
                None,
                Some(vec![
                    "/usr/bin/env".into(),
                    "HISTFILE=/dev/null".into(),
                    "INPUTRC=/dev/null".into(),
                    "/bin/bash".into(),
                    "--noprofile".into(),
                    "--norc".into(),
                    "-i".into(),
                ]),
                None,
                runtime,
                window,
            );
            let mut entries = runtime.borrow_mut();
            let entry = entries.last_mut().unwrap();
            // The test supplies shell flags explicitly; mark the same shell
            // identity production obtains from config for default-shell tabs.
            entry.shell_executable = Some(std::fs::canonicalize("/bin/bash").unwrap());
            entry.page.clone()
        }
        fn wait_for(mut predicate: impl FnMut() -> bool) {
            for _ in 0..10 {
                if predicate() {
                    return;
                }
                settle();
            }
            assert!(predicate(), "timed out waiting for shell job state");
        }
        let idle_window = TerminalWindow::new(&app, "空闲 shell 关闭");
        let idle_tabs = components::CardTabs::new();
        let idle_runtime = Rc::new(RefCell::new(Vec::new()));
        idle_window.set_content(idle_tabs.widget());
        let idle_guard =
            install_window_close_guard(idle_window.window(), idle_tabs.widget(), &idle_runtime);
        let idle_a = open_test_shell(&idle_tabs, &idle_runtime, idle_window.window());
        open_test_shell(&idle_tabs, &idle_runtime, idle_window.window());
        idle_window.present();
        settle();
        wait_for(|| {
            idle_runtime
                .borrow()
                .iter()
                .all(|e| e.pid.get().is_some() && !e.needs_close_confirmation())
        });
        let idle_pids: Vec<_> = idle_runtime
            .borrow()
            .iter()
            .map(|e| e.pid.get().unwrap())
            .collect();
        idle_a.close.emit_clicked();
        assert_eq!(
            idle_tabs.widget().n_pages(),
            1,
            "idle shell tab closes without a dialog"
        );
        assert!(idle_guard.pending.borrow().is_none());
        idle_window.window().close();
        assert!(idle_guard.pending.borrow().is_none());
        assert!(idle_guard.approved.get());
        assert!(!idle_window.window().is_visible());
        wait_for(|| {
            idle_pids
                .iter()
                .all(|pid| !std::path::Path::new(&format!("/proc/{}", pid.0)).exists())
        });

        let jobs_window = TerminalWindow::new(&app, "shell 任务关闭");
        let job_tabs = components::CardTabs::new();
        let job_runtime = Rc::new(RefCell::new(Vec::new()));
        jobs_window.set_content(job_tabs.widget());
        let jobs_guard =
            install_window_close_guard(jobs_window.window(), job_tabs.widget(), &job_runtime);
        open_test_shell(&job_tabs, &job_runtime, jobs_window.window());
        let job_page = open_test_shell(&job_tabs, &job_runtime, jobs_window.window());
        jobs_window.present();
        settle();
        wait_for(|| {
            job_runtime
                .borrow()
                .iter()
                .all(|e| e.pid.get().is_some() && !e.needs_close_confirmation())
        });
        let job_terminal = job_page.child.clone().downcast::<vte4::Terminal>().unwrap();
        job_terminal.feed_child(
            b"/bin/sleep 30
",
        );
        wait_for(|| job_runtime.borrow()[1].needs_close_confirmation());
        jobs_window.window().close();
        settle();
        let pending = jobs_guard.pending.borrow().clone().unwrap();
        assert!(
            pending.body().contains("1 个标签"),
            "idle shell is excluded from the warning count"
        );
        respond(&pending, "取消");
        assert!(jobs_window.window().is_visible());
        job_terminal.feed_child(&[3]);
        wait_for(|| !job_runtime.borrow()[1].needs_close_confirmation());
        // Background work must still be protected even with an idle prompt.
        job_terminal.feed_child(
            b"/bin/sleep 30 &
",
        );
        wait_for(|| job_runtime.borrow()[1].needs_close_confirmation());
        job_page.close.emit_clicked();
        settle();
        respond(&current_dialog(jobs_window.window()), "取消");
        assert_eq!(job_tabs.widget().n_pages(), 2);
        job_terminal.feed_child(
            b"kill -KILL $(jobs -p)
",
        );
        wait_for(|| !job_runtime.borrow()[1].needs_close_confirmation());
        // exec keeps the PID and pgrp, so executable identity must detect it.
        job_terminal.feed_child(
            b"exec /bin/cat
",
        );
        wait_for(|| job_runtime.borrow()[1].needs_close_confirmation());
        job_page.close.emit_clicked();
        settle();
        respond(&current_dialog(jobs_window.window()), "关闭");
        assert_eq!(job_tabs.widget().n_pages(), 1);
        jobs_window.window().close();
        assert!(jobs_guard.pending.borrow().is_none());
        assert!(!jobs_window.window().is_visible());
        window.window().close();
        settle();
    }

    #[test]
    fn trims_trailing_punctuation() {
        assert_eq!(
            clean_url("https://example.com/foo.".to_string()),
            "https://example.com/foo"
        );
        assert_eq!(
            clean_url("https://example.com/a,b".to_string()),
            "https://example.com/a,b"
        );
        assert_eq!(
            clean_url("https://example.com/x)".to_string()),
            "https://example.com/x"
        );
    }

    #[test]
    fn keeps_balanced_parentheses() {
        assert_eq!(
            clean_url("https://example.com/wiki/Foo_(bar)".to_string()),
            "https://example.com/wiki/Foo_(bar)"
        );
    }
}

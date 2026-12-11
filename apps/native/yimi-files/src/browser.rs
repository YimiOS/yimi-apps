//! 文件浏览器窗口：真实目录、历史栈、面包屑、列表视图与打开动作。

use std::cell::{Cell, RefCell};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use yimi_appkit::adw;
use yimi_appkit::adw::{gio, glib, gtk};
use yimi_appkit::prelude::*;
use yimi_appkit::{ui, YimiApp, YimiWindow};

use crate::entry::{format_size, read_directory, Entry};
use crate::operations;

#[derive(Clone)]
struct Clipboard {
    paths: Vec<PathBuf>,
    cut: bool,
}

struct State {
    current: PathBuf,
    history: Vec<PathBuf>,
    index: usize,
    show_hidden: bool,
    search_query: String,
}

pub struct Browser {
    pub window: YimiWindow,
    state: RefCell<State>,
    list: gio::ListStore,
    selection: gtk::SingleSelection,
    stack: gtk::Stack,
    status: gtk::Label,
    error_page: adw::StatusPage,
    breadcrumb: gtk::Box,
    hidden_button: gtk::ToggleButton,
    search_bar: gtk::SearchBar,
    search_entry: gtk::SearchEntry,
    back_button: gtk::Button,
    forward_button: gtk::Button,
    sidebar: gtk::ListBox,
    sidebar_paths: RefCell<Vec<PathBuf>>,
    clipboard: RefCell<Clipboard>,
    directory_signature: RefCell<String>,
    grid_mode: Cell<bool>,
}

impl Browser {
    pub fn build(app: &YimiApp, initial: Option<PathBuf>) -> Rc<Self> {
        let window = YimiWindow::new(app, "文件");
        window.set_default_size(1040, 700);
        window.window().add_css_class("yimi-files");
        let theme_button = crate::theme::install(window.window());

        let (sidebar, sidebar_paths) = build_sidebar();
        let sidebar_scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&sidebar)
            .build();
        sidebar_scroller.set_size_request(190, -1);

        let list = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(list.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let view = gtk::ColumnView::new(Some(selection.clone()));
        view.set_show_row_separators(true);
        view.set_show_column_separators(false);
        view.set_reorderable(false);

        let list_scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&view)
            .build();

        let grid_factory = grid_factory();
        let grid = gtk::GridView::new(Some(selection.clone()), Some(grid_factory));
        grid.set_max_columns(8);
        grid.set_min_columns(2);
        grid.set_single_click_activate(false);
        let grid_scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&grid)
            .build();

        let empty_page = adw::StatusPage::builder()
            .title("空文件夹")
            .description("这里没有可显示的项目。")
            .icon_name("folder-symbolic")
            .build();
        let error_page = adw::StatusPage::builder()
            .title("无法打开文件夹")
            .icon_name("dialog-error-symbolic")
            .build();

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_vexpand(true);
        stack.add_named(&list_scroller, Some("content"));
        stack.add_named(&grid_scroller, Some("grid"));
        stack.add_named(&empty_page, Some("empty"));
        stack.add_named(&error_page, Some("error"));

        let status = gtk::Label::new(Some(""));
        status.set_xalign(0.0);
        status.set_margin_start(10);
        status.set_margin_end(10);
        status.set_margin_top(5);
        status.set_margin_bottom(5);
        status.add_css_class("dim-label");

        let search_entry = gtk::SearchEntry::new();
        search_entry.set_placeholder_text(Some("搜索当前文件夹"));
        search_entry.set_hexpand(true);
        let search_bar = gtk::SearchBar::new();
        search_bar.set_child(Some(&search_entry));
        search_bar.set_key_capture_widget(Some(window.window()));

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&search_bar);
        content.append(&stack);
        content.append(&status);

        let split = adw::NavigationSplitView::new();
        let sidebar_page = adw::NavigationPage::new(&sidebar_scroller, "位置");
        let content_page = adw::NavigationPage::new(&content, "文件");
        split.set_sidebar(Some(&sidebar_page));
        split.set_content(Some(&content_page));
        window.set_content(&split);

        let breadcrumb = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        breadcrumb.set_valign(gtk::Align::Center);
        window.header().set_title_widget(Some(&breadcrumb));

        let back_button = icon_button("go-previous-symbolic", "后退 (Alt+←)");
        let forward_button = icon_button("go-next-symbolic", "前进 (Alt+→)");
        let up_button = icon_button("go-up-symbolic", "上级 (Alt+↑)");
        let refresh_button = icon_button("view-refresh-symbolic", "刷新 (Ctrl+R)");
        let hidden_button = gtk::ToggleButton::builder()
            .icon_name("view-reveal-symbolic")
            .tooltip_text("显示隐藏文件 (Ctrl+H)")
            .build();
        hidden_button.add_css_class("flat");
        let search_button = icon_button("system-search-symbolic", "搜索当前文件夹 (Ctrl+F)");
        let view_button = gtk::ToggleButton::builder()
            .icon_name("view-grid-symbolic")
            .tooltip_text("网格视图")
            .build();
        view_button.add_css_class("flat");
        let menu = gio::Menu::new();
        menu.append(Some("新建文件夹"), Some("win.new-folder"));
        menu.append(Some("粘贴"), Some("win.paste"));
        menu.append(Some("重命名"), Some("win.rename"));
        menu.append(Some("复制"), Some("win.copy"));
        menu.append(Some("剪切"), Some("win.cut"));
        menu.append(Some("移到回收站"), Some("win.trash"));
        menu.append(Some("刷新"), Some("win.refresh"));
        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("菜单")
            .menu_model(&menu)
            .build();
        menu_button.add_css_class("flat");
        window.header().pack_start(&back_button);
        window.header().pack_start(&forward_button);
        window.header().pack_start(&up_button);
        window.header().pack_end(&hidden_button);
        window.header().pack_end(&search_button);
        window.header().pack_end(&view_button);
        window.header().pack_end(&theme_button);
        window.header().pack_end(&refresh_button);
        window.header().pack_end(&menu_button);

        let browser = Rc::new(Self {
            window,
            state: RefCell::new(State {
                current: home_dir(),
                history: Vec::new(),
                index: 0,
                show_hidden: false,
                search_query: String::new(),
            }),
            list,
            selection,
            stack,
            status,
            error_page,
            breadcrumb,
            hidden_button: hidden_button.clone(),
            search_bar: search_bar.clone(),
            search_entry: search_entry.clone(),
            back_button: back_button.clone(),
            forward_button: forward_button.clone(),
            sidebar: sidebar.clone(),
            sidebar_paths: RefCell::new(sidebar_paths),
            directory_signature: RefCell::new(String::new()),
            grid_mode: Cell::new(false),
            clipboard: RefCell::new(Clipboard {
                paths: Vec::new(),
                cut: false,
            }),
        });

        add_columns(&view, Rc::downgrade(&browser));
        connect_actions(&browser);
        connect_buttons(
            &browser,
            &back_button,
            &forward_button,
            &up_button,
            &refresh_button,
        );
        connect_hidden(&browser, &hidden_button);
        connect_search(&browser, &search_button, &search_bar, &search_entry);
        connect_view_mode(&browser, &view_button);
        connect_sidebar(&browser);
        connect_activate(&browser, &view);

        let start = initial
            .filter(|path| path.is_dir())
            .unwrap_or_else(home_dir);
        browser.navigate(start, true);
        let weak = Rc::downgrade(&browser);
        glib::timeout_add_seconds_local(3, move || {
            let Some(browser) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let current = browser.state.borrow().current.clone();
            // Monitor application directories and bundle contents, including same-path
            // icon replacement. Other directories keep their explicit refresh behavior.
            let has_bundles = (0..browser.list.n_items()).any(|i| {
                browser
                    .list
                    .item(i)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .is_some_and(|object| object.borrow::<Entry>().bundle.is_some())
            });
            if current
                .file_name()
                .is_some_and(|name| name == "Applications")
                || has_bundles
            {
                let show_hidden = browser.state.borrow().show_hidden;
                if let Ok(entries) = read_directory(&current, show_hidden) {
                    if directory_signature(&entries) != *browser.directory_signature.borrow() {
                        browser.refresh();
                    }
                }
            }
            glib::ControlFlow::Continue
        });
        browser
    }

    fn navigate(self: &Rc<Self>, path: PathBuf, push_history: bool) {
        if !path.is_dir() {
            tracing::warn!(path = %path.display(), "不是目录");
            return;
        }
        let entries = match read_directory(&path, self.state.borrow().show_hidden) {
            Ok(entries) => entries,
            Err(err) => {
                tracing::warn!(path = %path.display(), error = %err, "读取目录失败");
                self.error_page
                    .set_description(Some(&format!("{}：{}", path.display(), err)));
                self.stack.set_visible_child_name("error");
                self.status.set_label("无法读取目录");
                return;
            }
        };

        {
            let mut state = self.state.borrow_mut();
            if push_history {
                let keep = state.index + 1;
                if keep < state.history.len() {
                    state.history.truncate(keep);
                }
                state.history.push(path.clone());
                state.index = state.history.len() - 1;
            }
            state.current = path.clone();
        }

        *self.directory_signature.borrow_mut() = directory_signature(&entries);
        let selected = self.selected_entry().map(|entry| entry.path);
        let query = self.state.borrow().search_query.to_lowercase();
        let entries: Vec<Entry> = if query.is_empty() {
            entries
        } else {
            entries
                .into_iter()
                .filter(|entry| entry.name.to_lowercase().contains(&query))
                .collect()
        };
        self.list.remove_all();
        for entry in &entries {
            self.list.append(&glib::BoxedAnyObject::new(entry.clone()));
        }
        self.selection.set_selected(
            entries
                .iter()
                .position(|entry| Some(&entry.path) == selected.as_ref())
                .map(|index| index as u32)
                .unwrap_or(u32::MAX),
        );
        self.rebuild_breadcrumb(&path);
        let status_text = if query.is_empty() {
            format!("{} 项", entries.len())
        } else {
            format!(
                "{} 项（搜索：{}）",
                entries.len(),
                self.state.borrow().search_query
            )
        };
        self.status.set_label(&status_text);
        self.stack.set_visible_child_name(if entries.is_empty() {
            "empty"
        } else if self.grid_mode.get() {
            "grid"
        } else {
            "content"
        });
        self.hidden_button
            .set_active(self.state.borrow().show_hidden);
        self.update_history_buttons();
        self.window.set_title("文件");
        tracing::debug!(path = %path.display(), count = entries.len(), "浏览目录");
    }

    fn back(self: &Rc<Self>) {
        let target = {
            let state = self.state.borrow();
            if state.index == 0 {
                return;
            }
            state.history.get(state.index - 1).cloned()
        };
        if let Some(path) = target {
            self.state.borrow_mut().index -= 1;
            self.navigate(path, false);
        }
    }

    fn forward(self: &Rc<Self>) {
        let target = {
            let state = self.state.borrow();
            state.history.get(state.index + 1).cloned()
        };
        if let Some(path) = target {
            self.state.borrow_mut().index += 1;
            self.navigate(path, false);
        }
    }

    fn up(self: &Rc<Self>) {
        let current = self.state.borrow().current.clone();
        if let Some(parent) = current.parent() {
            self.navigate(parent.to_path_buf(), true);
        }
    }

    fn refresh(self: &Rc<Self>) {
        let current = self.state.borrow().current.clone();
        self.navigate(current, false);
    }

    fn toggle_hidden(self: &Rc<Self>) {
        let show_hidden = !self.state.borrow().show_hidden;
        self.state.borrow_mut().show_hidden = show_hidden;
        self.hidden_button.set_active(show_hidden);
        self.refresh();
    }

    fn update_history_buttons(&self) {
        let state = self.state.borrow();
        self.back_button.set_sensitive(state.index > 0);
        self.forward_button
            .set_sensitive(state.index + 1 < state.history.len());
    }

    fn rebuild_breadcrumb(self: &Rc<Self>, path: &Path) {
        while let Some(child) = self.breadcrumb.first_child() {
            self.breadcrumb.remove(&child);
        }
        let home = home_dir();
        let mut current;

        if path.starts_with(&home) {
            let home_button = breadcrumb_button("主目录");
            let weak = Rc::downgrade(self);
            let target = home.clone();
            home_button.connect_clicked(move |_| {
                if let Some(browser) = weak.upgrade() {
                    browser.navigate(target.clone(), true);
                }
            });
            self.breadcrumb.append(&home_button);
            current = home.clone();
        } else {
            let root_button = breadcrumb_button("/");
            let weak = Rc::downgrade(self);
            root_button.connect_clicked(move |_| {
                if let Some(browser) = weak.upgrade() {
                    browser.navigate(PathBuf::from("/"), true);
                }
            });
            self.breadcrumb.append(&root_button);
            current = PathBuf::from("/");
        }

        if path == current {
            return;
        }
        let relative = path.strip_prefix(&current).unwrap_or(path);
        for component in relative.components() {
            let part = component.as_os_str().to_string_lossy().into_owned();
            if part.is_empty() {
                continue;
            }
            current.push(&part);
            let sep = gtk::Label::new(Some("›"));
            sep.add_css_class("dim-label");
            self.breadcrumb.append(&sep);
            let button = breadcrumb_button(&part);
            let weak = Rc::downgrade(self);
            let target = current.clone();
            button.connect_clicked(move |_| {
                if let Some(browser) = weak.upgrade() {
                    browser.navigate(target.clone(), true);
                }
            });
            self.breadcrumb.append(&button);
        }
    }

    fn activate(self: &Rc<Self>, position: u32) {
        let Some(object) = self.list.item(position) else {
            return;
        };
        let Some(object) = object.downcast::<glib::BoxedAnyObject>().ok() else {
            return;
        };
        let entry = object.borrow::<Entry>().clone();
        self.open_entry(&entry);
    }

    fn open_entry(self: &Rc<Self>, entry: &Entry) {
        if entry.bundle.is_some() {
            self.open_bundle(entry);
        } else if entry.is_dir {
            self.navigate(entry.path.clone(), true);
        } else {
            self.open_file(entry.path.clone());
        }
    }

    fn open_bundle(self: &Rc<Self>, entry: &Entry) {
        let Some(bundle) = &entry.bundle else {
            return;
        };
        let Some(canonical) = bundle.canonical_id() else {
            self.show_error(&format!(
                "{} 不是有效的应用包（Info.toml 或 exec 缺失）",
                entry.name
            ));
            return;
        };
        if let Err(err) = yimi_desktop_index::launch(&canonical) {
            self.show_error(&format!("无法启动 {}：{err}", entry.name));
        }
    }

    fn show_error(&self, message: &str) {
        self.status.set_label(&format!("错误：{message}"));
        tracing::warn!(message, "文件管理器操作失败");
    }

    fn show_context_menu(self: &Rc<Self>, anchor: &gtk::Widget, entry: Entry) {
        let popover = gtk::Popover::new();
        popover.set_parent(anchor);
        popover.set_has_arrow(false);

        let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu.set_margin_top(4);
        menu.set_margin_bottom(4);
        menu.set_margin_start(4);
        menu.set_margin_end(4);

        let weak = Rc::downgrade(self);
        let open_entry = entry.clone();
        let open = gtk::Button::with_label("打开");
        open.set_has_frame(false);
        open.add_css_class("flat");
        let popover_weak = popover.downgrade();
        open.connect_clicked(move |_| {
            if let Some(popover) = popover_weak.upgrade() {
                popover.popdown();
            }
            if let Some(browser) = weak.upgrade() {
                browser.open_entry(&open_entry);
            }
        });
        menu.append(&open);

        if entry.bundle.is_some() {
            let weak = Rc::downgrade(self);
            let target = entry.path.clone();
            let view = gtk::Button::with_label("查看目录");
            view.set_has_frame(false);
            view.add_css_class("flat");
            let popover_weak = popover.downgrade();
            view.connect_clicked(move |_| {
                if let Some(popover) = popover_weak.upgrade() {
                    popover.popdown();
                }
                if let Some(browser) = weak.upgrade() {
                    browser.navigate(target.clone(), true);
                }
            });
            menu.append(&view);
        }

        menu.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let weak = Rc::downgrade(self);
        let rename_entry = entry.clone();
        let rename = gtk::Button::with_label("重命名");
        rename.set_has_frame(false);
        rename.add_css_class("flat");
        let popover_weak = popover.downgrade();
        rename.connect_clicked(move |_| {
            if let Some(popover) = popover_weak.upgrade() {
                popover.popdown();
            }
            if let Some(browser) = weak.upgrade() {
                browser.rename_entry(&rename_entry);
            }
        });
        menu.append(&rename);

        let weak = Rc::downgrade(self);
        let copy_entry = entry.clone();
        let copy = gtk::Button::with_label("复制");
        copy.set_has_frame(false);
        copy.add_css_class("flat");
        let popover_weak = popover.downgrade();
        copy.connect_clicked(move |_| {
            if let Some(popover) = popover_weak.upgrade() {
                popover.popdown();
            }
            if let Some(browser) = weak.upgrade() {
                browser.copy_entry(&copy_entry);
            }
        });
        menu.append(&copy);

        let weak = Rc::downgrade(self);
        let cut_entry = entry.clone();
        let cut = gtk::Button::with_label("剪切");
        cut.set_has_frame(false);
        cut.add_css_class("flat");
        let popover_weak = popover.downgrade();
        cut.connect_clicked(move |_| {
            if let Some(popover) = popover_weak.upgrade() {
                popover.popdown();
            }
            if let Some(browser) = weak.upgrade() {
                browser.cut_entry(&cut_entry);
            }
        });
        menu.append(&cut);

        let weak = Rc::downgrade(self);
        let trash_entry = entry.clone();
        let trash = gtk::Button::with_label("移到回收站");
        trash.set_has_frame(false);
        trash.add_css_class("flat");
        let popover_weak = popover.downgrade();
        trash.connect_clicked(move |_| {
            if let Some(popover) = popover_weak.upgrade() {
                popover.popdown();
            }
            if let Some(browser) = weak.upgrade() {
                browser.trash_entry(&trash_entry);
            }
        });
        menu.append(&trash);

        popover.set_child(Some(&menu));
        popover.connect_closed(|popover| popover.unparent());
        popover.popup();
    }

    fn selected_entry(&self) -> Option<Entry> {
        let position = self.selection.selected();
        if position == u32::MAX {
            return None;
        }
        let object = self.list.item(position)?;
        let object = object.downcast::<glib::BoxedAnyObject>().ok()?;
        let entry = object.borrow::<Entry>().clone();
        Some(entry)
    }

    fn prompt_text(
        self: &Rc<Self>,
        heading: &str,
        initial: &str,
        on_ok: impl Fn(String) + 'static,
    ) {
        let dialog = adw::AlertDialog::new(Some(heading), None);
        let entry = gtk::Entry::new();
        entry.set_text(initial);
        entry.set_activates_default(true);
        entry.select_region(0, -1);
        dialog.set_extra_child(Some(&entry));
        dialog.add_response("cancel", "取消");
        dialog.add_response("ok", "确定");
        dialog.set_default_response(Some("ok"));
        dialog.set_close_response("cancel");
        let on_ok = Rc::new(on_ok);
        let entry_for_response = entry.clone();
        dialog.connect_response(None, move |dialog, response| {
            if response == "ok" {
                on_ok(entry_for_response.text().to_string());
            }
            dialog.close();
        });
        dialog.present(Some(self.window.window()));
        entry.grab_focus();
    }

    fn new_folder(self: &Rc<Self>) {
        let current = self.state.borrow().current.clone();
        let weak = Rc::downgrade(self);
        self.prompt_text("新建文件夹", "新建文件夹", move |name| {
            let Some(browser) = weak.upgrade() else {
                return;
            };
            if let Err(err) = operations::validate_name(&name) {
                browser.show_error(&err);
                return;
            }
            let target = current.join(&name);
            if target.exists() {
                browser.show_error(&format!("{} 已存在", target.display()));
                return;
            }
            match std::fs::create_dir(&target) {
                Ok(()) => browser.refresh(),
                Err(err) => browser.show_error(&format!("{}: {err}", target.display())),
            }
        });
    }

    fn rename_entry(self: &Rc<Self>, entry: &Entry) {
        let Some(name) = entry
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            return;
        };
        let source = entry.path.clone();
        let weak = Rc::downgrade(self);
        self.prompt_text("重命名", &name, move |new_name| {
            let Some(browser) = weak.upgrade() else {
                return;
            };
            if let Err(err) = operations::validate_name(&new_name) {
                browser.show_error(&err);
                return;
            }
            let target = source
                .parent()
                .unwrap_or_else(|| Path::new("/"))
                .join(&new_name);
            if target == source {
                return;
            }
            if target.exists() {
                browser.show_error(&format!("{} 已存在", target.display()));
                return;
            }
            match std::fs::rename(&source, &target) {
                Ok(()) => browser.refresh(),
                Err(err) => browser.show_error(&format!("{}: {err}", source.display())),
            }
        });
    }

    fn copy_entry(self: &Rc<Self>, entry: &Entry) {
        *self.clipboard.borrow_mut() = Clipboard {
            paths: vec![entry.path.clone()],
            cut: false,
        };
        self.status.set_label("已复制 1 项");
    }

    fn cut_entry(self: &Rc<Self>, entry: &Entry) {
        *self.clipboard.borrow_mut() = Clipboard {
            paths: vec![entry.path.clone()],
            cut: true,
        };
        self.status.set_label("已剪切 1 项");
    }

    fn paste(self: &Rc<Self>) {
        let clipboard = self.clipboard.borrow().clone();
        if clipboard.paths.is_empty() {
            self.status.set_label("剪贴板为空");
            return;
        }
        let current = self.state.borrow().current.clone();
        let conflict = clipboard.paths.iter().any(|path| {
            let destination = current.join(path.file_name().unwrap_or_default());
            destination != *path && destination.exists()
        });
        if conflict {
            let weak = Rc::downgrade(self);
            let paths = clipboard.paths.clone();
            let cut = clipboard.cut;
            self.ask_conflict(paths.len(), move |choice| {
                if let Some(browser) = weak.upgrade() {
                    browser.paste_with_choice(paths, cut, choice);
                }
            });
        } else {
            self.paste_with_choice(clipboard.paths, clipboard.cut, ConflictChoice::KeepBoth);
        }
    }

    fn paste_with_choice(self: &Rc<Self>, paths: Vec<PathBuf>, cut: bool, choice: ConflictChoice) {
        if choice == ConflictChoice::Cancel {
            return;
        }
        let current = self.state.borrow().current.clone();
        let jobs: Vec<(PathBuf, PathBuf)> = paths
            .into_iter()
            .filter_map(|source| {
                let destination = current.join(source.file_name()?);
                if cut && source == destination {
                    return None;
                }
                if !cut && source == destination {
                    return Some((source.clone(), operations::unique_destination(&destination)));
                }
                let destination = if choice == ConflictChoice::KeepBoth {
                    operations::unique_destination(&destination)
                } else {
                    destination
                };
                Some((source, destination))
            })
            .collect();
        if cut {
            self.clipboard.borrow_mut().paths.clear();
        }
        let replace = choice == ConflictChoice::Replace;
        self.run_operation("正在粘贴…", move || {
            for (source, destination) in jobs {
                if replace && destination.exists() {
                    operations::remove_path(&destination)?;
                }
                if cut {
                    operations::move_path(&source, &destination)?;
                } else {
                    operations::copy_path(&source, &destination)?;
                }
            }
            Ok(())
        });
    }

    fn ask_conflict(&self, count: usize, on_choice: impl FnOnce(ConflictChoice) + 'static) {
        let dialog = adw::AlertDialog::new(
            Some("目标已存在"),
            Some(&format!("{count} 个项目在目标目录中已存在，如何处理？")),
        );
        dialog.add_response("cancel", "取消");
        dialog.add_response("keep", "保留两者");
        dialog.add_response("replace", "替换");
        dialog.set_default_response(Some("keep"));
        dialog.set_close_response("cancel");
        let choice = Rc::new(RefCell::new(Some(on_choice)));
        dialog.connect_response(None, move |dialog, response| {
            let selected = match response {
                "replace" => ConflictChoice::Replace,
                "keep" => ConflictChoice::KeepBoth,
                _ => ConflictChoice::Cancel,
            };
            if let Some(callback) = choice.borrow_mut().take() {
                callback(selected);
            }
            dialog.close();
        });
        dialog.present(Some(self.window.window()));
    }

    fn trash_entry(self: &Rc<Self>, entry: &Entry) {
        let path = entry.path.clone();
        let weak = Rc::downgrade(self);
        ui::confirm(
            self.window.window(),
            "移到回收站？",
            &format!("{} 将被移到回收站。", entry.name),
            "移到回收站",
            move || {
                let Some(browser) = weak.upgrade() else {
                    return;
                };
                let target = path.clone();
                browser.run_operation("正在移到回收站…", move || {
                    operations::trash_path(&target)
                });
            },
        );
    }

    fn run_operation(
        self: &Rc<Self>,
        label: &str,
        operation: impl FnOnce() -> std::result::Result<(), String> + Send + 'static,
    ) {
        self.status.set_label(label);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(operation());
        });
        let weak = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(80), move || {
            match receiver.try_recv() {
                Ok(Ok(())) => {
                    if let Some(browser) = weak.upgrade() {
                        browser.refresh();
                        browser.status.set_label("完成");
                    }
                    glib::ControlFlow::Break
                }
                Ok(Err(err)) => {
                    if let Some(browser) = weak.upgrade() {
                        browser.refresh();
                        browser.show_error(&err);
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }

    fn open_file(self: &Rc<Self>, path: PathBuf) {
        let executable = std::fs::metadata(&path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
        if executable {
            let weak = Rc::downgrade(self);
            let target = path.clone();
            ui::confirm(
                self.window.window(),
                "运行可执行文件？",
                &format!("{} 可能会执行代码。", path.display()),
                "运行",
                move || {
                    if weak.upgrade().is_some() {
                        launch_default(&target);
                    }
                },
            );
        } else {
            launch_default(&path);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConflictChoice {
    Replace,
    KeepBoth,
    Cancel,
}

fn launch_default(path: &Path) {
    let file = gio::File::for_path(path);
    if let Err(err) =
        gio::AppInfo::launch_default_for_uri(&file.uri(), None::<&gio::AppLaunchContext>)
    {
        tracing::warn!(path = %path.display(), error = %err, "打开文件失败");
    }
}

fn connect_actions(browser: &Rc<Browser>) {
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "search",
        Some("<primary>f"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.search_bar.set_search_mode(true);
                browser.search_entry.grab_focus();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "go-back",
        Some("<alt>Left"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.back();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "go-forward",
        Some("<alt>Right"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.forward();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "go-up",
        Some("<alt>Up"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.up();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "home",
        Some("<alt>Home"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.navigate(home_dir(), true);
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "refresh",
        Some("<primary>r"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.refresh();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "toggle-hidden",
        Some("<primary>h"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.toggle_hidden();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "new-folder",
        Some("<primary><shift>n"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.new_folder();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(browser.window.window(), "rename", Some("F2"), move || {
        if let Some(browser) = weak.upgrade() {
            if let Some(entry) = browser.selected_entry() {
                browser.rename_entry(&entry);
            }
        }
    });
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "copy",
        Some("<primary>c"),
        move || {
            if let Some(browser) = weak.upgrade() {
                if let Some(entry) = browser.selected_entry() {
                    browser.copy_entry(&entry);
                }
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "cut",
        Some("<primary>x"),
        move || {
            if let Some(browser) = weak.upgrade() {
                if let Some(entry) = browser.selected_entry() {
                    browser.cut_entry(&entry);
                }
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "paste",
        Some("<primary>v"),
        move || {
            if let Some(browser) = weak.upgrade() {
                browser.paste();
            }
        },
    );
    let weak = Rc::downgrade(browser);
    ui::add_window_action(
        browser.window.window(),
        "trash",
        Some("Delete"),
        move || {
            if let Some(browser) = weak.upgrade() {
                if let Some(entry) = browser.selected_entry() {
                    browser.trash_entry(&entry);
                }
            }
        },
    );
}

fn connect_search(
    browser: &Rc<Browser>,
    button: &gtk::Button,
    search_bar: &gtk::SearchBar,
    search_entry: &gtk::SearchEntry,
) {
    let weak = Rc::downgrade(browser);
    button.connect_clicked({
        let search_bar = search_bar.clone();
        let search_entry = search_entry.clone();
        move |_| {
            search_bar.set_search_mode(true);
            search_entry.grab_focus();
        }
    });
    let weak_changed = weak.clone();
    search_entry.connect_search_changed(move |entry| {
        if let Some(browser) = weak_changed.upgrade() {
            browser.state.borrow_mut().search_query = entry.text().to_string();
            let current = browser.state.borrow().current.clone();
            browser.navigate(current, false);
        }
    });
    let weak_close = weak;
    search_bar.connect_search_mode_enabled_notify(move |bar| {
        if !bar.is_search_mode() {
            if let Some(browser) = weak_close.upgrade() {
                browser.state.borrow_mut().search_query.clear();
                browser.search_entry.set_text("");
                let current = browser.state.borrow().current.clone();
                browser.navigate(current, false);
            }
        }
    });
}

fn connect_view_mode(browser: &Rc<Browser>, button: &gtk::ToggleButton) {
    let weak = Rc::downgrade(browser);
    button.connect_toggled(move |button| {
        if let Some(browser) = weak.upgrade() {
            browser.grid_mode.set(button.is_active());
            if matches!(
                browser.stack.visible_child_name().as_deref(),
                Some("content" | "grid")
            ) {
                browser.stack.set_visible_child_name(if button.is_active() {
                    "grid"
                } else {
                    "content"
                });
            }
        }
    });
}

fn connect_buttons(
    browser: &Rc<Browser>,
    back: &gtk::Button,
    forward: &gtk::Button,
    up: &gtk::Button,
    refresh: &gtk::Button,
) {
    for (button, action) in [
        (back.clone(), Action::Back),
        (forward.clone(), Action::Forward),
        (up.clone(), Action::Up),
        (refresh.clone(), Action::Refresh),
    ] {
        let weak = Rc::downgrade(browser);
        button.connect_clicked(move |_| {
            let Some(browser) = weak.upgrade() else {
                return;
            };
            match action {
                Action::Back => browser.back(),
                Action::Forward => browser.forward(),
                Action::Up => browser.up(),
                Action::Refresh => browser.refresh(),
            }
        });
    }
}

#[derive(Clone, Copy)]
enum Action {
    Back,
    Forward,
    Up,
    Refresh,
}

fn connect_hidden(browser: &Rc<Browser>, button: &gtk::ToggleButton) {
    let weak = Rc::downgrade(browser);
    button.connect_toggled(move |button| {
        let Some(browser) = weak.upgrade() else {
            return;
        };
        if button.is_active() == browser.state.borrow().show_hidden {
            return;
        }
        browser.toggle_hidden();
    });
}

fn connect_sidebar(browser: &Rc<Browser>) {
    let weak = Rc::downgrade(browser);
    browser.sidebar.connect_row_activated(move |_, row| {
        let Some(browser) = weak.upgrade() else {
            return;
        };
        let path = browser
            .sidebar_paths
            .borrow()
            .get(row.index() as usize)
            .cloned();
        if let Some(path) = path {
            browser.navigate(path, true);
        }
    });
}

fn connect_activate(browser: &Rc<Browser>, view: &gtk::ColumnView) {
    let weak = Rc::downgrade(browser);
    view.connect_activate(move |_, position| {
        if let Some(browser) = weak.upgrade() {
            browser.activate(position);
        }
    });
}

fn build_sidebar() -> (gtk::ListBox, Vec<PathBuf>) {
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    list.set_selection_mode(gtk::SelectionMode::None);

    let mut rows = Vec::new();
    let home = home_dir();
    append_sidebar_row(
        &list,
        &mut rows,
        "user-home-symbolic",
        "主目录",
        home.clone(),
    );

    // 用户级应用目录固定显示，与下载/文档等 XDG 目录同级。
    let applications = home.join("Applications");
    if applications.is_dir() || std::fs::create_dir_all(&applications).is_ok() {
        append_sidebar_row(
            &list,
            &mut rows,
            "folder-symbolic",
            "应用程序",
            applications,
        );
    }

    let special = [
        (glib::UserDirectory::Desktop, "桌面", "folder-symbolic"),
        (
            glib::UserDirectory::Documents,
            "文档",
            "folder-documents-symbolic",
        ),
        (
            glib::UserDirectory::Downloads,
            "下载",
            "folder-download-symbolic",
        ),
        (
            glib::UserDirectory::Pictures,
            "图片",
            "folder-pictures-symbolic",
        ),
        (glib::UserDirectory::Music, "音乐", "folder-music-symbolic"),
        (
            glib::UserDirectory::Videos,
            "视频",
            "folder-videos-symbolic",
        ),
    ];
    for (directory, label, icon) in special {
        if let Some(path) = glib::user_special_dir(directory) {
            if path.is_dir() && !rows.contains(&path) {
                append_sidebar_row(&list, &mut rows, icon, label, path);
            }
        }
    }
    (list, rows)
}

fn append_sidebar_row(
    list: &gtk::ListBox,
    rows: &mut Vec<PathBuf>,
    icon: &str,
    label: &str,
    path: PathBuf,
) {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(true);
    row.set_tooltip_text(Some(&path.to_string_lossy()));
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.set_margin_top(5);
    content.set_margin_bottom(5);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(16);
    let text = gtk::Label::new(Some(label));
    text.set_xalign(0.0);
    content.append(&image);
    content.append(&text);
    row.set_child(Some(&content));
    list.append(&row);
    rows.push(path);
}

fn add_columns(view: &gtk::ColumnView, browser: Weak<Browser>) {
    let name_factory = gtk::SignalListItemFactory::new();
    let setup_browser = browser.clone();
    name_factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let image = gtk::Image::new();
        image.set_pixel_size(16);
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&image);
        row.append(&label);

        let gesture = gtk::GestureClick::new();
        gesture.set_button(3);
        let gesture_row = row.clone();
        let gesture_browser = setup_browser.clone();
        gesture.connect_pressed(move |gesture, _, _, _| {
            let Some(browser) = gesture_browser.upgrade() else {
                return;
            };
            // The bind callback stores the current Entry on the row widget;
            // rows are recycled by the column view.
            let entry = unsafe {
                gesture_row
                    .data::<Entry>("yimi-files-entry")
                    .map(|entry| entry.as_ref().clone())
            };
            let Some(entry) = entry else {
                return;
            };
            browser.show_context_menu(gesture_row.upcast_ref(), entry);
            gesture.set_state(gtk::EventSequenceState::Claimed);
        });
        row.add_controller(gesture);

        item.set_child(Some(&row));
    });
    name_factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(object) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
            return;
        };
        let entry = object.borrow::<Entry>();
        let Some(row) = item.child().and_downcast::<gtk::Box>() else {
            return;
        };
        if let Some(image) = row.first_child().and_downcast::<gtk::Image>() {
            let icon = entry
                .bundle
                .as_ref()
                .and_then(|bundle| bundle.icon.as_ref())
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| entry.icon.clone());
            yimi_desktop_index::icon::set_image(&image, &icon, 16);
        }
        if let Some(label) = row.last_child().and_downcast::<gtk::Label>() {
            label.set_label(&entry.name);
            label.set_tooltip_text(Some(&entry.path.to_string_lossy()));
        }
        unsafe {
            row.set_data("yimi-files-entry", entry.clone());
        }
    });
    let name_column = gtk::ColumnViewColumn::new(Some("名称"), Some(name_factory));
    name_column.set_expand(true);
    name_column.set_resizable(true);
    view.append_column(&name_column);

    view.append_column(&text_column("大小", 100, |entry| {
        format_size(entry.size, entry.is_dir)
    }));
    view.append_column(&text_column("类型", 120, |entry| {
        entry.kind_label.clone()
    }));
    view.append_column(&text_column("修改时间", 150, |entry| {
        format_time(entry.modified)
    }));
}

fn grid_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
        box_.set_margin_top(14);
        box_.set_margin_bottom(14);
        box_.set_margin_start(8);
        box_.set_margin_end(8);
        box_.set_size_request(110, 110);
        let image = gtk::Image::new();
        image.set_pixel_size(48);
        image.set_halign(gtk::Align::Center);
        let label = gtk::Label::new(None);
        label.set_halign(gtk::Align::Center);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_max_width_chars(14);
        box_.append(&image);
        box_.append(&label);
        item.set_child(Some(&box_));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(object) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
            return;
        };
        let entry = object.borrow::<Entry>();
        let Some(box_) = item.child().and_downcast::<gtk::Box>() else {
            return;
        };
        if let Some(image) = box_.first_child().and_downcast::<gtk::Image>() {
            let icon = entry
                .bundle
                .as_ref()
                .and_then(|bundle| bundle.icon.as_ref())
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| entry.icon.clone());
            yimi_desktop_index::icon::set_image(&image, &icon, 48);
        }
        if let Some(label) = box_.last_child().and_downcast::<gtk::Label>() {
            label.set_label(&entry.name);
            label.set_tooltip_text(Some(&entry.path.to_string_lossy()));
        }
    });
    factory
}

fn text_column(
    title: &str,
    width: i32,
    value: impl Fn(&Entry) -> String + 'static,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        item.set_child(Some(&label));
    });
    let value = Rc::new(value);
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(object) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
            return;
        };
        let entry = object.borrow::<Entry>();
        if let Some(label) = item.child().and_downcast::<gtk::Label>() {
            label.set_label(&value(&entry));
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_fixed_width(width);
    column.set_resizable(true);
    column
}

fn format_time(seconds: Option<i64>) -> String {
    seconds
        .and_then(|seconds| glib::DateTime::from_unix_local(seconds).ok())
        .and_then(|time| time.format("%Y-%m-%d %H:%M").ok())
        .map(|text| text.to_string())
        .unwrap_or_else(|| "—".to_string())
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .build();
    button.add_css_class("flat");
    button
}

fn breadcrumb_button(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_has_frame(false);
    button.add_css_class("flat");
    button
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn directory_signature(entries: &[Entry]) -> String {
    let mut signature = format!("{entries:?}");
    for entry in entries {
        if let Some(icon) = entry
            .bundle
            .as_ref()
            .and_then(|bundle| bundle.icon.as_ref())
        {
            signature.push_str(&format!(
                "{:?}",
                yimi_desktop_index::icon_version(&icon.to_string_lossy())
            ));
        }
    }
    signature
}

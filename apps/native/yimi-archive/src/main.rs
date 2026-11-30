//! Yimi Archive：用 libarchive 后端浏览/解压归档（GTK4）。
//!
//! M0 只做打开、列表、安全解压；创建/密码/编码/进度取消见
//! `docs/apps/archive.md` 的后续里程碑。

mod cli;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use yimi_appkit::adw;
use yimi_appkit::adw::{gio, glib, gtk};
use yimi_appkit::prelude::*;
use yimi_appkit::{YimiApp, YimiWindow};
use yimi_archive_core::{Archive, Entry, EntryKind, ExtractOptions};

struct ArchiveApp {
    window: YimiWindow,
    list: gio::ListStore,
    stack: gtk::Stack,
    status: gtk::Label,
    archive: RefCell<Option<Archive>>,
    extract_button: gtk::Button,
}

impl ArchiveApp {
    fn build(app: &YimiApp, initial: Option<PathBuf>) -> Rc<Self> {
        let window = YimiWindow::new(app, "归档");
        window.set_default_size(920, 640);
        window.window().add_css_class("yimi-archive");

        let open_button = header_button("打开归档", "document-open-symbolic");
        let extract_button = header_button("解压全部", "document-save-symbolic");
        extract_button.set_sensitive(false);
        window.header().pack_start(&open_button);
        window.header().pack_start(&extract_button);

        let list = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(list.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let view = gtk::ColumnView::new(Some(selection));
        view.set_show_row_separators(true);
        add_columns(&view);
        let list_scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&view)
            .build();

        let empty = adw::StatusPage::builder()
            .title("没有打开归档")
            .description("点击“打开归档”，或运行 archive FILE。")
            .icon_name("package-x-generic-symbolic")
            .build();
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_vexpand(true);
        stack.add_named(&list_scroller, Some("content"));
        stack.add_named(&empty, Some("empty"));
        stack.set_visible_child_name("empty");

        let status = gtk::Label::new(Some("支持 zip、tar、tar.gz、tar.xz、7z"));
        status.set_xalign(0.0);
        status.set_margin_start(10);
        status.set_margin_end(10);
        status.set_margin_top(5);
        status.set_margin_bottom(5);
        status.add_css_class("dim-label");

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&stack);
        content.append(&status);
        window.set_content(&content);

        let this = Rc::new(Self {
            window,
            list,
            stack,
            status,
            archive: RefCell::new(None),
            extract_button: extract_button.clone(),
        });

        let weak = Rc::downgrade(&this);
        open_button.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.choose_archive();
            }
        });
        let weak = Rc::downgrade(&this);
        extract_button.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.choose_extract_dir();
            }
        });

        if let Some(path) = initial {
            this.open_archive(path);
        }
        this
    }

    fn set_status(&self, text: &str) {
        self.status.set_label(text);
    }

    fn choose_archive(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder().title("打开归档").build();
        let weak = Rc::downgrade(self);
        dialog.open(
            Some(self.window.window()),
            None::<&gio::Cancellable>,
            move |result| {
                let Some(path) = result.ok().and_then(|file| file.path()) else {
                    return;
                };
                if let Some(app) = weak.upgrade() {
                    app.open_archive(path);
                }
            },
        );
    }

    fn open_archive(self: &Rc<Self>, path: PathBuf) {
        let archive = match Archive::open(&path) {
            Ok(archive) => archive,
            Err(err) => {
                self.set_status(&format!("无法打开 {}：{err}", path.display()));
                return;
            }
        };
        let entries = match archive.entries() {
            Ok(entries) => entries,
            Err(err) => {
                self.set_status(&format!("无法读取归档：{err}"));
                return;
            }
        };
        self.list.remove_all();
        for entry in &entries {
            self.list.append(&glib::BoxedAnyObject::new(entry.clone()));
        }
        *self.archive.borrow_mut() = Some(archive);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "归档".to_string());
        self.window.set_title(&format!("归档 — {name}"));
        self.set_status(&format!("{} 个条目 · {}", entries.len(), path.display()));
        self.stack.set_visible_child_name("content");
        self.extract_button.set_sensitive(true);
    }

    fn choose_extract_dir(self: &Rc<Self>) {
        let Some(archive) = self.archive.borrow().clone() else {
            return;
        };
        let dialog = gtk::FileDialog::builder().title("选择解压目录").build();
        let weak = Rc::downgrade(self);
        dialog.select_folder(
            Some(self.window.window()),
            None::<&gio::Cancellable>,
            move |result| {
                let Some(directory) = result.ok().and_then(|file| file.path()) else {
                    return;
                };
                if let Some(app) = weak.upgrade() {
                    app.extract(archive.clone(), directory);
                }
            },
        );
    }

    fn extract(self: &Rc<Self>, archive: Archive, directory: PathBuf) {
        self.extract_button.set_sensitive(false);
        self.set_status("正在解压…");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let options = ExtractOptions::default();
            let result = archive
                .extract(&directory, &options)
                .map_err(|err| format!("{err}"));
            let _ = sender.send(result);
        });
        let weak = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(100), move || {
            match receiver.try_recv() {
                Ok(Ok(report)) => {
                    if let Some(app) = weak.upgrade() {
                        app.extract_button.set_sensitive(true);
                        app.set_status(&format!(
                            "已解压 {} 个条目，{} 字节（跳过 {}）",
                            report.entries, report.bytes, report.skipped
                        ));
                    }
                    glib::ControlFlow::Break
                }
                Ok(Err(err)) => {
                    if let Some(app) = weak.upgrade() {
                        app.extract_button.set_sensitive(true);
                        app.set_status(&format!("解压失败：{err}"));
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }
}

fn header_button(label: &str, icon: &str) -> gtk::Button {
    let button = gtk::Button::new();
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&gtk::Label::new(Some(label)));
    button.set_child(Some(&content));
    button
}

fn add_columns(view: &gtk::ColumnView) {
    let name_factory = gtk::SignalListItemFactory::new();
    name_factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let image = gtk::Image::from_icon_name("package-x-generic-symbolic");
        image.set_pixel_size(16);
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&image);
        row.append(&label);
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
        if let Some(row) = item.child().and_downcast::<gtk::Box>() {
            if let Some(label) = row.last_child().and_downcast::<gtk::Label>() {
                label.set_label(&entry.path.to_string_lossy());
                label.set_tooltip_text(Some(&entry.path.to_string_lossy()));
            }
        }
    });
    let name_column = gtk::ColumnViewColumn::new(Some("名称"), Some(name_factory));
    name_column.set_expand(true);
    name_column.set_resizable(true);
    view.append_column(&name_column);

    view.append_column(&text_column("大小", 120, |entry| format_size(entry.size)));
    view.append_column(&text_column("类型", 110, |entry| {
        match entry.kind {
            EntryKind::File => "文件",
            EntryKind::Directory => "文件夹",
            EntryKind::Symlink => "符号链接",
            EntryKind::Other => "其他",
        }
        .to_string()
    }));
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

fn format_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cli::run(&args) {
        return if code == 0 {
            glib::ExitCode::SUCCESS
        } else {
            glib::ExitCode::FAILURE
        };
    }
    let initial = args
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with('-'))
        .map(PathBuf::from);
    let gtk_args = vec![args[0].clone()];
    YimiApp::new("archive", "归档")
        .version(env!("CARGO_PKG_VERSION"))
        .run_with_gtk_args(&gtk_args, move |app| {
            let archive = ArchiveApp::build(app, initial.clone());
            archive.window.present();
            std::mem::forget(archive);
        })
}

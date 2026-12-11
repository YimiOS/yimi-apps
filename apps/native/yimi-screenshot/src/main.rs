//! Yimi Screenshot：调用 Yimi/niri/grim 捕获，然后在 GTK4 里预览、保存、复制。
//!
//! M0 只做捕获闭环；编辑器的裁剪/箭头/文字和设置/历史见
//! `docs/apps/screenshot.md` 的 M1/M2。

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use yimi_appkit::adw::{glib, gtk};
use yimi_appkit::prelude::*;
use yimi_appkit::{YimiApp, YimiWindow};
use yimi_capture::{CaptureMode, CaptureRequest};

struct ScreenshotApp {
    window: YimiWindow,
    stack: gtk::Stack,
    picture: gtk::Picture,
    status: gtk::Label,
    editor_status: gtk::Label,
    capture_buttons: Vec<gtk::Button>,
    pointer: gtk::CheckButton,
    supported: Vec<bool>,
    current: RefCell<Option<PathBuf>>,
    busy: Cell<bool>,
}

impl ScreenshotApp {
    fn build(app: &YimiApp) -> Rc<Self> {
        let window = YimiWindow::new(app, "截图");
        window.set_default_size(520, 300);

        let status = gtk::Label::new(Some("选择截图方式"));
        status.set_xalign(0.0);
        status.set_wrap(true);
        status.add_css_class("dim-label");

        let capture_page = gtk::Box::new(gtk::Orientation::Vertical, 14);
        capture_page.set_margin_top(24);
        capture_page.set_margin_bottom(24);
        capture_page.set_margin_start(24);
        capture_page.set_margin_end(24);

        let title = gtk::Label::new(Some("截取屏幕"));
        title.add_css_class("title-2");
        title.set_xalign(0.0);
        let backend = yimi_capture::probe();
        let hint_text = match &backend {
            Ok(backend) if backend.name() == "Yimi Compositor" => {
                "区域截图时拖动选择范围，按 Esc 取消；屏幕截图直接捕获当前显示器。"
            }
            Ok(_) => "选择截图方式；完成后可预览、保存或复制图片。",
            Err(_) => "未找到可用的截图后端，请检查当前桌面会话。",
        };
        let hint = gtk::Label::new(Some(hint_text));
        hint.set_xalign(0.0);
        hint.set_wrap(true);
        hint.add_css_class("dim-label");
        capture_page.append(&title);
        capture_page.append(&hint);

        let modes = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        modes.set_homogeneous(true);
        let mut capture_buttons = Vec::new();
        for (label, icon, mode) in [
            ("区域", "edit-select-all-symbolic", CaptureMode::Region),
            (
                "窗口",
                "window-new-symbolic",
                CaptureMode::Window { id: None },
            ),
            ("屏幕", "video-display-symbolic", CaptureMode::Screen),
        ] {
            let button = gtk::Button::new();
            button.set_height_request(72);
            let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
            content.set_halign(gtk::Align::Center);
            content.set_valign(gtk::Align::Center);
            let image = gtk::Image::from_icon_name(icon);
            image.set_pixel_size(24);
            let text = gtk::Label::new(Some(label));
            content.append(&image);
            content.append(&text);
            button.set_child(Some(&content));
            button.set_tooltip_text(Some(match mode {
                CaptureMode::Region => "选择屏幕区域",
                CaptureMode::Window { .. } => "截取当前窗口",
                CaptureMode::Screen => "截取当前屏幕",
            }));
            let supported = backend.as_ref().is_ok_and(|backend| backend.supports(mode));
            button.set_sensitive(supported);
            if !supported {
                button.set_tooltip_text(Some("当前截图后端暂不支持此模式"));
            }
            modes.append(&button);
            capture_buttons.push((button, mode));
        }
        capture_page.append(&modes);

        let pointer = gtk::CheckButton::with_label("包含鼠标指针");
        pointer.set_active(false);
        capture_page.append(&pointer);
        capture_page.append(&status);

        let editor_status = gtk::Label::new(Some(""));
        editor_status.set_xalign(0.0);
        editor_status.set_ellipsize(gtk::pango::EllipsizeMode::End);
        editor_status.set_hexpand(true);
        editor_status.add_css_class("dim-label");
        let save = gtk::Button::with_label("保存");
        let copy = gtk::Button::with_label("复制");
        let again = gtk::Button::with_label("重新截图");
        let editor_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        editor_bar.set_margin_top(10);
        editor_bar.set_margin_bottom(10);
        editor_bar.set_margin_start(10);
        editor_bar.set_margin_end(10);
        editor_bar.append(&save);
        editor_bar.append(&copy);
        editor_bar.append(&again);
        editor_bar.append(&editor_status);
        editor_status.set_hexpand(true);

        let picture = gtk::Picture::new();
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_can_shrink(true);
        picture.set_vexpand(true);
        picture.set_hexpand(true);
        let picture_scroller = gtk::ScrolledWindow::builder()
            .vexpand(true)
            .hexpand(true)
            .child(&picture)
            .build();

        let editor_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        editor_page.append(&editor_bar);
        editor_page.append(&picture_scroller);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.add_named(&capture_page, Some("capture"));
        stack.add_named(&editor_page, Some("editor"));
        stack.set_visible_child_name("capture");
        window.set_content(&stack);
        window.present();

        let this = Rc::new(Self {
            window,
            stack,
            picture,
            status,
            editor_status: editor_status.clone(),
            capture_buttons: capture_buttons
                .iter()
                .map(|(button, _)| button.clone())
                .collect(),
            pointer,
            supported: capture_buttons
                .iter()
                .map(|(_, mode)| {
                    backend
                        .as_ref()
                        .is_ok_and(|backend| backend.supports(*mode))
                })
                .collect(),
            current: RefCell::new(None),
            busy: Cell::new(false),
        });

        let weak = Rc::downgrade(&this);
        this.window.window().connect_close_request(move |_| {
            if let Some(app) = weak.upgrade() {
                if let Some(path) = app.current.borrow_mut().take() {
                    let _ = std::fs::remove_file(path);
                }
            }
            glib::Propagation::Proceed
        });

        for (button, mode) in capture_buttons {
            let weak = Rc::downgrade(&this);
            button.connect_clicked(move |_| {
                if let Some(app) = weak.upgrade() {
                    app.start_capture(mode);
                }
            });
        }

        let weak = Rc::downgrade(&this);
        save.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.save();
            }
        });
        let weak = Rc::downgrade(&this);
        copy.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.copy();
            }
        });
        let weak = Rc::downgrade(&this);
        again.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.reset();
            }
        });

        this
    }

    fn set_status(&self, text: &str) {
        self.status.set_label(text);
    }

    fn set_busy(&self, busy: bool) {
        self.busy.set(busy);
        for (button, supported) in self.capture_buttons.iter().zip(&self.supported) {
            button.set_sensitive(!busy && *supported);
        }
        self.pointer.set_sensitive(!busy);
    }

    fn start_capture(self: &Rc<Self>, mode: CaptureMode) {
        if self.busy.get() {
            return;
        }
        let path = temp_path();
        let request = match CaptureRequest::new(mode, &path) {
            Ok(request) => request.show_pointer(self.pointer.is_active()),
            Err(err) => {
                self.set_status(&format!("无法创建截图请求：{err}"));
                return;
            }
        };

        self.set_busy(true);
        self.set_status(match mode {
            CaptureMode::Region => "请选择区域…",
            CaptureMode::Window { .. } => "正在截取窗口…",
            CaptureMode::Screen => "正在截取屏幕…",
        });
        // 先隐藏自己，避免截到截图窗口；窗口模式下焦点会回到目标窗口。
        self.window.window().set_visible(false);

        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(160), move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let result = yimi_capture::probe().and_then(|backend| backend.capture(&request));
                let _ = sender.send(result);
            });

            let weak = Rc::downgrade(&app);
            glib::timeout_add_local(Duration::from_millis(100), move || {
                match receiver.try_recv() {
                    Ok(Ok(path)) => {
                        if let Some(app) = weak.upgrade() {
                            app.show_editor(path);
                        }
                        glib::ControlFlow::Break
                    }
                    Ok(Err(err)) => {
                        if let Some(app) = weak.upgrade() {
                            app.window.window().set_visible(true);
                            app.window.present();
                            if matches!(err, yimi_capture::Error::Cancelled) {
                                app.set_status("已取消截图，请重新选择截图方式");
                            } else {
                                app.set_status(&format!("截图失败：{err}"));
                            }
                            app.set_busy(false);
                        }
                        glib::ControlFlow::Break
                    }
                    Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(TryRecvError::Disconnected) => {
                        if let Some(app) = weak.upgrade() {
                            app.window.present();
                            app.set_status("截图任务意外结束，请重试");
                            app.set_busy(false);
                        }
                        glib::ControlFlow::Break
                    }
                }
            });
        });
    }

    fn show_editor(self: &Rc<Self>, path: PathBuf) {
        if let Some(previous) = self.current.borrow_mut().replace(path.clone()) {
            let _ = std::fs::remove_file(previous);
        }
        self.picture.set_filename(Some(&path));
        self.stack.set_visible_child_name("editor");
        self.editor_status.set_label("已捕获；可保存或复制");
        self.window.window().set_visible(true);
        self.window.present();
        self.set_busy(false);
    }

    fn reset(self: &Rc<Self>) {
        if let Some(previous) = self.current.borrow_mut().take() {
            let _ = std::fs::remove_file(previous);
        }
        self.picture.set_filename(None::<&std::path::Path>);
        self.stack.set_visible_child_name("capture");
        self.editor_status.set_label("");
        self.window.window().set_default_size(520, 300);
        self.set_status("选择截图方式");
        self.set_busy(false);
    }

    fn save(self: &Rc<Self>) {
        let Some(source) = self.current.borrow().clone() else {
            self.editor_status.set_label("还没有截图");
            return;
        };
        let Some(directory) = pictures_dir() else {
            self.editor_status.set_label("找不到图片目录");
            return;
        };
        if let Err(err) = std::fs::create_dir_all(&directory) {
            self.editor_status
                .set_label(&format!("无法创建 {}：{err}", directory.display()));
            return;
        }
        let name = format!(
            "Screenshot from {}.png",
            glib::DateTime::now_local()
                .ok()
                .and_then(|time| time.format("%Y-%m-%d %H-%M-%S-%f").ok())
                .map(|text| text.to_string())
                .unwrap_or_else(|| "screenshot".to_string())
        );
        let target = directory.join(name);
        match std::fs::copy(&source, &target) {
            Ok(_) => {
                self.editor_status
                    .set_label(&format!("已保存到 {}", target.display()));
            }
            Err(err) => {
                self.editor_status.set_label(&format!("保存失败：{err}"));
            }
        }
    }

    fn copy(self: &Rc<Self>) {
        let Some(source) = self.current.borrow().clone() else {
            self.editor_status.set_label("还没有截图");
            return;
        };
        let texture = match gtk::gdk::Texture::from_filename(&source) {
            Ok(texture) => texture,
            Err(err) => {
                self.editor_status
                    .set_label(&format!("无法读取图片：{err}"));
                return;
            }
        };
        let Some(display) = gtk::gdk::Display::default() else {
            self.editor_status.set_label("没有可用的显示");
            return;
        };
        display.clipboard().set_texture(&texture);
        self.editor_status.set_label("截图已复制到剪贴板");
    }
}

fn temp_path() -> PathBuf {
    let directory = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    directory.join(format!(
        "yimi-screenshot-{}-{stamp}.png",
        std::process::id()
    ))
}

fn pictures_dir() -> Option<PathBuf> {
    glib::user_special_dir(glib::UserDirectory::Pictures)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Pictures")))
        .map(|path| path.join("Screenshots"))
}

fn main() -> glib::ExitCode {
    YimiApp::new("screenshot", "截图")
        .version(env!("CARGO_PKG_VERSION"))
        .run(|app| {
            let screenshot = ScreenshotApp::build(app);
            screenshot.window.present();
            std::mem::forget(screenshot);
        })
}

//! `yimi-appkit-demo`：Gate A 的最小应用。
//!
//! 验证窗口、app_id、主题、配置读写、日志、关于、文件选择、单实例。
//! 运行：
//!
//! ```text
//! cargo run -p yimi-appkit --bin yimi-appkit-demo
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use yimi_appkit::gtk;
use yimi_appkit::prelude::*;

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct DemoConfig {
    counter: u64,
    note: String,
}

fn main() {
    YimiApp::new("yimi-appkit-demo", "Yimi Appkit Demo")
        .version(env!("CARGO_PKG_VERSION"))
        .run(|app| {
            let mut startup_error = None;
            let config = match Config::<DemoConfig>::open(app.name(), SCHEMA_VERSION) {
                Ok(config) => config,
                Err(error) => {
                    startup_error = Some(error.to_string());
                    Config::with_defaults(app.name(), SCHEMA_VERSION)
                }
            };
            if !config.existed() {
                if let Err(error) = config.save() {
                    startup_error = Some(format!("创建默认配置失败：{error}"));
                }
            }
            tracing::info!(
                config = %config.path().display(),
                log = %yimi_appkit::logging::log_path(app.name()).display(),
                "appkit demo 启动"
            );

            let window = YimiWindow::new(app, "Yimi Appkit Demo");
            window.set_default_size(640, 680);

            let page = yimi_appkit::components::page();

            let banner = yimi_appkit::ui::error_banner("");
            banner.set_revealed(false);
            page.append(&banner);

            let title = gtk::Label::new(Some("yimi-appkit"));
            title.add_css_class("yimi-title");
            title.set_xalign(0.0);
            page.append(&title);

            let subtitle = gtk::Label::new(Some(
                "原生应用骨架：窗口、TDesign GTK 主题、配置、日志、单实例。",
            ));
            subtitle.add_css_class("yimi-subtitle");
            subtitle.set_xalign(0.0);
            subtitle.set_wrap(true);
            page.append(&subtitle);

            let card = yimi_appkit::components::card();

            let counter = gtk::Label::new(Some(&format!("计数：{}", config.value().counter)));
            counter.add_css_class("yimi-value");
            counter.set_xalign(0.0);
            card.append(&counter);

            let selected = gtk::Label::new(Some("未选择文件"));
            selected.add_css_class("yimi-muted");
            selected.set_xalign(0.0);
            card.append(&selected);

            let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let increment = yimi_appkit::components::button(
                "加一",
                yimi_appkit::components::ButtonVariant::Primary,
            );
            let choose = gtk::Button::with_label("选择文件");
            let about = gtk::Button::with_label("关于");
            let show_error = gtk::Button::with_label("错误横幅");
            buttons.append(&increment);
            buttons.append(&choose);
            buttons.append(&about);
            buttons.append(&show_error);
            card.append(&buttons);

            let log_path = gtk::Label::new(Some(&format!(
                "日志：{}",
                yimi_appkit::logging::log_path(app.name()).display()
            )));
            log_path.add_css_class("yimi-muted");
            log_path.set_xalign(0.0);
            log_path.set_wrap(true);
            card.append(&log_path);
            page.append(&card);

            let controls = yimi_appkit::components::card();
            controls.append(&yimi_appkit::components::label(
                "基础组件预览",
                "yimi-subtitle",
            ));
            controls.append(&yimi_appkit::components::entry("输入内容，按 Tab 检查焦点"));
            let variants = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            for (text, variant) in [
                (
                    "次要操作",
                    yimi_appkit::components::ButtonVariant::Secondary,
                ),
                ("危险操作", yimi_appkit::components::ButtonVariant::Danger),
            ] {
                variants.append(&yimi_appkit::components::button(text, variant));
            }
            let disabled = yimi_appkit::components::button(
                "不可用",
                yimi_appkit::components::ButtonVariant::Primary,
            );
            disabled.set_sensitive(false);
            variants.append(&disabled);
            controls.append(&variants);
            page.append(&controls);

            let config = Rc::new(RefCell::new(config));

            {
                let config = config.clone();
                let counter = counter.clone();
                let banner = banner.clone();
                increment.connect_clicked(move |_| {
                    let mut config = config.borrow_mut();
                    config.value_mut().counter += 1;
                    counter.set_text(&format!("计数：{}", config.value().counter));
                    if let Err(error) = config.save() {
                        banner.set_title(&format!("保存配置失败：{error}"));
                        banner.set_revealed(true);
                        tracing::error!(%error, "保存配置失败");
                    }
                });
            }

            {
                let window = window.window().clone();
                about.connect_clicked(move |_| {
                    yimi_appkit::ui::show_about(
                        &window,
                        "Yimi Appkit Demo",
                        env!("CARGO_PKG_VERSION"),
                        "applications-development",
                        None,
                    );
                });
            }

            {
                let window = window.window().clone();
                let selected = selected.clone();
                choose.connect_clicked(move |_| {
                    let selected = selected.clone();
                    yimi_appkit::ui::open_file(&window, "选择文件", move |path| {
                        selected.set_text(&format!("已选择：{}", path.display()));
                        tracing::info!(path = %path.display(), "demo 选择文件");
                    });
                });
            }

            {
                let banner = banner.clone();
                show_error.connect_clicked(move |_| {
                    banner.set_title("这是一条演示用错误横幅：操作失败时这样提示用户。");
                    banner.set_revealed(true);
                    tracing::warn!("demo 显示错误横幅");
                });
            }

            if let Some(error) = startup_error {
                banner.set_title(&format!("配置读取失败，已使用默认值：{error}"));
                banner.set_revealed(true);
                tracing::error!(%error, "配置读取失败");
            }

            window.set_content(&page);
            window.present();
        });
}

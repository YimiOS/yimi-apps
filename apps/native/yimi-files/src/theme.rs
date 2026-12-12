//! Files appearance: explicit preference, effective toolkit theme and palette.
use std::cell::RefCell;
use yimi_appkit::{adw, gtk, prelude::*, Config};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
impl Theme {
    fn scheme(self) -> adw::ColorScheme {
        match self {
            Self::System => adw::ColorScheme::Default,
            Self::Light => adw::ColorScheme::ForceLight,
            Self::Dark => adw::ColorScheme::ForceDark,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(from = "StoredAppearance")]
struct Appearance {
    theme: Theme,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct StoredAppearance {
    theme: Option<Theme>,
    dark: Option<bool>,
}
impl From<StoredAppearance> for Appearance {
    fn from(value: StoredAppearance) -> Self {
        Self {
            theme: value.theme.unwrap_or(match value.dark {
                Some(true) => Theme::Dark,
                Some(false) => Theme::Light,
                None => Theme::System,
            }),
        }
    }
}

fn apply_palette(provider: &gtk::CssProvider, dark: bool) {
    let theme = if dark {
        yimi_appkit::components::Theme::Dark
    } else {
        yimi_appkit::components::Theme::Light
    };
    let colors = [
        "@yimi_page",
        "@yimi_text",
        "@yimi_surface",
        "@yimi_border",
        "@yimi_hover",
        "@yimi_selected",
        "@yimi_brand",
        "@yimi_secondary",
    ];
    let names = [
        "bg", "fg", "surface", "border", "hover", "selected", "accent", "muted",
    ];
    let mut css = yimi_appkit::components::stylesheet(theme);
    for (name, value) in names.into_iter().zip(colors) {
        css.push_str(&format!("@define-color files_{name} {value};\n"));
    }
    css.push_str(include_str!("files.css"));
    provider.load_from_string(&css);
}

fn update_button(button: &gtk::MenuButton, theme: Theme) {
    button.set_tooltip_text(Some(&format!("外观：{}", theme.label())));
    button.set_icon_name(match theme {
        Theme::System => "display-brightness-symbolic",
        Theme::Light => "weather-clear-symbolic",
        Theme::Dark => "weather-clear-night-symbolic",
    });
}

pub fn install(window: &adw::ApplicationWindow) -> gtk::MenuButton {
    let config = Config::<Appearance>::open("files", 1).unwrap_or_else(|error| {
        tracing::warn!(%error, "无法读取文件管理器外观设置");
        Config::with_defaults("files", 1)
    });
    install_with_config(window, config)
}

fn install_with_config(
    window: &adw::ApplicationWindow,
    config: Config<Appearance>,
) -> gtk::MenuButton {
    // Opt out of the user-level shared theme's fixed dark header colors.
    window.add_css_class("yimi-themed-header");
    let theme = config.value().theme;
    let config = RefCell::new(config);
    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(window),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
    let manager = adw::StyleManager::default();
    manager.set_color_scheme(theme.scheme());
    apply_palette(&provider, manager.is_dark());
    let signal =
        manager.connect_dark_notify(move |manager| apply_palette(&provider, manager.is_dark()));
    let manager_cleanup = manager.clone();
    let signal = RefCell::new(Some(signal));
    window.connect_destroy(move |_| {
        if let Some(signal) = signal.borrow_mut().take() {
            manager_cleanup.disconnect(signal);
        }
    });

    let menu = gtk::gio::Menu::new();
    for mode in [Theme::System, Theme::Light, Theme::Dark] {
        menu.append(
            Some(mode.label()),
            Some(&format!("win.appearance::{}", mode.key())),
        );
    }
    let button = gtk::MenuButton::builder().menu_model(&menu).build();
    button.add_css_class("flat");
    update_button(&button, theme);
    let action = gtk::gio::SimpleAction::new_stateful(
        "appearance",
        Some(&String::static_variant_type()),
        &theme.key().to_variant(),
    );
    let button_weak = button.downgrade();
    action.connect_change_state(move |action, value| {
        let Some(value) = value else { return };
        let Some(mode) = value.str().and_then(Theme::from_key) else {
            return;
        };
        manager.set_color_scheme(mode.scheme());
        action.set_state(value);
        if let Some(button) = button_weak.upgrade() {
            update_button(&button, mode);
        }
        let mut config = config.borrow_mut();
        config.value_mut().theme = mode;
        if let Err(error) = config.save() {
            tracing::warn!(%error, "无法保存文件管理器外观设置");
        }
    });
    window.add_action(&action);
    button
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Explicitly run in an isolated session with GSETTINGS_BACKEND=memory and
    /// ADW_DISABLE_PORTAL=1. This still loads the real user GTK CSS.
    #[test]
    #[ignore = "requires a desktop display and isolated in-memory system settings"]
    fn live_theme_modes() {
        use std::time::{Duration, Instant};
        fn settle() {
            let until = Instant::now() + Duration::from_millis(350);
            let context = gtk::glib::MainContext::default();
            while Instant::now() < until {
                while context.pending() {
                    context.iteration(false);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        fn capture(window: &adw::ApplicationWindow, header: &adw::HeaderBar, name: &str) {
            let paintable = gtk::WidgetPaintable::new(Some(header));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, header.width() as f64, header.height() as f64);
            let node = snapshot.to_node().expect("header render node");
            window
                .renderer()
                .unwrap()
                .render_texture(&node, None)
                .save_to_png(format!("/tmp/yimi-files-header-{name}.png"))
                .unwrap();
        }
        gtk::init().unwrap();
        let settings = gtk::gio::Settings::new("org.gnome.desktop.interface");
        settings.set_string("color-scheme", "prefer-dark").unwrap();
        adw::init().unwrap();
        let root = std::env::temp_dir().join(format!("files-theme-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("appearance.toml");
        let config = Config::<Appearance>::open_at(&path, 1).unwrap();
        let app = adw::Application::new(
            Some("dev.yimi.FilesThemeTest"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        app.register(None::<&gtk::gio::Cancellable>).unwrap();
        let window = adw::ApplicationWindow::new(&app);
        window.add_css_class("yimi-files");
        let button = install_with_config(&window, config);
        let header = adw::HeaderBar::new();
        header.pack_start(&gtk::Button::from_icon_name("go-previous-symbolic"));
        header.pack_end(&button);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&gtk::Label::new(Some("文件管理器主题验证"))));
        window.set_content(Some(&view));
        window.set_default_size(720, 240);
        window.present();
        settle();
        let action = window.lookup_action("appearance").unwrap();
        let manager = adw::StyleManager::default();
        for (mode, dark) in [(Theme::Light, false), (Theme::Dark, true)] {
            action.activate(Some(&mode.key().to_variant()));
            settle();
            assert_eq!(manager.is_dark(), dark);
            assert_eq!(action.state().unwrap().str(), Some(mode.key()));
            assert_eq!(
                Config::<Appearance>::open_at(&path, 1)
                    .unwrap()
                    .value()
                    .theme,
                mode
            );
            capture(&window, &header, mode.key());
            header.set_state_flags(gtk::StateFlags::BACKDROP, false);
            settle();
            capture(&window, &header, &format!("{}-inactive", mode.key()));
            header.unset_state_flags(gtk::StateFlags::BACKDROP);
        }
        action.activate(Some(&"system".to_variant()));
        settle();
        assert_eq!(manager.color_scheme(), adw::ColorScheme::Default);
        assert!(manager.is_dark());
        capture(&window, &header, "system-dark");
        settings.set_string("color-scheme", "prefer-light").unwrap();
        settle();
        assert!(
            !manager.is_dark(),
            "system preference must update the effective palette live"
        );
        assert_eq!(action.state().unwrap().str(), Some("system"));
        capture(&window, &header, "system-light");
        window.close();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_boolean_migrates_without_changing_preference() {
        assert_eq!(
            toml::from_str::<Appearance>("dark = true").unwrap().theme,
            Theme::Dark
        );
        assert_eq!(
            toml::from_str::<Appearance>("dark = false").unwrap().theme,
            Theme::Light
        );
        assert_eq!(
            toml::from_str::<Appearance>("").unwrap().theme,
            Theme::System
        );
    }
    #[test]
    fn all_modes_roundtrip_and_explicit_mode_wins() {
        for theme in [Theme::System, Theme::Light, Theme::Dark] {
            let text = toml::to_string(&Appearance { theme }).unwrap();
            assert_eq!(toml::from_str::<Appearance>(&text).unwrap().theme, theme);
            assert!(!text.contains("dark ="));
        }
        assert_eq!(
            toml::from_str::<Appearance>("theme = 'system'\ndark = true")
                .unwrap()
                .theme,
            Theme::System
        );
        assert_eq!(Theme::System.scheme(), adw::ColorScheme::Default);
    }
}

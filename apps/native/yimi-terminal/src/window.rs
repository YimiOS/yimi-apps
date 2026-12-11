//! Plain GTK window: the compositor owns decorations; tabs are application UI.
use yimi_appkit::{adw::prelude::*, gtk, YimiApp};

pub struct TerminalWindow {
    window: gtk::ApplicationWindow,
    content: gtk::Box,
}

impl TerminalWindow {
    pub fn new(app: &YimiApp, title: &str) -> Self {
        let window = gtk::ApplicationWindow::builder()
            .application(app.application())
            .title(title)
            .default_width(960)
            .default_height(640)
            .build();
        // No custom titlebar, undecorated flag or custom window controls. GTK
        // negotiates SSD when available and keeps its platform fallback otherwise.
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.set_child(Some(&content));
        let app_id = app.app_id().to_owned();
        window.connect_realize(move |window| {
            yimi_appkit::window::apply_wayland_app_id(window.upcast_ref(), &app_id);
        });
        let provider = gtk::CssProvider::new();
        provider.load_from_string(include_str!("terminal.css"));
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&window),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        Self { window, content }
    }

    pub fn window(&self) -> &gtk::ApplicationWindow {
        &self.window
    }
    pub fn add_top_bar(&self, widget: &impl IsA<gtk::Widget>) {
        self.content.append(widget);
    }
    pub fn set_content(&self, widget: &impl IsA<gtk::Widget>) {
        self.content.append(widget);
    }
    pub fn set_default_size(&self, width: i32, height: i32) {
        self.window.set_default_size(width, height);
    }
    pub fn present(&self) {
        self.window.present();
    }
}

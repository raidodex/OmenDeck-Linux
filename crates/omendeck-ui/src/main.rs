mod charts;
mod views;
mod worker;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    accessible, gdk, Box as GtkBox, CssProvider, EventControllerKey, Label, ListBox, ListBoxRow,
    Orientation, SelectionMode, Stack,
};
use libadwaita as adw;
use omendeck_core::Settings;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use views::UiViews;
use worker::TelemetryWorker;

const APP_ID: &str = "io.github.raidodex.OmenDeckLinux";
const STYLE_CSS: &str = include_str!("style.css");

const NAV_ITEMS: &[(&str, &str)] = &[
    ("overview", "Overview"),
    ("performance", "Performance"),
    ("cooling", "Cooling"),
    ("battery", "Battery"),
    ("gpu", "GPU"),
    ("hardware", "Hardware"),
    ("diagnostics", "Diagnostics"),
    ("settings", "Settings"),
];

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| load_css());
    app.connect_activate(build_ui);
    app.run()
}

fn load_css() {
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    let provider = CssProvider::new();
    provider.load_from_string(STYLE_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_ui(app: &adw::Application) {
    let settings_path = Settings::default_path();
    let settings = settings_path
        .as_deref()
        .map(Settings::load_from)
        .unwrap_or_default();
    let poll_ms = settings.clamped_poll_interval_ms();

    let toast_overlay = adw::ToastOverlay::new();
    let root = GtkBox::new(Orientation::Horizontal, 0);

    // Sidebar
    let sidebar = GtkBox::new(Orientation::Vertical, 4);
    sidebar.add_css_class("od-sidebar");

    let brand = GtkBox::new(Orientation::Vertical, 2);
    brand.add_css_class("od-brand-box");
    let title = Label::new(Some("OMENDECK"));
    title.set_xalign(0.0);
    title.add_css_class("od-brand-title");
    let sub = Label::new(Some("Linux v0.2 • Raido Dex"));
    sub.set_xalign(0.0);
    sub.add_css_class("od-brand-sub");
    brand.append(&title);
    brand.append(&sub);
    sidebar.append(&brand);

    let nav_list = ListBox::new();
    nav_list.set_selection_mode(SelectionMode::Single);
    nav_list.add_css_class("od-nav-list");
    nav_list.update_property(&[accessible::Property::Label("Navigation sections")]);
    for &(_id, label) in NAV_ITEMS {
        let lbl = Label::new(Some(label));
        lbl.set_xalign(0.0);
        let row = ListBoxRow::builder().child(&lbl).build();
        row.update_property(&[accessible::Property::Label(label)]);
        nav_list.append(&row);
    }
    sidebar.append(&nav_list);

    // Main content stack
    let content_col = GtkBox::new(Orientation::Vertical, 0);
    content_col.set_hexpand(true);
    let header = adw::HeaderBar::new();
    content_col.append(&header);

    let stack = Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    content_col.append(&stack);

    let worker = Rc::new(TelemetryWorker::spawn(Duration::from_millis(poll_ms)));
    let stack_ref = stack.clone();
    nav_list.connect_row_selected(move |_, row| {
        if let Some(r) = row {
            let idx = r.index() as usize;
            if let Some(&(page_id, _)) = NAV_ITEMS.get(idx) {
                stack_ref.set_visible_child_name(page_id);
            }
        }
    });
    if let Some(first_row) = nav_list.row_at_index(0) {
        nav_list.select_row(Some(&first_row));
    }

    root.append(&sidebar);
    root.append(&content_col);
    toast_overlay.set_child(Some(&root));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("OmenDeck Linux")
        .default_width(1100)
        .default_height(740)
        .content(&toast_overlay)
        .build();

    let views = Rc::new(UiViews::build(
        &stack,
        &toast_overlay,
        &window,
        &settings,
        settings_path,
        Rc::clone(&worker),
    ));

    // Ctrl+1..8 keyboard navigation across all eight sections; Ctrl+Q closes cleanly.
    let key_ctrl = EventControllerKey::new();
    let nav_ref = nav_list.clone();
    let win_ref = window.clone();
    key_ctrl.connect_key_pressed(move |_, key, _, state| {
        if state.contains(gdk::ModifierType::CONTROL_MASK) {
            if matches!(key, gdk::Key::q | gdk::Key::Q) {
                win_ref.close();
                return glib::Propagation::Stop;
            }
            let idx = match key {
                gdk::Key::_1 => Some(0),
                gdk::Key::_2 => Some(1),
                gdk::Key::_3 => Some(2),
                gdk::Key::_4 => Some(3),
                gdk::Key::_5 => Some(4),
                gdk::Key::_6 => Some(5),
                gdk::Key::_7 => Some(6),
                gdk::Key::_8 => Some(7),
                _ => None,
            };
            if let Some(i) = idx {
                if let Some(row) = nav_ref.row_at_index(i) {
                    nav_ref.select_row(Some(&row));
                    return glib::Propagation::Stop;
                }
            }
        }
        glib::Propagation::Proceed
    });
    window.add_controller(key_ctrl);

    // Warn explicitly if closing while Full Speed (pwm1_enable = 0) is active, because
    // upstream hp-wmi keeps Full Speed active via keep_alive_dwork after userspace exits.
    let closing = Rc::new(Cell::new(false));
    let allow_close_full_speed = Rc::new(Cell::new(false));
    let closing_flag = Rc::clone(&closing);
    let allow_close_ref = Rc::clone(&allow_close_full_speed);
    let views_close = Rc::clone(&views);
    let worker_close = Rc::clone(&worker);
    let win_close_ref = window.clone();
    window.connect_close_request(move |_| {
        if views_close.is_full_speed_active() && !allow_close_ref.get() {
            let dlg = gtk4::Window::builder()
                .transient_for(&win_close_ref)
                .modal(true)
                .title("Full Speed Fan Mode Still Active")
                .resizable(false)
                .default_width(440)
                .build();
            let vbox = GtkBox::new(Orientation::Vertical, 14);
            vbox.add_css_class("od-dialog-box");
            let heading = Label::new(Some("Close while fans are at Full Speed?"));
            heading.set_xalign(0.0);
            heading.add_css_class("title-3");
            let body = Label::new(Some(
                "Hardware readback still shows pwm1_enable = 0 (Full Speed). Closing OmenDeck Linux does NOT restore Auto (2), and OmenDeck fan writes are temporarily disabled for safety. Save your work and reboot if fans remain stuck at Full Speed.",
            ));
            body.set_wrap(true);
            body.set_xalign(0.0);
            body.add_css_class("dim-label");
            let btns = GtkBox::new(Orientation::Horizontal, 10);
            btns.set_halign(gtk4::Align::End);
            let stay_btn = gtk4::Button::with_label("Stay Open");
            let quit_btn = gtk4::Button::with_label("Close Anyway");
            quit_btn.add_css_class("od-btn-danger");
            btns.append(&stay_btn);
            btns.append(&quit_btn);
            vbox.append(&heading);
            vbox.append(&body);
            vbox.append(&btns);
            dlg.set_child(Some(&vbox));

            let dlg_stay = dlg.clone();
            let nav_cool = nav_list.clone();
            stay_btn.connect_clicked(move |_| {
                if let Some(row) = nav_cool.row_at_index(2) {
                    nav_cool.select_row(Some(&row));
                }
                dlg_stay.close();
            });
            let dlg_quit = dlg.clone();
            let allow_flag = Rc::clone(&allow_close_ref);
            let win_quit = win_close_ref.clone();
            quit_btn.connect_clicked(move |_| {
                allow_flag.set(true);
                dlg_quit.close();
                win_quit.close();
            });
            dlg.present();
            return glib::Propagation::Stop;
        }
        closing_flag.set(true);
        worker_close.stop();
        glib::Propagation::Proceed
    });

    window.present();

    let views_ref = Rc::clone(&views);
    let worker_poll = Rc::clone(&worker);
    glib::timeout_add_local(Duration::from_millis(250), move || {
        if closing.get() {
            return glib::ControlFlow::Break;
        }
        while let Ok(snapshot) = worker_poll.receiver.try_recv() {
            views_ref.update(&snapshot);
        }
        while let Ok(resp) = worker_poll.control_results.try_recv() {
            views_ref.handle_control_response(&resp);
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let threshold_ms = worker_poll.poll_interval_ms().saturating_mul(3).max(6_000);
        views_ref.mark_if_stale(now_ms, threshold_ms);
        glib::ControlFlow::Continue
    });
}

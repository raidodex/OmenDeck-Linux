//! All eight GTK4 / Libadwaita views for OmenDeck Linux with honest capability badges.

use crate::charts::Sparkline;
use crate::worker::TelemetryWorker;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    accessible, pango::WrapMode, Align, Box as GtkBox, Button, Label, Orientation, PolicyType,
    ScrolledWindow, SpinButton, Switch,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use omendeck_core::{CapabilityStatus, FanReading, Settings};
use omendeck_diagnostics::DiagnosticReport;
use omendeck_hardware::HardwareSnapshot;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Debug)]
struct DynamicGroup {
    group: adw::PreferencesGroup,
    rows: RefCell<Vec<gtk4::Widget>>,
}

impl DynamicGroup {
    fn new(group: adw::PreferencesGroup) -> Self {
        Self {
            group,
            rows: RefCell::new(Vec::new()),
        }
    }

    fn clear(&self) {
        let mut rows = self.rows.borrow_mut();
        for w in rows.drain(..) {
            self.group.remove(&w);
        }
    }

    fn add_row(&self, title: &str, subtitle: &str) {
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(title))
            .subtitle(glib::markup_escape_text(subtitle))
            .build();
        self.add_widget(row.upcast());
    }

    fn add_widget(&self, widget: gtk4::Widget) {
        self.group.add(&widget);
        self.rows.borrow_mut().push(widget);
    }
}

#[derive(Debug)]
pub struct UiViews {
    overview_group: DynamicGroup,
    pub overview_banner: Label,
    pub cpu_chart: Sparkline,
    perf_group: DynamicGroup,
    cooling_group: DynamicGroup,
    pub fan_chart: Sparkline,
    battery_group: DynamicGroup,
    gpu_group: DynamicGroup,
    hardware_group: DynamicGroup,
    diagnostics_group: DynamicGroup,
    pub latest_snapshot: Rc<RefCell<Option<HardwareSnapshot>>>,
    stale_shown: Cell<bool>,
}

impl UiViews {
    pub fn build(
        stack: &gtk4::Stack,
        toast_overlay: &adw::ToastOverlay,
        settings: &Settings,
        settings_path: Option<PathBuf>,
        worker: Rc<TelemetryWorker>,
    ) -> Self {
        let latest_snapshot: Rc<RefCell<Option<HardwareSnapshot>>> = Rc::new(RefCell::new(None));
        let history_cap = settings.clamped_history_capacity();
        let redact_state = Rc::new(Cell::new(settings.redact_by_default));

        // 1. Overview
        let (overview_page, overview_box) =
            make_page("Overview", "Read-only system health summary");
        let overview_banner = Label::new(Some("Waiting for first telemetry poll..."));
        overview_banner.set_wrap(true);
        overview_banner.set_wrap_mode(WrapMode::WordChar);
        overview_banner.set_xalign(0.0);
        overview_banner.add_css_class("od-banner");
        overview_box.append(&overview_banner);
        let overview_group = adw::PreferencesGroup::builder()
            .title("Live Summary")
            .description("Values stay explicit — missing sensors never display as 0.")
            .build();
        overview_box.append(&overview_group);
        let cpu_chart = Sparkline::new(history_cap, 100.0, "Waiting for two /proc/stat samples...");
        cpu_chart
            .widget
            .update_property(&[accessible::Property::Label("CPU utilization history chart")]);
        let chart_box = adw::PreferencesGroup::builder()
            .title("CPU Utilization History (%)")
            .build();
        chart_box.add(&cpu_chart.widget);
        overview_box.append(&chart_box);
        stack.add_named(&overview_page, Some("overview"));

        // 2. Performance
        let (perf_page, perf_box) = make_page(
            "Performance",
            "Platform profile inspection (writes disabled in v0.1 until explicit write validation)",
        );
        let perf_group = adw::PreferencesGroup::builder()
            .title("Platform Profile")
            .description("Prefers /sys/class/platform-profile/*; falls back to legacy ACPI.")
            .build();
        perf_box.append(&perf_group);
        let disabled_btn = Button::with_label("Apply Profile (Disabled by Safety Policy in v0.1)");
        disabled_btn.set_sensitive(false);
        disabled_btn.set_halign(Align::Start);
        disabled_btn.update_property(&[accessible::Property::Label(
            "Apply platform profile button, disabled in v0.1 for safety",
        )]);
        perf_box.append(&disabled_btn);
        stack.add_named(&perf_page, Some("performance"));

        // 3. Cooling
        let (cool_page, cool_box) = make_page(
            "Cooling",
            "Dynamic hwmon fan & pwm1_enable observation (never shows unverified 0 as stopped)",
        );
        let cooling_note = Label::new(Some(
            "UnverifiedZero readings (raw 0 where firmware fan reads are unresolved) are NOT plotted as 0 RPM, NOT treated as stopped fans, and never drive fan curves. Positive RPM readings on 8C78 remain read-only; fan control and custom curves stay disabled in v0.1.",
        ));
        cooling_note.set_wrap(true);
        cooling_note.set_wrap_mode(WrapMode::WordChar);
        cooling_note.set_xalign(0.0);
        cooling_note.add_css_class("od-banner");
        cool_box.append(&cooling_note);
        let cooling_group = adw::PreferencesGroup::builder()
            .title("Fans &amp; PWM State")
            .build();
        cool_box.append(&cooling_group);
        let fan_chart = Sparkline::new(
            history_cap,
            6000.0,
            "No verified positive fan RPM samples available (UnverifiedZero excluded).",
        );
        fan_chart
            .widget
            .update_property(&[accessible::Property::Label(
                "Verified fan RPM history chart",
            )]);
        let fan_chart_group = adw::PreferencesGroup::builder()
            .title("Verified Fan RPM History")
            .build();
        fan_chart_group.add(&fan_chart.widget);
        cool_box.append(&fan_chart_group);
        let curve_btn = Button::with_label("Custom Fan Curves (Disabled by Safety Policy in v0.1)");
        curve_btn.set_sensitive(false);
        curve_btn.set_halign(Align::Start);
        curve_btn.update_property(&[accessible::Property::Label(
            "Custom fan curves button, disabled by safety policy in v0.1",
        )]);
        cool_box.append(&curve_btn);
        stack.add_named(&cool_page, Some("cooling"));

        // 4. Battery
        let (bat_page, bat_box) =
            make_page("Battery", "Dynamic /sys/class/power_supply/* telemetry");
        let battery_group = adw::PreferencesGroup::builder()
            .title("Power Supply")
            .build();
        bat_box.append(&battery_group);
        stack.add_named(&bat_page, Some("battery"));

        // 5. GPU
        let (gpu_page, gpu_box) = make_page(
            "GPU",
            "Read-only nvidia-smi inspection (no fake load from P0)",
        );
        let gpu_group = adw::PreferencesGroup::builder()
            .title("Graphics Adapter")
            .build();
        gpu_box.append(&gpu_group);
        stack.add_named(&gpu_page, Some("gpu"));

        // 6. Hardware
        let (hw_page, hw_box) = make_page(
            "Hardware",
            "DMI identity, hp_wmi status, sensors, and third-party module notes",
        );
        let hardware_group = adw::PreferencesGroup::builder()
            .title("Detected Interfaces")
            .build();
        hw_box.append(&hardware_group);
        stack.add_named(&hw_page, Some("hardware"));

        // 7. Diagnostics
        let (diag_page, diag_box) = make_page(
            "Diagnostics",
            "Full 10-state capability matrix and redacted export",
        );
        let copy_btn = Button::with_label(if settings.redact_by_default {
            "Copy Redacted JSON Report"
        } else {
            "Copy Unredacted JSON Report"
        });
        copy_btn.set_halign(Align::Start);
        copy_btn.update_property(&[accessible::Property::Label(
            "Copy diagnostic JSON report to clipboard",
        )]);
        let snap_ref = Rc::clone(&latest_snapshot);
        let overlay_ref = toast_overlay.clone();
        let redact_copy = Rc::clone(&redact_state);
        copy_btn.connect_clicked(move |_| {
            let guard = snap_ref.borrow();
            let msg = if let Some(snap) = guard.as_ref() {
                let report = DiagnosticReport::from_snapshot(snap.clone(), redact_copy.get());
                match report.to_json_pretty() {
                    Ok(json) => {
                        if let Some(display) = gtk4::gdk::Display::default() {
                            display.clipboard().set_text(&json);
                            if redact_copy.get() {
                                "Copied redacted diagnostic JSON to clipboard."
                            } else {
                                "Copied unredacted diagnostic JSON to clipboard."
                            }
                        } else {
                            "No display clipboard available."
                        }
                    }
                    Err(_) => "Failed serializing diagnostic JSON.",
                }
            } else {
                "Waiting for initial telemetry snapshot."
            };
            overlay_ref.add_toast(adw::Toast::new(msg));
        });
        diag_box.append(&copy_btn);
        let diagnostics_group = adw::PreferencesGroup::builder()
            .title("Capability Matrix")
            .build();
        diag_box.append(&diagnostics_group);
        stack.add_named(&diag_page, Some("diagnostics"));

        // 8. Settings (with real XDG persistence)
        let (set_page, set_box) = make_page(
            "Settings",
            "Safety defaults and persisted polling configuration (XDG config)",
        );
        let cfg_group = adw::PreferencesGroup::builder()
            .title("Polling &amp; Export")
            .build();

        let poll_spin = SpinButton::with_range(500.0, 30_000.0, 250.0);
        poll_spin.set_value(settings.clamped_poll_interval_ms() as f64);
        poll_spin.set_valign(Align::Center);
        let poll_row = adw::ActionRow::builder()
            .title("Poll Interval (ms)")
            .subtitle("Clamped to 500–30,000 ms to limit idle CPU usage")
            .build();
        poll_row.add_suffix(&poll_spin);
        cfg_group.add(&poll_row);

        let hist_spin = SpinButton::with_range(10.0, 600.0, 10.0);
        hist_spin.set_value(history_cap as f64);
        hist_spin.set_valign(Align::Center);
        let hist_row = adw::ActionRow::builder()
            .title("Chart History Capacity")
            .subtitle("Applies on next launch (bounded ring buffer, 10–600 samples)")
            .build();
        hist_row.add_suffix(&hist_spin);
        cfg_group.add(&hist_row);

        let redact_switch = Switch::builder()
            .active(settings.redact_by_default)
            .valign(Align::Center)
            .build();
        let redact_row = adw::ActionRow::builder()
            .title("Redact Reports by Default")
            .subtitle("Strips serials, UUIDs, /home usernames, and MAC addresses")
            .build();
        redact_row.add_suffix(&redact_switch);
        cfg_group.add(&redact_row);
        set_box.append(&cfg_group);

        let save_btn = Button::with_label("Save Settings");
        save_btn.set_halign(Align::Start);
        save_btn.update_property(&[accessible::Property::Label(
            "Save polling and redaction settings",
        )]);
        let overlay_save = toast_overlay.clone();
        let redact_save = Rc::clone(&redact_state);
        let copy_btn_ref = copy_btn.clone();
        save_btn.connect_clicked(move |_| {
            let new_settings = Settings {
                poll_interval_ms: poll_spin.value() as u64,
                history_capacity: hist_spin.value() as usize,
                redact_by_default: redact_switch.is_active(),
                enable_experimental_writes: false,
            };
            redact_save.set(new_settings.redact_by_default);
            copy_btn_ref.set_label(if new_settings.redact_by_default {
                "Copy Redacted JSON Report"
            } else {
                "Copy Unredacted JSON Report"
            });
            worker.set_poll_interval_ms(new_settings.clamped_poll_interval_ms());
            let msg = match &settings_path {
                Some(path) => match new_settings.save_to(path) {
                    Ok(()) => "Saved settings to XDG config.",
                    Err(_) => "Failed writing settings file.",
                },
                None => "Applied in memory (no XDG_CONFIG_HOME or HOME set).",
            };
            overlay_save.add_toast(adw::Toast::new(msg));
        });
        set_box.append(&save_btn);

        let set_group = adw::PreferencesGroup::builder()
            .title("Runtime Safety Policy")
            .build();
        add_row(
            &set_group,
            "Privilege Mode",
            "Unprivileged desktop user (no root GUI)",
        );
        add_row(
            &set_group,
            "Raw EC / WMI Writes",
            "Disabled by safety policy in v0.1",
        );
        add_row(
            &set_group,
            "License",
            "MIT (zero GPL code copied; zero custom DKMS)",
        );
        set_box.append(&set_group);
        stack.add_named(&set_page, Some("settings"));

        Self {
            overview_group: DynamicGroup::new(overview_group),
            overview_banner,
            cpu_chart,
            perf_group: DynamicGroup::new(perf_group),
            cooling_group: DynamicGroup::new(cooling_group),
            fan_chart,
            battery_group: DynamicGroup::new(battery_group),
            gpu_group: DynamicGroup::new(gpu_group),
            hardware_group: DynamicGroup::new(hardware_group),
            diagnostics_group: DynamicGroup::new(diagnostics_group),
            latest_snapshot,
            stale_shown: Cell::new(false),
        }
    }

    pub fn mark_if_stale(&self, now_ms: u64, max_age_ms: u64) {
        let guard = self.latest_snapshot.borrow();
        let Some(snap) = guard.as_ref() else {
            return;
        };
        if snap.is_stale_at(now_ms, max_age_ms) && !self.stale_shown.get() {
            let board = snap.identity.board_name.as_deref().unwrap_or("unknown");
            self.overview_banner.set_text(&format!(
                "Board {board} — Telemetry sample is stale (> {} s old). Waiting for background poll...",
                max_age_ms / 1000
            ));
            self.stale_shown.set(true);
        }
    }

    pub fn update(&self, snap: &HardwareSnapshot) {
        *self.latest_snapshot.borrow_mut() = Some(snap.clone());
        self.stale_shown.set(false);

        let board = snap.identity.board_name.as_deref().unwrap_or("unknown");
        let banner_text = format!(
            "Board {board} — {} | Read-only-first v0.1 (no raw EC writes, no custom DKMS).",
            snap.board_classification.label()
        );
        self.overview_banner.set_text(&banner_text);

        self.overview_group.clear();
        self.overview_group.add_row(
            "System",
            snap.identity
                .product_name
                .as_deref()
                .unwrap_or("Unavailable"),
        );
        self.overview_group.add_row(
            "OS / Kernel",
            &format!(
                "{} / {}",
                snap.identity
                    .os_pretty_name
                    .as_deref()
                    .unwrap_or("Unavailable"),
                snap.identity
                    .kernel_release
                    .as_deref()
                    .unwrap_or("Unavailable")
            ),
        );
        self.overview_group.add_row(
            "CPU Usage",
            &snap
                .cpu
                .usage_percent
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "Pending second sample".to_string()),
        );
        self.overview_group.add_row(
            "Memory Used",
            &snap
                .memory
                .used_percent()
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "Unavailable".to_string()),
        );
        if let Some(pct) = snap.cpu.usage_percent {
            self.cpu_chart.push(pct);
        }

        self.perf_group.clear();
        if snap.platform_profiles.is_empty() {
            let status = snap
                .capabilities
                .status_of(omendeck_core::CapabilityId::PlatformProfileRead);
            self.perf_group.add_row(
                "Platform Profile",
                &format!("{} — no readable platform-profile provider", status.label()),
            );
        } else {
            for p in &snap.platform_profiles {
                let title = if p.deprecated_interface {
                    "Legacy ACPI Profile (Deprecated Fallback)"
                } else {
                    "Platform Profile Class Device"
                };
                self.perf_group.add_row(
                    title,
                    &format!(
                        "Current: {} | Choices: {} | Source: {}",
                        p.current.as_deref().unwrap_or("unavailable"),
                        p.choices.join(", "),
                        p.source_path
                    ),
                );
            }
        }

        self.cooling_group.clear();
        let mut any_fan = false;
        let mut chart_rpm: Option<u32> = None;
        for s in &snap.hwmon_sensors {
            if let Some(reading) = s.fan_reading {
                any_fan = true;
                if chart_rpm.is_none() && !matches!(reading, FanReading::UnverifiedZero) {
                    chart_rpm = reading.chartable_rpm();
                }
                self.cooling_group.add_row(
                    &format!("{} / {}", s.device_name, s.attribute),
                    &reading.to_string(),
                );
            } else if s.attribute == "pwm1_enable" {
                self.cooling_group.add_row(
                    &format!("{} / pwm1_enable", s.device_name),
                    &format!(
                        "Raw value: {} (Observed, unresolved — untouched)",
                        s.raw_value
                    ),
                );
            }
        }
        if !any_fan {
            self.cooling_group
                .add_row("Fan RPM", "Unavailable — no fan*_input attributes");
        }
        if let Some(rpm) = chart_rpm {
            self.fan_chart.push(rpm as f64);
        }

        self.battery_group.clear();
        if snap.batteries.is_empty() {
            self.battery_group
                .add_row("Battery", "No Battery power_supply device present");
        } else {
            for b in &snap.batteries {
                self.battery_group.add_row(
                    &b.name,
                    &format!(
                        "{}% | {} | Power: {} | Est. Health: {} | Cycles: {}",
                        b.capacity_percent
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "N/A".to_string()),
                        b.status.as_deref().unwrap_or("unknown"),
                        b.power_w
                            .map(|v| format!("{v:.2} W"))
                            .unwrap_or_else(|| "N/A".to_string()),
                        b.health_percent
                            .map(|v| format!("{v:.1}%"))
                            .unwrap_or_else(|| "N/A".to_string()),
                        b.cycles_display(),
                    ),
                );
                if let Some(note) = &b.cycle_count_note {
                    self.battery_group
                        .add_row(&format!("{} / Cycle Count Note", b.name), note);
                }
            }
        }

        self.gpu_group.clear();
        if let Some(g) = &snap.gpu {
            self.gpu_group
                .add_row("Model", g.name.as_deref().unwrap_or("Unavailable"));
            self.gpu_group.add_row(
                "Driver / P-state",
                &format!(
                    "{} / {}",
                    g.driver_version.as_deref().unwrap_or("Unavailable"),
                    g.pstate.as_deref().unwrap_or("Unavailable")
                ),
            );
            self.gpu_group.add_row(
                "Load / Temp / Power",
                &format!(
                    "{} / {} / {}",
                    g.utilization_percent
                        .map(|v| format!("{v:.0}%"))
                        .unwrap_or_else(|| "Unavailable".to_string()),
                    g.temperature_c
                        .map(|v| format!("{v:.0} C"))
                        .unwrap_or_else(|| "Unavailable".to_string()),
                    g.power_draw_w
                        .map(|v| format!("{v:.1} W"))
                        .unwrap_or_else(|| "Unavailable".to_string()),
                ),
            );
            if let Some(note) = &g.note {
                self.gpu_group.add_row("Note", note);
            }
        } else {
            self.gpu_group
                .add_row("GPU", "nvidia-smi unavailable or returned no GPU");
        }

        self.hardware_group.clear();
        self.hardware_group.add_row(
            "DMI Board / Vendor",
            &format!(
                "{} / {}",
                snap.identity.board_name.as_deref().unwrap_or("Unavailable"),
                snap.identity.sys_vendor.as_deref().unwrap_or("Unavailable")
            ),
        );
        self.hardware_group.add_row(
            "hp_wmi module",
            if snap.hp_wmi_loaded {
                "Loaded (untouched)"
            } else {
                "Not detected"
            },
        );
        self.hardware_group.add_row(
            "/dev/ohman-wmi",
            if snap.ohman_wmi_device_present {
                "Present (stat only — never opened)"
            } else {
                "Not detected"
            },
        );
        for s in snap
            .hwmon_sensors
            .iter()
            .filter(|s| s.temp_c.is_some())
            .take(12)
        {
            let label = s.label.as_deref().unwrap_or(&s.attribute);
            let value = match (&s.temp_c, &s.quality_note) {
                (Some(t), Some(_)) => format!("{t:.1} C (uncertain — unlabeled acpitz)"),
                (Some(t), None) => format!("{t:.1} C"),
                (None, _) => "Unavailable".to_string(),
            };
            self.hardware_group
                .add_row(&format!("{} / {label}", s.device_name), &value);
        }

        self.diagnostics_group.clear();
        for entry in snap.capabilities.iter() {
            let badge_class = match entry.status {
                CapabilityStatus::ReadOnly | CapabilityStatus::SupportedVerified => "od-badge-ro",
                CapabilityStatus::ObservedUnresolved | CapabilityStatus::PartiallyReported => {
                    "od-badge-warn"
                }
                CapabilityStatus::DisabledBySafety => "od-badge-safe",
                _ => "od-metric-label",
            };
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(entry.id.display_name()))
                .subtitle(glib::markup_escape_text(&entry.reason))
                .build();
            let badge = Label::new(Some(entry.status.label()));
            badge.set_valign(Align::Center);
            badge.add_css_class(badge_class);
            row.add_suffix(&badge);
            self.diagnostics_group.add_widget(row.upcast());
        }
    }
}

fn make_page(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox) {
    let vbox = GtkBox::new(Orientation::Vertical, 14);
    vbox.set_margin_top(20);
    vbox.set_margin_bottom(24);
    vbox.set_margin_start(20);
    vbox.set_margin_end(20);

    let heading = Label::new(Some(title));
    heading.set_xalign(0.0);
    heading.add_css_class("title-2");
    let sub = Label::new(Some(subtitle));
    sub.set_xalign(0.0);
    sub.set_wrap(true);
    sub.add_css_class("od-metric-label");

    vbox.append(&heading);
    vbox.append(&sub);

    let clamp = adw::Clamp::builder().maximum_size(860).child(&vbox).build();
    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .hexpand(true)
        .child(&clamp)
        .build();
    (scroller, vbox)
}

fn add_row(group: &adw::PreferencesGroup, title: &str, subtitle: &str) {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(title))
        .subtitle(glib::markup_escape_text(subtitle))
        .build();
    group.add(&row);
}

//! All eight GTK4 / Libadwaita views for OmenDeck Linux (`v0.2` HP OMEN `8C78` control edition).
//!
//! Safety and honesty invariants:
//! - UI never assumes a write succeeded; buttons highlight strictly from actual sysfs readback.
//! - Performance controls offer only `Eco` (`low-power`), `Balanced` (`balanced`), and
//!   `Performance` (`performance`) values present in dynamically discovered `choices`.
//! - Fan controls expose only shared `Auto` (`2`) and `Full Speed` (`0`) on verified `8C78`
//!   hardware with positive `fan1_input` + `fan2_input` and `pwm1_enable`.
//! - Full Speed requires an explicit confirmation warning dialog; active conflicting fan
//!   controllers block writes; uncertain presence requires explicit checkbox acknowledgement.
//! - Zero sliders, zero custom curves, zero `pwm1_enable=1`, zero `pwm1`, zero fake toggles.

use crate::charts::Sparkline;
use crate::worker::TelemetryWorker;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    accessible, pango::WrapMode, Align, Box as GtkBox, Button, CheckButton, Grid, Label,
    Orientation, PolicyType, ScrolledWindow, SpinButton, Switch, Window,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use omendeck_core::{
    CapabilityStatus, ControllerConflictStatus, FanMode, FanReading, HelperRequest, HelperResponse,
    PlatformProfileOption, Settings,
};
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
struct KpiCard {
    value: Label,
    sub: Label,
}

impl KpiCard {
    fn build(title: &str) -> (GtkBox, Self) {
        let card = GtkBox::new(Orientation::Vertical, 4);
        card.add_css_class("od-kpi-card");
        card.set_hexpand(true);

        let title_lbl = Label::new(Some(title));
        title_lbl.set_xalign(0.0);
        title_lbl.add_css_class("od-kpi-title");

        let value = Label::new(Some("—"));
        value.set_xalign(0.0);
        value.set_wrap(true);
        value.set_wrap_mode(WrapMode::WordChar);
        value.add_css_class("od-kpi-value");

        let sub = Label::new(Some("Waiting for sample..."));
        sub.set_xalign(0.0);
        sub.set_wrap(true);
        sub.set_wrap_mode(WrapMode::WordChar);
        sub.add_css_class("od-kpi-sub");

        card.append(&title_lbl);
        card.append(&value);
        card.append(&sub);
        (card, Self { value, sub })
    }

    fn set(&self, value: &str, sub: &str) {
        self.value.set_text(value);
        self.sub.set_text(sub);
    }
}

#[derive(Debug)]
pub struct UiViews {
    toast_overlay: adw::ToastOverlay,
    overview_banner: Label,
    overview_conflict_banner: Label,
    kpi_cpu: KpiCard,
    kpi_gpu: KpiCard,
    kpi_mem: KpiCard,
    kpi_profile: KpiCard,
    kpi_fans: KpiCard,
    kpi_battery: KpiCard,
    pub cpu_chart: Sparkline,

    // Performance controls
    perf_status_banner: Label,
    perf_manager_banner: Label,
    perf_btn_eco: Button,
    perf_btn_balanced: Button,
    perf_btn_performance: Button,
    perf_group: DynamicGroup,

    // Cooling controls
    fan1_card: KpiCard,
    fan2_card: KpiCard,
    pwm_card: KpiCard,
    cooling_conflict_banner: Label,
    cooling_ack_check: CheckButton,
    cooling_status_banner: Label,
    fan_btn_auto: Button,
    fan_btn_full_speed: Button,
    cooling_group: DynamicGroup,
    pub fan_chart: Sparkline,

    // Read-only detail views
    battery_group: DynamicGroup,
    gpu_group: DynamicGroup,
    hardware_group: DynamicGroup,
    controllers_group: DynamicGroup,
    diagnostics_group: DynamicGroup,

    pub latest_snapshot: Rc<RefCell<Option<HardwareSnapshot>>>,
    control_in_flight: Rc<Cell<bool>>,
    stale_shown: Cell<bool>,
}

impl UiViews {
    pub fn build(
        stack: &gtk4::Stack,
        toast_overlay: &adw::ToastOverlay,
        parent_window: &adw::ApplicationWindow,
        settings: &Settings,
        settings_path: Option<PathBuf>,
        worker: Rc<TelemetryWorker>,
    ) -> Self {
        let latest_snapshot: Rc<RefCell<Option<HardwareSnapshot>>> = Rc::new(RefCell::new(None));
        let control_in_flight = Rc::new(Cell::new(false));
        let history_cap = settings.clamped_history_capacity();
        let redact_state = Rc::new(Cell::new(settings.redact_by_default));

        // 1. Overview (KPI Dashboard)
        let (overview_page, overview_box) =
            make_page("Overview", "Live system health and HP OMEN 8C78 status");
        let overview_banner = make_banner("Waiting for first telemetry poll...", "od-banner");
        overview_box.append(&overview_banner);

        let overview_conflict_banner = make_banner("", "od-banner-warn");
        overview_conflict_banner.set_visible(false);
        overview_box.append(&overview_conflict_banner);

        let kpi_grid = Grid::new();
        kpi_grid.set_row_spacing(12);
        kpi_grid.set_column_spacing(12);
        kpi_grid.set_column_homogeneous(true);

        let (c_cpu, kpi_cpu) = KpiCard::build("CPU");
        let (c_gpu, kpi_gpu) = KpiCard::build("GPU");
        let (c_mem, kpi_mem) = KpiCard::build("MEMORY");
        let (c_prof, kpi_profile) = KpiCard::build("PERFORMANCE PROFILE");
        let (c_fans, kpi_fans) = KpiCard::build("FANS (RPM)");
        let (c_bat, kpi_battery) = KpiCard::build("BATTERY");

        kpi_grid.attach(&c_cpu, 0, 0, 1, 1);
        kpi_grid.attach(&c_gpu, 1, 0, 1, 1);
        kpi_grid.attach(&c_mem, 2, 0, 1, 1);
        kpi_grid.attach(&c_prof, 0, 1, 1, 1);
        kpi_grid.attach(&c_fans, 1, 1, 1, 1);
        kpi_grid.attach(&c_bat, 2, 1, 1, 1);
        overview_box.append(&kpi_grid);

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

        // 2. Performance (Real Eco / Balanced / Performance switching for 8C78)
        let (perf_page, perf_box) = make_page(
            "Performance",
            "HP OMEN 8C78 platform-profile selection via privileged helper & Polkit (no automatic writes on startup)",
        );
        let perf_manager_banner = make_banner("", "od-banner-warn");
        perf_manager_banner.set_visible(false);
        perf_box.append(&perf_manager_banner);

        let perf_btn_row = GtkBox::new(Orientation::Horizontal, 10);
        let perf_btn_eco = make_control_btn("Eco", "Switch platform profile to Eco (low-power)");
        let perf_btn_balanced = make_control_btn("Balanced", "Switch platform profile to Balanced");
        let perf_btn_performance =
            make_control_btn("Performance", "Switch platform profile to Performance");
        perf_btn_row.append(&perf_btn_eco);
        perf_btn_row.append(&perf_btn_balanced);
        perf_btn_row.append(&perf_btn_performance);
        perf_box.append(&perf_btn_row);

        let perf_status_banner = make_banner(
            "Select a profile advertised by hp-wmi to request a verified sysfs write via Polkit. Selecting a profile does not guarantee a specific CPU clock or power draw.",
            "od-banner",
        );
        perf_box.append(&perf_status_banner);

        let perf_group = adw::PreferencesGroup::builder()
            .title("Detected Platform Profile Provider")
            .description("Prefers /sys/class/platform-profile/* (hp-wmi); UI highlights reflect hardware readback only.")
            .build();
        perf_box.append(&perf_group);
        stack.add_named(&perf_page, Some("performance"));

        // 3. Cooling (Real Auto=2 / Full Speed=0 for 8C78 with conflict protection & confirmation)
        let (cool_page, cool_box) = make_page(
            "Cooling",
            "Shared pwm1_enable control (Auto = 2, Full Speed = 0) on confirmed HP OMEN 8C78 — does not control CPU and GPU fans independently",
        );

        let cooling_conflict_banner = make_banner("", "od-banner-warn");
        cooling_conflict_banner.set_visible(false);
        cool_box.append(&cooling_conflict_banner);

        let cooling_ack_check = CheckButton::with_label(
            "I confirm no other fan controller (such as OHMAN) is actively managing this laptop's fans.",
        );
        cooling_ack_check.set_visible(false);
        cool_box.append(&cooling_ack_check);

        let fan_kpi_grid = Grid::new();
        fan_kpi_grid.set_column_spacing(12);
        fan_kpi_grid.set_column_homogeneous(true);
        let (c_f1, fan1_card) = KpiCard::build("FAN 1 (READ-ONLY RPM)");
        let (c_f2, fan2_card) = KpiCard::build("FAN 2 (READ-ONLY RPM)");
        let (c_pwm, pwm_card) = KpiCard::build("SHARED pwm1_enable");
        fan_kpi_grid.attach(&c_f1, 0, 0, 1, 1);
        fan_kpi_grid.attach(&c_f2, 1, 0, 1, 1);
        fan_kpi_grid.attach(&c_pwm, 2, 0, 1, 1);
        cool_box.append(&fan_kpi_grid);

        let fan_btn_row = GtkBox::new(Orientation::Horizontal, 10);
        let fan_btn_auto = Button::with_label("Return to Auto (pwm1_enable = 2)");
        fan_btn_auto.add_css_class("od-btn-auto");
        fan_btn_auto.set_sensitive(false);
        fan_btn_auto.update_property(&[accessible::Property::Label(
            "Return both fans to firmware automatic control (pwm1_enable = 2)",
        )]);
        let fan_btn_full_speed = Button::with_label("Full Speed (pwm1_enable = 0)");
        fan_btn_full_speed.add_css_class("od-btn-danger");
        fan_btn_full_speed.set_sensitive(false);
        fan_btn_full_speed.update_property(&[accessible::Property::Label(
            "Request maximum fan speed (pwm1_enable = 0) with confirmation",
        )]);
        fan_btn_row.append(&fan_btn_auto);
        fan_btn_row.append(&fan_btn_full_speed);
        cool_box.append(&fan_btn_row);

        let cooling_status_banner = make_banner(
            "Manual PWM (pwm1_enable = 1), pwm1 sliders, custom fan curves, and per-fan independent controls are intentionally excluded.",
            "od-banner",
        );
        cool_box.append(&cooling_status_banner);

        let cooling_group = adw::PreferencesGroup::builder()
            .title("hwmon Fan &amp; PWM Telemetry")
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
        stack.add_named(&cool_page, Some("cooling"));

        // 4. Battery
        let (bat_page, bat_box) =
            make_page("Battery", "Dynamic /sys/class/power_supply/* telemetry");
        let battery_group = adw::PreferencesGroup::builder()
            .title("Power Supply &amp; Cycle-Count Honesty")
            .build();
        bat_box.append(&battery_group);
        let bat_limits_group = adw::PreferencesGroup::builder()
            .title("Excluded Charge Controls")
            .build();
        add_row(
            &bat_limits_group,
            "Battery Charge Threshold / Limit",
            "Unavailable — no supported mainline hp_wmi interface detected on observed 8C78.",
        );
        add_row(
            &bat_limits_group,
            "Adaptive Battery Optimizer Switching",
            "Excluded — firmware-managed BIOS feature; no documented Linux write interface.",
        );
        bat_box.append(&bat_limits_group);
        stack.add_named(&bat_page, Some("battery"));

        // 5. GPU
        let (gpu_page, gpu_box) = make_page(
            "GPU",
            "Read-only nvidia-smi inspection (no fake load from P0; no silent wattage clamping)",
        );
        let gpu_group = adw::PreferencesGroup::builder()
            .title("Graphics Adapter")
            .build();
        gpu_box.append(&gpu_group);
        stack.add_named(&gpu_page, Some("gpu"));

        // 6. Hardware
        let (hw_page, hw_box) = make_page(
            "Hardware",
            "DMI identity, detected interfaces, supported controls, and excluded features",
        );
        let hardware_group = adw::PreferencesGroup::builder()
            .title("Detected Interfaces &amp; Sensors")
            .build();
        hw_box.append(&hardware_group);

        let scope_group = adw::PreferencesGroup::builder()
            .title("Control Scope (Initial HP OMEN 8C78 Edition)")
            .build();
        add_row(
            &scope_group,
            "Implemented (8C78 Only, via Polkit)",
            "Platform profile (Eco / Balanced / Performance) and shared fan mode (Auto=2 / Full Speed=0).",
        );
        add_row(
            &scope_group,
            "Explicitly Excluded",
            "Manual PWM (1), custom fan curves, per-fan control, battery charge thresholds, Adaptive Battery Optimizer switching, keyboard RGB, GPU MUX, CPU/GPU power limits, raw EC writes.",
        );
        hw_box.append(&scope_group);
        stack.add_named(&hw_page, Some("hardware"));

        // 7. Diagnostics
        let (diag_page, diag_box) = make_page(
            "Diagnostics",
            "Full 10-state capability matrix, controller conflict audit, and redacted JSON export",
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
        let controllers_group = adw::PreferencesGroup::builder()
            .title("External Controller Conflict Audit")
            .build();
        diag_box.append(&controllers_group);
        let diagnostics_group = adw::PreferencesGroup::builder()
            .title("Capability Matrix")
            .build();
        diag_box.append(&diagnostics_group);
        stack.add_named(&diag_page, Some("diagnostics"));

        // 8. Settings
        let (set_page, set_box) = make_page(
            "Settings",
            "Monitoring preferences and safety policy (no automatic hardware writes on startup)",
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
        let worker_cfg = Rc::clone(&worker);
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
            worker_cfg.set_poll_interval_ms(new_settings.clamped_poll_interval_ms());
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
            "Startup Behavior",
            "Read-only monitoring only — zero automatic hardware writes on startup or installation.",
        );
        add_row(
            &set_group,
            "Privilege Mode",
            "Unprivileged desktop user; writes invoke /usr/libexec/omendeck-privileged-helper via pkexec / Polkit.",
        );
        add_row(
            &set_group,
            "Raw EC / WMI / OHMAN",
            "Zero raw EC writes, zero WMI mailbox commands, zero /dev/ohman-wmi access.",
        );
        add_row(
            &set_group,
            "License",
            "MIT (zero GPL code copied; zero custom DKMS; Raido Dex branding).",
        );
        set_box.append(&set_group);
        stack.add_named(&set_page, Some("settings"));

        // Wire profile button clicks (non-blocking helper requests; UI never assumes success).
        let profile_buttons = [
            (perf_btn_eco.clone(), PlatformProfileOption::Eco),
            (perf_btn_balanced.clone(), PlatformProfileOption::Balanced),
            (
                perf_btn_performance.clone(),
                PlatformProfileOption::Performance,
            ),
        ];
        for (btn, option) in profile_buttons {
            let snap_ref = Rc::clone(&latest_snapshot);
            let worker_ref = Rc::clone(&worker);
            let inflight = Rc::clone(&control_in_flight);
            let status_lbl = perf_status_banner.clone();
            let b_eco = perf_btn_eco.clone();
            let b_bal = perf_btn_balanced.clone();
            let b_perf = perf_btn_performance.clone();
            let f_auto = fan_btn_auto.clone();
            let f_max = fan_btn_full_speed.clone();
            btn.connect_clicked(move |_| {
                if inflight.get() {
                    return;
                }
                let expected_current = snap_ref
                    .borrow()
                    .as_ref()
                    .and_then(preferred_profile)
                    .and_then(|p| p.current.clone());
                let provider = snap_ref
                    .borrow()
                    .as_ref()
                    .and_then(preferred_profile)
                    .map(|p| p.source_path.trim_start_matches('/').to_string());
                let req = HelperRequest::SetPlatformProfile {
                    provider,
                    value: option,
                    expected_current,
                };
                if worker_ref.send_control(req) {
                    inflight.set(true);
                    b_eco.set_sensitive(false);
                    b_bal.set_sensitive(false);
                    b_perf.set_sensitive(false);
                    f_auto.set_sensitive(false);
                    f_max.set_sensitive(false);
                    set_banner(
                        &status_lbl,
                        &format!(
                            "Requesting {} ({}) via Polkit — awaiting authentication and hardware readback...",
                            option.display_label(),
                            option.as_kernel_str()
                        ),
                        "od-banner",
                    );
                }
            });
        }

        // Wire acknowledgement checkbox to refresh fan buttons strictly from snapshot eligibility.
        {
            let snap_ref = Rc::clone(&latest_snapshot);
            let inflight = Rc::clone(&control_in_flight);
            let b_auto = fan_btn_auto.clone();
            let b_max = fan_btn_full_speed.clone();
            let ack = cooling_ack_check.clone();
            cooling_ack_check.connect_toggled(move |chk| {
                let guard = snap_ref.borrow();
                let Some(snap) = guard.as_ref() else {
                    b_auto.set_sensitive(false);
                    b_max.set_sensitive(false);
                    return;
                };
                let can_act = can_enable_fan_buttons(snap, chk.is_active(), inflight.get());
                b_auto.set_sensitive(can_act);
                b_max.set_sensitive(can_act);
                let _ = ack.is_active();
            });
        }

        // Wire Auto (pwm1_enable = 2) button directly — safe return to firmware automatic control.
        {
            let snap_ref = Rc::clone(&latest_snapshot);
            let worker_ref = Rc::clone(&worker);
            let inflight = Rc::clone(&control_in_flight);
            let ack = cooling_ack_check.clone();
            let status_lbl = cooling_status_banner.clone();
            let b_eco = perf_btn_eco.clone();
            let b_bal = perf_btn_balanced.clone();
            let b_perf = perf_btn_performance.clone();
            let f_auto = fan_btn_auto.clone();
            let f_max = fan_btn_full_speed.clone();
            fan_btn_auto.connect_clicked(move |_| {
                if inflight.get() {
                    return;
                }
                let (hwmon_device, expected_raw) = {
                    let guard = snap_ref.borrow();
                    let Some(s) = guard.as_ref() else {
                        return;
                    };
                    (s.hp_hwmon_dir.clone(), s.pwm1_enable_raw.clone())
                };
                let req = HelperRequest::SetFanMode {
                    hwmon_device,
                    mode: FanMode::Auto,
                    expected_raw,
                    acknowledge_uncertain_controller: ack.is_active(),
                };
                if worker_ref.send_control(req) {
                    inflight.set(true);
                    b_eco.set_sensitive(false);
                    b_bal.set_sensitive(false);
                    b_perf.set_sensitive(false);
                    f_auto.set_sensitive(false);
                    f_max.set_sensitive(false);
                    set_banner(
                        &status_lbl,
                        "Requesting Auto fan mode (pwm1_enable = 2) via Polkit — awaiting authentication and readback...",
                        "od-banner",
                    );
                }
            });
        }

        // Wire Full Speed (pwm1_enable = 0) with explicit confirmation warning modal.
        {
            let parent = parent_window.clone();
            let snap_ref = Rc::clone(&latest_snapshot);
            let worker_ref = Rc::clone(&worker);
            let inflight = Rc::clone(&control_in_flight);
            let ack = cooling_ack_check.clone();
            let status_lbl = cooling_status_banner.clone();
            let b_eco = perf_btn_eco.clone();
            let b_bal = perf_btn_balanced.clone();
            let b_perf = perf_btn_performance.clone();
            let f_auto = fan_btn_auto.clone();
            let f_max = fan_btn_full_speed.clone();
            fan_btn_full_speed.connect_clicked(move |_| {
                if inflight.get() {
                    return;
                }
                show_full_speed_confirm_dialog(
                    &parent,
                    Rc::clone(&snap_ref),
                    Rc::clone(&worker_ref),
                    Rc::clone(&inflight),
                    ack.clone(),
                    status_lbl.clone(),
                    b_eco.clone(),
                    b_bal.clone(),
                    b_perf.clone(),
                    f_auto.clone(),
                    f_max.clone(),
                );
            });
        }

        Self {
            toast_overlay: toast_overlay.clone(),
            overview_banner,
            overview_conflict_banner,
            kpi_cpu,
            kpi_gpu,
            kpi_mem,
            kpi_profile,
            kpi_fans,
            kpi_battery,
            cpu_chart,
            perf_status_banner,
            perf_manager_banner,
            perf_btn_eco,
            perf_btn_balanced,
            perf_btn_performance,
            perf_group: DynamicGroup::new(perf_group),
            fan1_card,
            fan2_card,
            pwm_card,
            cooling_conflict_banner,
            cooling_ack_check,
            cooling_status_banner,
            fan_btn_auto,
            fan_btn_full_speed,
            cooling_group: DynamicGroup::new(cooling_group),
            fan_chart,
            battery_group: DynamicGroup::new(battery_group),
            gpu_group: DynamicGroup::new(gpu_group),
            hardware_group: DynamicGroup::new(hardware_group),
            controllers_group: DynamicGroup::new(controllers_group),
            diagnostics_group: DynamicGroup::new(diagnostics_group),
            latest_snapshot,
            control_in_flight,
            stale_shown: Cell::new(false),
        }
    }

    pub fn handle_control_response(&self, resp: &HelperResponse) {
        self.control_in_flight.set(false);
        let css = if resp.ok {
            "od-banner-ok"
        } else {
            "od-banner-danger"
        };
        if resp.action == "set_platform_profile" {
            let text = match &resp.readback {
                Some(rb) if resp.ok => format!("{} (readback: {rb})", resp.message),
                Some(rb) => format!("{} (observed state: {rb})", resp.message),
                None => resp.message.clone(),
            };
            set_banner(&self.perf_status_banner, &text, css);
        } else {
            let text = match &resp.readback {
                Some(rb) if resp.ok => format!("{} (pwm1_enable readback: {rb})", resp.message),
                Some(rb) => format!("{} (observed pwm1_enable: {rb})", resp.message),
                None => resp.message.clone(),
            };
            set_banner(&self.cooling_status_banner, &text, css);
        }
        self.toast_overlay.add_toast(adw::Toast::new(&resp.message));
        // Re-sync button enablement from last snapshot until immediate refresh arrives.
        let snap_opt = self.latest_snapshot.borrow().clone();
        if let Some(snap) = snap_opt {
            self.sync_control_buttons(&snap);
        }
    }

    pub fn is_full_speed_active(&self) -> bool {
        self.latest_snapshot
            .borrow()
            .as_ref()
            .and_then(|s| s.pwm1_enable_raw.as_deref())
            .is_some_and(|r| r.trim() == "0")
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
            "Board {board} — {} | Privileged writes gated strictly to HP OMEN 8C78 via Polkit.",
            snap.board_classification.label()
        );
        self.overview_banner.set_text(&banner_text);

        // Overview conflict / active Full Speed banner
        let full_speed_active = snap.pwm1_enable_raw.as_deref().map(str::trim) == Some("0");
        match snap.controller_audit.fan_status() {
            ControllerConflictStatus::ActiveFanConflict => {
                let names: Vec<&str> = snap
                    .controller_audit
                    .active_fan_controllers()
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect();
                set_banner(
                    &self.overview_conflict_banner,
                    &format!(
                        "Active competing fan controller detected: {}. Fan writes are blocked — only one controller should actively manage this laptop at a time.",
                        names.join(", ")
                    ),
                    "od-banner-danger",
                );
                self.overview_conflict_banner.set_visible(true);
            }
            ControllerConflictStatus::UncertainPresence => {
                let names: Vec<&str> = snap
                    .controller_audit
                    .uncertain_fan_controllers()
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect();
                set_banner(
                    &self.overview_conflict_banner,
                    &format!(
                        "Potential external fan controller present ({}). Confirm it is inactive on the Cooling tab before changing fan mode.",
                        names.join(", ")
                    ),
                    "od-banner-warn",
                );
                self.overview_conflict_banner.set_visible(true);
            }
            ControllerConflictStatus::Clear if full_speed_active => {
                set_banner(
                    &self.overview_conflict_banner,
                    "Full Speed fan mode is ACTIVE (pwm1_enable = 0). Closing or crashing this app does not automatically restore Auto — select Return to Auto on the Cooling tab when finished.",
                    "od-banner-warn",
                );
                self.overview_conflict_banner.set_visible(true);
            }
            ControllerConflictStatus::Clear => {
                self.overview_conflict_banner.set_visible(false);
            }
        }

        // KPI Cards (Overview)
        let cpu_temp = snap
            .cpu
            .package_temp_c
            .map(|t| format!("{t:.0} °C"))
            .unwrap_or_else(|| "—".to_string());
        let cpu_use = snap
            .cpu
            .usage_percent
            .map(|u| format!("Usage: {u:.1}%"))
            .unwrap_or_else(|| "Usage: pending 2nd sample".to_string());
        self.kpi_cpu.set(&cpu_temp, &cpu_use);

        if let Some(g) = &snap.gpu {
            let gt = g
                .temperature_c
                .map(|t| format!("{t:.0} °C"))
                .unwrap_or_else(|| "N/A".to_string());
            let gu = g
                .utilization_percent
                .map(|u| format!("{u:.0}%"))
                .unwrap_or_else(|| "N/A".to_string());
            let gp = g
                .power_draw_w
                .map(|w| format!("{w:.1} W"))
                .unwrap_or_else(|| "Unavailable".to_string());
            self.kpi_gpu.set(&gt, &format!("Load: {gu} | Power: {gp}"));
        } else {
            self.kpi_gpu.set("N/A", "nvidia-smi unavailable");
        }

        let mem_pct = snap
            .memory
            .used_percent()
            .map(|p| format!("{p:.1}%"))
            .unwrap_or_else(|| "N/A".to_string());
        let mem_detail = match (snap.memory.used_kib(), snap.memory.total_kib) {
            (Some(used), Some(total)) => format!(
                "{:.1} / {:.1} GiB",
                used as f64 / 1_048_576.0,
                total as f64 / 1_048_576.0
            ),
            _ => "Unavailable".to_string(),
        };
        self.kpi_mem.set(&mem_pct, &mem_detail);

        if let Some(prof) = preferred_profile(snap) {
            let cur_lbl = prof
                .current
                .as_deref()
                .and_then(PlatformProfileOption::from_kernel_str)
                .map(|o| o.display_label().to_string())
                .or_else(|| prof.current.clone())
                .unwrap_or_else(|| "Unavailable".to_string());
            self.kpi_profile.set(
                &cur_lbl,
                prof.provider_name
                    .as_deref()
                    .unwrap_or(&prof.interface_kind),
            );
        } else {
            self.kpi_profile.set("N/A", "No provider detected");
        }

        let (f1_reading, f2_reading) = find_hp_fans(snap);
        let f1_short = f1_reading
            .map(short_fan_label)
            .unwrap_or_else(|| "N/A".to_string());
        let f2_short = f2_reading
            .map(short_fan_label)
            .unwrap_or_else(|| "N/A".to_string());
        let pwm_short = snap
            .pwm1_enable_raw
            .as_deref()
            .map(|r| match FanMode::from_pwm1_enable_raw(r) {
                Some(m) => format!("Mode: {} ({r})", m.display_label()),
                None => format!("pwm1_enable: {r}"),
            })
            .unwrap_or_else(|| "pwm1_enable: N/A".to_string());
        self.kpi_fans
            .set(&format!("{f1_short} / {f2_short}"), &pwm_short);

        if let Some(b) = snap.batteries.first() {
            let cap = b
                .capacity_percent
                .map(|c| format!("{c}%"))
                .unwrap_or_else(|| "N/A".to_string());
            let health = b
                .health_percent
                .map(|h| format!("Est. {h:.1}%"))
                .unwrap_or_else(|| "Health N/A".to_string());
            let st = b.status.as_deref().unwrap_or("unknown");
            self.kpi_battery.set(&cap, &format!("{st} | {health}"));
        } else {
            self.kpi_battery.set("None", "No battery present");
        }

        if let Some(pct) = snap.cpu.usage_percent {
            self.cpu_chart.push(pct);
        }

        // Performance tab
        let prof_managers = snap.controller_audit.profile_managers();
        if !prof_managers.is_empty() {
            let names: Vec<&str> = prof_managers.iter().map(|c| c.name.as_str()).collect();
            set_banner(
                &self.perf_manager_banner,
                &format!(
                    "External profile manager active/detected ({}). It may update platform_profile concurrently; OmenDeck Linux never stops or modifies other services.",
                    names.join(", ")
                ),
                "od-banner-warn",
            );
            self.perf_manager_banner.set_visible(true);
        } else {
            self.perf_manager_banner.set_visible(false);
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
                        "Provider: {} | Current: {} | Choices: {} | Source: {}",
                        p.provider_name.as_deref().unwrap_or("unknown"),
                        p.current.as_deref().unwrap_or("unavailable"),
                        p.choices.join(", "),
                        p.source_path
                    ),
                );
            }
        }
        self.perf_group
            .add_row("Control Gate", &snap.profile_control_reason);

        // Cooling tab
        self.fan1_card.set(
            &f1_reading
                .map(|r| r.to_string())
                .unwrap_or_else(|| "Unavailable".to_string()),
            "hp / fan1_input",
        );
        self.fan2_card.set(
            &f2_reading
                .map(|r| r.to_string())
                .unwrap_or_else(|| "Unavailable".to_string()),
            "hp / fan2_input",
        );
        match snap.pwm1_enable_raw.as_deref() {
            Some(raw) => {
                let mode_text = match FanMode::from_pwm1_enable_raw(raw) {
                    Some(m) => format!("{} (raw {raw})", m.display_label()),
                    None => format!("Raw {raw} (unresolved)"),
                };
                self.pwm_card
                    .set(&mode_text, "Shared control for both fans together");
            }
            None => self.pwm_card.set("Unavailable", "hp/pwm1_enable missing"),
        }

        match snap.controller_audit.fan_status() {
            ControllerConflictStatus::ActiveFanConflict => {
                let names: Vec<&str> = snap
                    .controller_audit
                    .active_fan_controllers()
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect();
                set_banner(
                    &self.cooling_conflict_banner,
                    &format!(
                        "Fan writes BLOCKED: active competing controller detected ({}). Stop it manually if you wish to use OmenDeck Linux. Only one fan controller should actively manage this laptop at a time.",
                        names.join(", ")
                    ),
                    "od-banner-danger",
                );
                self.cooling_conflict_banner.set_visible(true);
                self.cooling_ack_check.set_visible(false);
            }
            ControllerConflictStatus::UncertainPresence => {
                let names: Vec<&str> = snap
                    .controller_audit
                    .uncertain_fan_controllers()
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect();
                set_banner(
                    &self.cooling_conflict_banner,
                    &format!(
                        "Warning: potential external controller indicator detected ({}). Active state could not be conclusively confirmed (OmenDeck Linux never accesses /dev/ohman-wmi). Check the acknowledgement box below before changing fan mode.",
                        names.join(", ")
                    ),
                    "od-banner-warn",
                );
                self.cooling_conflict_banner.set_visible(true);
                self.cooling_ack_check.set_visible(true);
            }
            ControllerConflictStatus::Clear => {
                self.cooling_conflict_banner.set_visible(false);
                self.cooling_ack_check.set_visible(false);
                self.cooling_ack_check.set_active(false);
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
                let mode_desc = FanMode::from_pwm1_enable_raw(&s.raw_value)
                    .map(|m| format!("Raw value: {} ({})", s.raw_value, m.display_label()))
                    .unwrap_or_else(|| {
                        format!("Raw value: {} (Observed, unresolved)", s.raw_value)
                    });
                self.cooling_group
                    .add_row(&format!("{} / pwm1_enable", s.device_name), &mode_desc);
            }
        }
        if !any_fan {
            self.cooling_group
                .add_row("Fan RPM", "Unavailable — no fan*_input attributes");
        }
        self.cooling_group
            .add_row("Control Gate", &snap.fan_control_reason);
        if let Some(rpm) = chart_rpm {
            self.fan_chart.push(rpm as f64);
        }

        if full_speed_active && !self.control_in_flight.get() {
            set_banner(
                &self.cooling_status_banner,
                "Full Speed is ACTIVE (pwm1_enable = 0). Both fans may run loudly; hp-wmi does not revert on app close or crash. Click Return to Auto (pwm1_enable = 2) when done.",
                "od-banner-warn",
            );
        }

        self.sync_control_buttons(snap);

        // Battery tab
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
                let cap_detail = format!(
                    "Now: {} | Full: {} | Design: {} | Voltage: {}",
                    b.energy_now_wh
                        .map(|v| format!("{v:.2} Wh"))
                        .unwrap_or_else(|| "N/A".to_string()),
                    b.energy_full_wh
                        .map(|v| format!("{v:.2} Wh"))
                        .unwrap_or_else(|| "N/A".to_string()),
                    b.energy_full_design_wh
                        .map(|v| format!("{v:.2} Wh"))
                        .unwrap_or_else(|| "N/A".to_string()),
                    b.voltage_v
                        .map(|v| format!("{v:.3} V"))
                        .unwrap_or_else(|| "N/A".to_string()),
                );
                self.battery_group
                    .add_row(&format!("{} / Capacity & Voltage", b.name), &cap_detail);
                if let Some(note) = &b.cycle_count_note {
                    self.battery_group
                        .add_row(&format!("{} / Cycle Count Note", b.name), note);
                }
            }
        }

        // GPU tab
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
                "VRAM (Used / Total)",
                &match (g.memory_used_mib, g.memory_total_mib) {
                    (Some(u), Some(t)) => format!("{u} / {t} MiB"),
                    _ => "Unavailable".to_string(),
                },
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

        // Hardware tab
        self.hardware_group.clear();
        self.hardware_group.add_row(
            "DMI Board / Vendor / BIOS",
            &format!(
                "{} / {} / {}",
                snap.identity.board_name.as_deref().unwrap_or("Unavailable"),
                snap.identity.sys_vendor.as_deref().unwrap_or("Unavailable"),
                snap.identity
                    .bios_version
                    .as_deref()
                    .unwrap_or("Unavailable"),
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

        // Diagnostics tab — controller audit + capability matrix
        self.controllers_group.clear();
        if snap.controller_audit.controllers.is_empty() {
            self.controllers_group.add_row(
                "External Controllers",
                "Clear — no conflicting fan controllers or profile managers detected.",
            );
        } else {
            for c in &snap.controller_audit.controllers {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&c.name))
                    .subtitle(glib::markup_escape_text(&format!(
                        "{} ({})",
                        c.detail, c.source
                    )))
                    .build();
                let badge = Label::new(Some(match c.state {
                    omendeck_core::ControllerState::Active => "Active",
                    omendeck_core::ControllerState::Uncertain => "Uncertain",
                }));
                badge.set_valign(Align::Center);
                badge.add_css_class(match (c.kind, c.state) {
                    (
                        omendeck_core::ControllerKind::FanController,
                        omendeck_core::ControllerState::Active,
                    ) => "od-badge-err",
                    _ => "od-badge-warn",
                });
                row.add_suffix(&badge);
                self.controllers_group.add_widget(row.upcast());
            }
        }

        self.diagnostics_group.clear();
        for entry in snap.capabilities.iter() {
            let badge_class = match entry.status {
                CapabilityStatus::SupportedVerified => "od-badge-ok",
                CapabilityStatus::SupportedUnverified => "od-badge-ok",
                CapabilityStatus::ReadOnly => "od-badge-ro",
                CapabilityStatus::ObservedUnresolved | CapabilityStatus::PartiallyReported => {
                    "od-badge-warn"
                }
                CapabilityStatus::DisabledBySafety => "od-badge-safe",
                CapabilityStatus::Error | CapabilityStatus::PermissionDenied => "od-badge-err",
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

    fn sync_control_buttons(&self, snap: &HardwareSnapshot) {
        let inflight = self.control_in_flight.get();
        let prof = preferred_profile(snap);
        let choices = prof.map(|p| p.choices.as_slice()).unwrap_or(&[]);
        let current = prof
            .and_then(|p| p.current.as_deref())
            .and_then(PlatformProfileOption::from_kernel_str);

        for (btn, opt) in [
            (&self.perf_btn_eco, PlatformProfileOption::Eco),
            (&self.perf_btn_balanced, PlatformProfileOption::Balanced),
            (
                &self.perf_btn_performance,
                PlatformProfileOption::Performance,
            ),
        ] {
            let offered = choices.iter().any(|c| c == opt.as_kernel_str());
            btn.set_visible(offered || snap.platform_profiles.is_empty());
            btn.set_sensitive(!inflight && snap.profile_control_eligible && offered);
            if current == Some(opt) {
                btn.add_css_class("od-seg-btn-active");
            } else {
                btn.remove_css_class("od-seg-btn-active");
            }
        }

        let fan_enabled =
            can_enable_fan_buttons(snap, self.cooling_ack_check.is_active(), inflight);
        self.fan_btn_auto.set_sensitive(fan_enabled);
        self.fan_btn_full_speed.set_sensitive(fan_enabled);

        match snap
            .pwm1_enable_raw
            .as_deref()
            .and_then(FanMode::from_pwm1_enable_raw)
        {
            Some(FanMode::Auto) => {
                self.fan_btn_auto.add_css_class("od-seg-btn-active");
                self.fan_btn_full_speed
                    .remove_css_class("od-seg-btn-active");
            }
            Some(FanMode::FullSpeed) => {
                self.fan_btn_full_speed.add_css_class("od-seg-btn-active");
                self.fan_btn_auto.remove_css_class("od-seg-btn-active");
            }
            None => {
                self.fan_btn_auto.remove_css_class("od-seg-btn-active");
                self.fan_btn_full_speed
                    .remove_css_class("od-seg-btn-active");
            }
        }
    }
}

fn preferred_profile(snap: &HardwareSnapshot) -> Option<&omendeck_core::PlatformProfileInfo> {
    snap.platform_profiles
        .iter()
        .find(|p| {
            !p.deprecated_interface
                && p.provider_name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case("hp-wmi"))
        })
        .or_else(|| {
            snap.platform_profiles
                .iter()
                .find(|p| !p.deprecated_interface)
        })
        .or_else(|| snap.platform_profiles.first())
}

fn find_hp_fans(snap: &HardwareSnapshot) -> (Option<FanReading>, Option<FanReading>) {
    let mut f1 = None;
    let mut f2 = None;
    for s in &snap.hwmon_sensors {
        if !s.device_name.eq_ignore_ascii_case("hp") {
            continue;
        }
        if s.attribute == "fan1_input" {
            f1 = s.fan_reading;
        } else if s.attribute == "fan2_input" {
            f2 = s.fan_reading;
        }
    }
    (f1, f2)
}

fn short_fan_label(reading: FanReading) -> String {
    match reading {
        FanReading::Rpm(r) => format!("{r}"),
        FanReading::UnverifiedZero => "Unverified".to_string(),
        FanReading::ConfirmedStopped => "0".to_string(),
        FanReading::Unavailable => "N/A".to_string(),
    }
}

fn can_enable_fan_buttons(snap: &HardwareSnapshot, acknowledged: bool, inflight: bool) -> bool {
    if inflight || !snap.fan_control_eligible {
        return false;
    }
    match snap.controller_audit.fan_status() {
        ControllerConflictStatus::Clear => true,
        ControllerConflictStatus::UncertainPresence => acknowledged,
        ControllerConflictStatus::ActiveFanConflict => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn show_full_speed_confirm_dialog(
    parent: &adw::ApplicationWindow,
    snap_ref: Rc<RefCell<Option<HardwareSnapshot>>>,
    worker_ref: Rc<TelemetryWorker>,
    inflight: Rc<Cell<bool>>,
    ack: CheckButton,
    status_lbl: Label,
    b_eco: Button,
    b_bal: Button,
    b_perf: Button,
    f_auto: Button,
    f_max: Button,
) {
    let dialog = Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Confirm Full Speed Fan Mode")
        .resizable(false)
        .default_width(440)
        .build();

    let vbox = GtkBox::new(Orientation::Vertical, 14);
    vbox.add_css_class("od-dialog-box");

    let heading = Label::new(Some("Switch both fans to Full Speed?"));
    heading.set_xalign(0.0);
    heading.add_css_class("title-3");
    vbox.append(&heading);

    let body = Label::new(Some(
        "This writes 0 to the shared hp/pwm1_enable interface via Polkit. Both CPU and GPU fans may run loudly at maximum speed until you select Return to Auto (pwm1_enable = 2). Do you want to continue?",
    ));
    body.set_wrap(true);
    body.set_wrap_mode(WrapMode::WordChar);
    body.set_xalign(0.0);
    body.add_css_class("dim-label");
    vbox.append(&body);

    let btn_box = GtkBox::new(Orientation::Horizontal, 10);
    btn_box.set_halign(Align::End);

    let cancel_btn = Button::with_label("Cancel");
    let confirm_btn = Button::with_label("Confirm Full Speed");
    confirm_btn.add_css_class("od-btn-danger");
    btn_box.append(&cancel_btn);
    btn_box.append(&confirm_btn);
    vbox.append(&btn_box);

    dialog.set_child(Some(&vbox));

    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| dlg_cancel.close());

    let dlg_ok = dialog.clone();
    confirm_btn.connect_clicked(move |_| {
        dlg_ok.close();
        if inflight.get() {
            return;
        }
        let (hwmon_device, expected_raw) = {
            let guard = snap_ref.borrow();
            let Some(s) = guard.as_ref() else {
                return;
            };
            (s.hp_hwmon_dir.clone(), s.pwm1_enable_raw.clone())
        };
        let req = HelperRequest::SetFanMode {
            hwmon_device,
            mode: FanMode::FullSpeed,
            expected_raw,
            acknowledge_uncertain_controller: ack.is_active(),
        };
        if worker_ref.send_control(req) {
            inflight.set(true);
            b_eco.set_sensitive(false);
            b_bal.set_sensitive(false);
            b_perf.set_sensitive(false);
            f_auto.set_sensitive(false);
            f_max.set_sensitive(false);
            set_banner(
                &status_lbl,
                "Requesting Full Speed fan mode (pwm1_enable = 0) via Polkit — awaiting authentication and readback...",
                "od-banner-warn",
            );
        }
    });

    dialog.present();
}

fn make_control_btn(label: &str, a11y: &str) -> Button {
    let btn = Button::with_label(label);
    btn.add_css_class("od-seg-btn");
    btn.set_sensitive(false);
    btn.update_property(&[accessible::Property::Label(a11y)]);
    btn
}

fn make_banner(text: &str, css_class: &str) -> Label {
    let lbl = Label::new(Some(text));
    lbl.set_wrap(true);
    lbl.set_wrap_mode(WrapMode::WordChar);
    lbl.set_xalign(0.0);
    lbl.add_css_class(css_class);
    lbl
}

fn set_banner(lbl: &Label, text: &str, css_class: &str) {
    for cls in [
        "od-banner",
        "od-banner-warn",
        "od-banner-danger",
        "od-banner-ok",
    ] {
        lbl.remove_css_class(cls);
    }
    lbl.add_css_class(css_class);
    lbl.set_text(text);
}

fn make_page(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox) {
    let vbox = GtkBox::new(Orientation::Vertical, 14);
    vbox.set_margin_top(20);
    vbox.set_margin_bottom(24);
    vbox.set_margin_start(20);
    vbox.set_margin_end(20);

    let heading = Label::new(Some(title));
    heading.set_xalign(0.0);
    heading.add_css_class("title-1");
    vbox.append(&heading);

    let sub = Label::new(Some(subtitle));
    sub.set_xalign(0.0);
    sub.set_wrap(true);
    sub.set_wrap_mode(WrapMode::WordChar);
    sub.add_css_class("dim-label");
    vbox.append(&sub);

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .vexpand(true)
        .hexpand(true)
        .child(&vbox)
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

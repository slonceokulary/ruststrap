use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{self, Align, Layout, RichText};

use crate::bootstrap::cleaner;
use crate::bootstrap::mods;
use crate::common::app::{self, FAST_FLAGS, REMOTE_DATA, SETTINGS, STATE};
use crate::common::settings::*;
use crate::common::utilities;
use crate::performance::optimizer::{self, RobloxProfile, RobloxTuning};
use crate::roblox::deployment;
use crate::roblox::distribution::{self, Distribution};
use crate::roblox::fastflags::RenderingMode;
use crate::roblox::global_settings::GLOBAL_SETTINGS;
use crate::ui::i18n::tr;
use crate::ui::theme::{self, icon};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Integrations,
    Performance,
    Behaviour,
    Deployment,
    Mods,
    FastFlags,
    GlobalSettings,
    Appearance,
    Shortcuts,
    About,
}

impl Page {
    const NAV: [Page; 9] = [
        Page::Integrations,
        Page::Performance,
        Page::Behaviour,
        Page::Deployment,
        Page::Mods,
        Page::FastFlags,
        Page::GlobalSettings,
        Page::Appearance,
        Page::Shortcuts,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::Integrations => "Integrations",
            Page::Performance => "Performance",
            Page::Behaviour => "Behaviour",
            Page::Deployment => "Deployment",
            Page::Mods => "Mods",
            Page::FastFlags => "Fast Flags",
            Page::GlobalSettings => "Global Settings",
            Page::Appearance => "Appearance",
            Page::Shortcuts => "Shortcuts",
            Page::About => "About",
        }
    }

    fn icon(self) -> theme::Icon {
        match self {
            Page::Integrations => icon::PLUG,
            Page::Performance => icon::SPEEDOMETER,
            Page::Behaviour => icon::SLIDERS,
            Page::Deployment => icon::CLOUD,
            Page::Mods => icon::LAYERS,
            Page::FastFlags => icon::FLAG,
            Page::GlobalSettings => icon::SETTINGS,
            Page::Appearance => icon::COLOR,
            Page::Shortcuts => icon::DESKTOP,
            Page::About => icon::INFO,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Page::Integrations => "Configure additional functionality to go alongside Roblox.",
            Page::Performance => {
                "Make Roblox run faster: graphics profiles, an FPS unlocker and Windows tweaks."
            }
            Page::Behaviour => "Configure what Ruststrap should do when launching.",
            Page::Deployment => "Choose which Roblox build you get and how it's installed.",
            Page::Mods => "Manage custom Roblox mods here.",
            Page::FastFlags => {
                "Control how specific Roblox engine parameters and features are configured."
            }
            Page::GlobalSettings => "Change Roblox's own in-game settings from outside the game.",
            Page::Appearance => "Configure how Ruststrap and Roblox look.",
            Page::Shortcuts => "Create shortcuts to quickly open Ruststrap and Roblox.",
            Page::About => "",
        }
    }

    fn keywords(self) -> &'static str {
        match self {
            Page::Integrations => "discord rich presence activity window borderless integration",
            Page::Performance => {
                "fps unlock potato graphics quality msaa texture mesh priority gpu power memory lag"
            }
            Page::Behaviour => "launch update matchmaking cleaner cache",
            Page::Deployment => "channel version reinstall distribution vng static",
            Page::Mods => "font cursor sounds avatar racing wheel pedals thrustmaster controller",
            Page::FastFlags => "fflag flag editor dpi",
            Page::GlobalSettings => "sensitivity transparency text size theme background",
            Page::Appearance => "theme dark light title icon",
            Page::Shortcuts => "desktop start menu",
            Page::About => "version license uninstall remove",
        }
    }

    fn key(self) -> String {
        format!("{self:?}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    None,
    LaunchRoblox { test_mode: bool },
}

type CleanerSizes = Arc<Mutex<Option<Vec<(String, u64)>>>>;

struct SettingsApp {
    page: Page,
    search: String,
    settings: Settings,
    tuning: RobloxTuning,
    mod_presets: std::collections::BTreeMap<String, String>,
    flag_filter: String,
    new_flag: (String, String),
    flag_rows: Vec<(String, String)>,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    test_mode: bool,
    snackbar: Option<(String, Instant)>,
    logo: Option<egui::TextureHandle>,
    close_action: Arc<Mutex<CloseAction>>,
    cleaner_sizes: CleanerSizes,
    cleaner_scan_started: bool,
    page_changed: Instant,
    potato_backup: Option<(RobloxTuning, Optimizations, bool)>,
    wheel: WheelPanel,
    channel_text: String,
    polished: bool,
    profile_name: String,
    game_place: String,
    jobs: std::sync::mpsc::Sender<String>,
    job_results: std::sync::mpsc::Receiver<String>,
    jobs_running: usize,
}

pub fn run() -> CloseAction {
    run_at(None)
}

pub fn run_at(start_page: Option<&str>) -> CloseAction {
    GLOBAL_SETTINGS.load();
    let close = Arc::new(Mutex::new(CloseAction::None));
    let state = STATE.snapshot();
    let preview_page = cfg!(debug_assertions)
        .then(|| std::env::var("RUSTSTRAP_PREVIEW_PAGE").ok())
        .flatten();
    let page = start_page
        .map(str::to_string)
        .or(preview_page)
        .or(state.last_page.clone())
        .as_deref()
        .and_then(|k| {
            Page::NAV
                .into_iter()
                .chain([Page::About])
                .find(|p| p.key() == k)
        })
        .unwrap_or(Page::Integrations);
    let settings = SETTINGS.snapshot();
    let (job_tx, job_rx) = std::sync::mpsc::channel::<String>();
    let app = SettingsApp {
        page,
        search: String::new(),
        channel_text: settings.channel.clone(),
        settings,
        tuning: RobloxTuning::current(),
        mod_presets: state.mod_presets.clone(),
        flag_filter: String::new(),
        new_flag: Default::default(),
        flag_rows: flag_rows(),
        desktop_shortcut: crate::bootstrap::installer::desktop_shortcut().exists(),
        start_menu_shortcut: crate::bootstrap::installer::start_menu_shortcut().exists(),
        test_mode: false,
        snackbar: None,
        logo: None,
        close_action: close.clone(),
        cleaner_sizes: Arc::new(Mutex::new(None)),
        cleaner_scan_started: false,
        page_changed: Instant::now(),
        potato_backup: None,
        wheel: WheelPanel::default(),
        polished: false,
        profile_name: String::new(),
        game_place: String::new(),
        jobs: job_tx,
        job_results: job_rx,
        jobs_running: 0,
    };
    let title = format!("{} {}", app::PROJECT_NAME, tr("Settings"));
    crate::ui::show(&title, [1000.0, 620.0], true, app);
    *close.lock().unwrap()
}

fn flag_rows() -> Vec<(String, String)> {
    FAST_FLAGS
        .all()
        .into_iter()
        .map(|(k, v)| {
            (
                k,
                v.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| v.to_string()),
            )
        })
        .collect()
}

fn combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> String,
) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .icon(theme::combo_icon)
        .selected_text(tr(&label(*value)).to_string())
        .width(220.0)
        .show_ui(ui, |ui| {
            for opt in options {
                changed |= ui.selectable_value(value, *opt, tr(&label(*opt))).changed();
            }
        });
    changed
}

const CONTENT_MAX_WIDTH: f32 = 860.0;

fn centered_column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let full = ui.available_width() - 14.0;
    let width = full.min(CONTENT_MAX_WIDTH);
    ui.horizontal_top(|ui| {
        ui.add_space(((full - width) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

#[derive(Default)]
struct WheelPanel {
    driver: Option<bool>,
    device: Option<crate::integrations::wheel::Device>,
    scanned: Option<Instant>,
    detect: Option<PedalDetect>,
}

struct PedalDetect {
    gas: bool,
    baseline: crate::integrations::wheel::Reading,
    started: Instant,
}

impl WheelPanel {
    fn refresh(&mut self, preferred: &str) {
        if self
            .scanned
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
            && self.device.is_some()
        {
            return;
        }
        if self
            .scanned
            .is_some_and(|t| t.elapsed() < Duration::from_millis(700))
        {
            return;
        }
        self.scanned = Some(Instant::now());
        #[cfg(debug_assertions)]
        if let Some(fake) = crate::integrations::wheel::preview_device() {
            self.device = Some(fake);
            return;
        }
        self.device =
            crate::integrations::wheel::pick(&crate::integrations::wheel::devices(), preferred);
    }
}

fn row(ui: &mut egui::Ui, title: &str, hint: &str, add: impl FnOnce(&mut egui::Ui)) {
    theme::option_card(ui, title, hint, add);
}

fn toggle(ui: &mut egui::Ui, title: &str, hint: &str, value: &mut bool) -> bool {
    let mut changed = false;
    theme::option_card(ui, title, hint, |ui| {
        changed = theme::toggle_switch(ui, value).changed()
    });
    changed
}

fn optional_slider<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    title: &str,
    hint: &str,
    value: &mut Option<T>,
    default: T,
    range: std::ops::RangeInclusive<T>,
) {
    theme::option_card(ui, title, hint, |ui| {
        let mut on = value.is_some();
        if theme::toggle_switch(ui, &mut on).changed() {
            *value = on.then_some(default);
        }
        if let Some(v) = value.as_mut() {
            ui.add_space(8.0);
            ui.add(egui::Slider::new(v, range));
        }
    });
}

fn icon_picker(
    ui: &mut egui::Ui,
    title: &str,
    id: &str,
    preset: &mut IconPreset,
    custom: &mut String,
) {
    let hint = if *preset == IconPreset::Custom && !custom.is_empty() {
        custom.clone()
    } else {
        "Pick a classic icon or your own .ico file.".to_string()
    };
    row(ui, title, &hint, |ui| {
        if *preset == IconPreset::Custom
            && theme::button(ui, "Browse").clicked()
            && let Some(f) = rfd::FileDialog::new()
                .add_filter("Icon", &["ico"])
                .pick_file()
        {
            *custom = f.to_string_lossy().into_owned();
        }
        combo(ui, id, preset, &IconPreset::ALL, |p| p.label().into());
    });
}

impl SettingsApp {
    fn snack(&mut self, msg: impl Into<String>) {
        self.snackbar = Some((msg.into(), Instant::now()));
    }

    fn save(&mut self) {
        let mut map = serde_json::Map::new();
        for (k, v) in &self.flag_rows {
            if !k.trim().is_empty() {
                map.insert(k.trim().to_string(), serde_json::Value::String(v.clone()));
            }
        }
        FAST_FLAGS.replace_all(map);
        self.tuning.apply();
        self.flag_rows = flag_rows();

        self.settings.channel = self.channel_text.trim().to_string();
        if self.settings.distributor_type != SETTINGS.get().distributor_type {
            distribution::set(self.settings.distributor_type);
            self.settings.roblox_domain = Distribution {
                kind: self.settings.distributor_type,
            }
            .roblox_domain()
            .into();
        }
        SETTINGS.set(self.settings.clone());
        SETTINGS.save();

        {
            let mut st = STATE.write();
            st.mod_presets = self.mod_presets.clone();
            st.last_page = Some(self.page.key());
        }
        STATE.save();
        mods::apply_presets();
        crate::performance::optimizer::save_roblox_tuning();
        crate::platform::registry::register_player();

        let exe = crate::common::paths::application();
        for (want, link) in [
            (
                self.desktop_shortcut,
                crate::bootstrap::installer::desktop_shortcut(),
            ),
            (
                self.start_menu_shortcut,
                crate::bootstrap::installer::start_menu_shortcut(),
            ),
        ] {
            if want && !link.exists() {
                crate::bootstrap::installer::create_shortcut(&exe, &link);
            } else if !want && link.exists() {
                let _ = std::fs::remove_file(&link);
            }
        }

        let nvidia = optimizer::wanted_nvidia_tweaks(&self.settings.optimizations);
        if optimizer::nvidia_available() && STATE.get().nvidia_applied != nvidia.arg() {
            let jobs = self.jobs.clone();
            self.jobs_running += 1;
            std::thread::spawn(move || {
                let msg = match optimizer::sync_nvidia(nvidia) {
                    Ok(_) => String::new(),
                    Err(e) => format!("NVIDIA: {e}"),
                };
                let _ = jobs.send(msg);
            });
        }

        let emoji = self.settings.emoji_font;
        let jobs = self.jobs.clone();
        self.jobs_running += 1;
        std::thread::spawn(move || {
            let msg = mods::apply_emoji(emoji)
                .err()
                .map(|e| format!("Emoji font: {e}"))
                .unwrap_or_default();
            let _ = jobs.send(msg);
        });
        self.snack("Settings saved!");
    }

    fn page_integrations(&mut self, ui: &mut egui::Ui) {
        let jobs = self.jobs.clone();
        let mut started_test = false;
        let s = &mut self.settings;
        theme::section(ui, "Activity tracking");
        toggle(
            ui,
            "Enable activity tracking",
            "Allows Ruststrap to detect what Roblox game you're playing. Certain features may require this.",
            &mut s.enable_activity_tracking,
        );
        ui.add_enabled_ui(s.enable_activity_tracking, |ui| {
            toggle(
                ui,
                "Don't exit to desktop app",
                "Closes Roblox when you leave a game, instead of going back to the Roblox app.",
                &mut s.use_disable_app_patch,
            );
        });

        theme::section(ui, "Discord Rich Presence");
        theme::hint(
            ui,
            "These features require activity tracking to be enabled and the Discord desktop app to be running.",
        );
        ui.add_space(4.0);
        ui.add_enabled_ui(s.enable_activity_tracking, |ui| {
            toggle(
                ui,
                "Show game activity",
                "The Roblox game you're playing will be shown on your Discord profile.",
                &mut s.use_discord_rich_presence,
            );
            ui.add_enabled_ui(s.use_discord_rich_presence, |ui| {
                row(
                    ui,
                    "Test Rich Presence",
                    "Shows a test activity on your Discord profile for 10 seconds and reports what Discord says.",
                    |ui| {
                        if theme::button(ui, "Test").clicked() {
                            started_test = true;
                            let jobs = jobs.clone();
                            std::thread::spawn(move || {
                                let _ = jobs.send(crate::integrations::rpc::test_presence());
                            });
                        }
                    },
                );
                row(
                    ui,
                    "Status display",
                    "What Discord shows next to your name in the member list.",
                    |ui| {
                        combo(
                            ui,
                            "statusdisplay",
                            &mut s.rich_presence_status_display,
                            &StatusDisplay::ALL,
                            |d| d.label().into(),
                        );
                    },
                );
                let mut show_buttons = !s.hide_rpc_buttons;
                if toggle(
                    ui,
                    "Allow activity joining",
                    "Shows a 'Join server' button so friends can join the server you're in.",
                    &mut show_buttons,
                ) {
                    s.hide_rpc_buttons = !show_buttons;
                }
                toggle(
                    ui,
                    "Show Roblox account",
                    "Your Roblox account's avatar and name will be shown on your Discord profile.",
                    &mut s.show_account_on_rich_presence,
                );
            });
        });

        ui.add_enabled_ui(s.enable_activity_tracking, |ui| {
            toggle(
                ui,
                "Query server location",
                "Shows where the server you joined is located (via rovalra.com), in a notification and the tray menu.",
                &mut s.show_server_details,
            );
            toggle(
                ui,
                "Let friends join through Discord",
                "Adds a Join button to your Discord profile that puts friends in your server.",
                &mut s.allow_discord_invites,
            );
        });

        theme::section(ui, "Window");
        toggle(
            ui,
            "Enable window tweaks",
            "Lets Ruststrap change the Roblox window's title, icon and border style.",
            &mut s.enable_window_manipulation,
        );
        ui.add_enabled_ui(s.enable_window_manipulation, |ui| {
            toggle(
                ui,
                "Fake borderless fullscreen",
                "Runs Roblox as a borderless window covering the screen, so alt-tab is instant.",
                &mut s.fake_borderless_fullscreen,
            );
        });

        theme::section(ui, "Custom integrations");
        theme::hint(
            ui,
            "Have other programs launch with Roblox automatically (an FPS overlay, a macro tool, ...).",
        );
        ui.add_space(4.0);
        let mut remove = None;
        for (i, integ) in s.custom_integrations.iter_mut().enumerate() {
            theme::content_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::semibold(
                        if integ.name.is_empty() {
                            "Unnamed"
                        } else {
                            &integ.name
                        },
                        15.0,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, "Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                });
                egui::Grid::new(("integ", i))
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(tr("Name"));
                        ui.add(theme::text_field(&mut integ.name).desired_width(360.0));
                        ui.end_row();
                        ui.label(tr("Application"));
                        ui.horizontal(|ui| {
                            ui.add(theme::text_field(&mut integ.location).desired_width(270.0));
                            if theme::button(ui, "Browse").clicked()
                                && let Some(f) = rfd::FileDialog::new().pick_file()
                            {
                                integ.location = f.to_string_lossy().into_owned();
                            }
                        });
                        ui.end_row();
                        ui.label(tr("Launch arguments"));
                        ui.add(theme::text_field(&mut integ.launch_args).desired_width(360.0));
                        ui.end_row();
                        ui.label(tr("Delay (ms)"));
                        ui.add(egui::DragValue::new(&mut integ.delay).range(0..=60_000));
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    theme::toggle_switch(ui, &mut integ.pre_launch);
                    ui.label(tr("Launch before Roblox"));
                    ui.add_space(16.0);
                    theme::toggle_switch(ui, &mut integ.auto_close);
                    ui.label(tr("Close when Roblox closes"));
                });
            });
        }
        if let Some(i) = remove {
            s.custom_integrations.remove(i);
        }
        if theme::button(ui, "New integration").clicked() {
            s.custom_integrations.push(CustomIntegration::default());
        }
        if started_test {
            self.jobs_running += 1;
        }
    }

    fn page_performance(&mut self, ui: &mut egui::Ui) {
        let mut potato = self.settings.optimizations.potato_mode;
        theme::feature_toggle(
            ui,
            icon::BOLT,
            "Potato mode",
            "Maximum FPS: lowest graphics Roblox allows plus every Windows tweak below",
            &mut potato,
        );
        ui.add_space(4.0);
        if potato != self.settings.optimizations.potato_mode {
            if potato {
                self.potato_backup = Some((
                    self.tuning.clone(),
                    self.settings.optimizations.clone(),
                    self.settings.enable_roblox_background_app,
                ));
                self.settings.enable_roblox_background_app = false;
                self.tuning =
                    RobloxTuning::for_profile(RobloxProfile::Potato, optimizer::MAX_FPS_CAP);
                let o = &mut self.settings.optimizations;
                o.process_priority = ProcessPriority::High;
                o.gpu_preference = GpuPreference::HighPerformance;
                o.disable_fullscreen_optimizations = true;
                o.windowed_game_optimizations = true;
                o.power_plan_boost = true;
                o.disable_power_throttling = true;
                o.disable_game_dvr = true;
                o.prefer_performance_cores = true;
                o.close_crash_handler = true;
                o.trim_memory_in_background = false;
                o.nvidia_tweaks = true;
                o.nvidia_remove_textures = true;
                o.potato_mode = true;
                self.snack("Potato mode on. Save to apply.");
            } else {
                match self.potato_backup.take() {
                    Some((tuning, mut opts, background_app)) => {
                        self.tuning = tuning;
                        self.settings.enable_roblox_background_app = background_app;
                        opts.potato_mode = false;
                        self.settings.optimizations = opts;
                    }
                    None => {
                        self.tuning = RobloxTuning::for_profile(RobloxProfile::Balanced, 0);
                        let threads = self.settings.optimizations.download_threads;
                        self.settings.optimizations = Optimizations {
                            download_threads: threads,
                            ..Default::default()
                        };
                    }
                }
                self.snack("Potato mode off. Save to apply.");
            }
        }

        theme::section(ui, "Profiles");
        theme::hint(
            ui,
            "One click sets every graphics option on this page. You can fine-tune afterwards.",
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for profile in RobloxProfile::ALL {
                if profile == RobloxProfile::Potato {
                    continue;
                }
                let resp = theme::button(ui, profile.label());
                if resp.on_hover_text(tr(profile.description())).clicked() {
                    self.tuning = RobloxTuning::for_profile(profile, self.tuning.fps_limit);
                    self.snack(format!(
                        "{}: {}",
                        tr(profile.label()),
                        tr("Profile selected. Save to apply.")
                    ));
                }
            }
        });

        theme::section(ui, "Framerate");
        let mut unlocked = self.tuning.fps_limit > 0;
        if toggle(
            ui,
            "Raise FPS cap",
            "Lifts Roblox's default 60 FPS cap using its own frame rate setting. Roblox's maximum is 240.",
            &mut unlocked,
        ) {
            self.tuning.fps_limit = if unlocked { optimizer::MAX_FPS_CAP } else { 0 };
        }
        if self.tuning.fps_limit > 0 {
            row(
                ui,
                "FPS cap",
                "Match your monitor's refresh rate for the smoothest result.",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.tuning.fps_limit)
                            .range(30..=optimizer::MAX_FPS_CAP)
                            .suffix(" FPS")
                            .clamp_existing_to_range(false)
                            .speed(1.0),
                    );
                    ui.add_space(4.0);
                    for preset in [240u32, 165, 144, 120] {
                        if ui
                            .add(
                                egui::Button::new(preset.to_string())
                                    .min_size(egui::vec2(44.0, 28.0)),
                            )
                            .clicked()
                        {
                            self.tuning.fps_limit = preset;
                        }
                    }
                },
            );
        }

        theme::section(ui, "Graphics");
        row(
            ui,
            "Graphics quality",
            "0 lets Roblox adjust it automatically. 1 is the lowest, 10 the highest.",
            |ui| {
                ui.add(egui::Slider::new(&mut self.tuning.graphics_level, 0..=10));
            },
        );
        row(
            ui,
            "Rendering API",
            "Direct3D 11 is the most compatible. Vulkan or OpenGL can be faster on some GPUs.",
            |ui| {
                combo(
                    ui,
                    "renderer",
                    &mut self.tuning.rendering_mode,
                    &RenderingMode::ALL,
                    |m| m.label().into(),
                );
            },
        );
        row(
            ui,
            "Anti-aliasing (MSAA)",
            "Off is one of the biggest framerate gains on weak GPUs.",
            |ui| {
                let opts = [None, Some(1u8), Some(2), Some(4)];
                combo(ui, "msaa", &mut self.tuning.msaa, &opts, |m| match m {
                    None => "Automatic".into(),
                    Some(1) => "Off".into(),
                    Some(n) => format!("{n}x"),
                });
            },
        );
        optional_slider(
            ui,
            "Render quality override",
            "Locks Roblox's render quality level (1 = lowest, 21 = highest) instead of letting it scale.",
            &mut self.tuning.render_quality,
            3,
            1..=21,
        );
        optional_slider(
            ui,
            "Mesh detail",
            "Lower values switch to simpler meshes sooner. Big win in detailed games.",
            &mut self.tuning.mesh_detail,
            1,
            0..=3,
        );
        optional_slider(
            ui,
            "Texture quality",
            "0 is blurriest, 3 is sharpest. Lower values use less video memory.",
            &mut self.tuning.texture_quality,
            1,
            0..=3,
        );
        toggle(
            ui,
            "Remove grass",
            "No terrain grass and no grass animation.",
            &mut self.tuning.remove_grass,
        );
        toggle(
            ui,
            "Grey sky",
            "Skips drawing the skybox.",
            &mut self.tuning.gray_sky,
        );
        toggle(
            ui,
            "Freeze lighting updates",
            "Stops Roblox recalculating voxel lighting. Saves CPU; moving lights and day/night may look wrong.",
            &mut self.tuning.pause_voxelizer,
        );
        toggle(
            ui,
            "Full resolution on scaled displays",
            "With Windows display scaling above 100%, renders at full native resolution. Looks sharper, costs FPS.",
            &mut self.tuning.native_resolution,
        );
        toggle(
            ui,
            "Reduced motion",
            "Fewer UI and camera animations.",
            &mut self.tuning.reduced_motion,
        );
        theme::hint(
            ui,
            "Every option here uses a Fast Flag on Roblox's official allowlist or Roblox's own settings file.",
        );

        theme::section(ui, "Windows tweaks while playing");
        let o = &mut self.settings.optimizations;
        row(
            ui,
            "CPU priority",
            "Gives Roblox CPU time before background apps.",
            |ui| {
                combo(
                    ui,
                    "prio",
                    &mut o.process_priority,
                    &ProcessPriority::ALL,
                    |p| p.label().into(),
                );
            },
        );
        row(
            ui,
            "Graphics card",
            "On laptops with two GPUs, makes Roblox use the dedicated one.",
            |ui| {
                combo(ui, "gpu", &mut o.gpu_preference, &GpuPreference::ALL, |p| {
                    p.label().into()
                });
            },
        );
        toggle(
            ui,
            "Prefer performance cores",
            "On CPUs with performance and efficiency cores, keeps Roblox on the fast cores.",
            &mut o.prefer_performance_cores,
        );
        toggle(
            ui,
            "Disable power throttling",
            "Stops Windows from slowing Roblox down (EcoQoS) when it isn't the focused window.",
            &mut o.disable_power_throttling,
        );
        toggle(
            ui,
            "Optimizations for windowed games",
            "Uses the faster flip-model presentation in windowed and borderless mode. Lower latency.",
            &mut o.windowed_game_optimizations,
        );
        toggle(
            ui,
            "Disable fullscreen optimizations",
            "Can reduce input lag and stutter in exclusive fullscreen on some PCs.",
            &mut o.disable_fullscreen_optimizations,
        );
        toggle(
            ui,
            "Best power plan while playing",
            "Switches to Ultimate or High performance while you play, and back when you're done.",
            &mut o.power_plan_boost,
        );
        toggle(
            ui,
            "Turn off Game Bar recording",
            "Disables Xbox Game Bar background recording and turns Game Mode on. Affects all games.",
            &mut o.disable_game_dvr,
        );
        toggle(
            ui,
            "Free memory in the background",
            "Trims Roblox's memory every 30 seconds while it isn't focused. Helps PCs with 8 GB of RAM.",
            &mut o.trim_memory_in_background,
        );
        toggle(
            ui,
            "Close Roblox crash handler",
            "Closes RobloxCrashHandler after launch to free some memory. Crash reports won't be sent.",
            &mut o.close_crash_handler,
        );

        theme::section(ui, "NVIDIA driver");
        let available = optimizer::nvidia_available();
        if !available {
            theme::hint(ui, "No NVIDIA graphics driver found on this PC.");
        }
        ui.add_enabled_ui(available, |ui| {
            let o = &mut self.settings.optimizations;
            toggle(
                ui,
                "NVIDIA performance profile",
                "Writes a driver profile for Roblox: maximum performance power mode, low latency, V-Sync off, high-performance texture filtering. Undone when turned off.",
                &mut o.nvidia_tweaks,
            );
            ui.add_enabled_ui(o.nvidia_tweaks, |ui| {
                toggle(
                    ui,
                    "Remove textures",
                    "Pushes the driver's texture LOD bias to the maximum, so most textures blur into flat colors, like competitive Fortnite configs.",
                    &mut o.nvidia_remove_textures,
                );
            });
        });

        theme::section(ui, "Faster updates");
        let o = &mut self.settings.optimizations;
        row(
            ui,
            "Parallel downloads",
            "How many Roblox packages download at the same time.",
            |ui| {
                ui.add(egui::Slider::new(&mut o.download_threads, 1..=16));
            },
        );
        toggle(
            ui,
            "Reuse unchanged files",
            "Links files that didn't change since the last Roblox version instead of extracting them again.",
            &mut o.reuse_unchanged_packages,
        );
    }

    fn page_behaviour(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        theme::section(ui, "Launching");
        toggle(
            ui,
            "Confirm launches",
            "Ask before launching Roblox again while it's already open.",
            &mut s.confirm_launches,
        );
        toggle(
            ui,
            "Automatically update Ruststrap",
            "Ruststrap will check for and install new versions when launching.",
            &mut s.check_for_updates,
        );
        toggle(
            ui,
            "Background updates",
            "Small Roblox updates install after you close Roblox instead of before you play.",
            &mut s.background_updates_enabled,
        );

        theme::section(ui, "Matchmaking");
        toggle(
            ui,
            "Better matchmaking",
            "Joins a server in the datacenter closest to you, using rovalra.com. Lower ping.",
            &mut s.enable_better_matchmaking,
        );
        ui.add_enabled_ui(s.enable_better_matchmaking, |ui| {
            toggle(
                ui,
                "Randomize server",
                "Picks a random server in the closest region instead of the first one.",
                &mut s.enable_better_matchmaking_randomization,
            );
        });

        theme::section(ui, "Cleaner");
        row(
            ui,
            "Delete old files",
            "Runs after Roblox closes. Removes files older than this from the folders below.",
            |ui| {
                combo(
                    ui,
                    "clean",
                    &mut s.cleaner_options,
                    &CleanerOptions::ALL,
                    |c| c.label().into(),
                );
            },
        );
        if !self.cleaner_scan_started {
            self.cleaner_scan_started = true;
            let slot = self.cleaner_sizes.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let sizes = cleaner::DIRECTORY_LABELS
                    .iter()
                    .map(|(k, _)| (k.to_string(), cleaner::total_size(k)))
                    .collect();
                *slot.lock().unwrap() = Some(sizes);
                ctx.request_repaint();
            });
        }
        let sizes = self.cleaner_sizes.lock().unwrap().clone();
        ui.add_enabled_ui(s.cleaner_options != CleanerOptions::Never, |ui| {
            for (key, label) in cleaner::DIRECTORY_LABELS {
                let size_text = match &sizes {
                    Some(list) => {
                        let size = list
                            .iter()
                            .find(|(k, _)| k == key)
                            .map(|(_, s)| *s)
                            .unwrap_or(0);
                        format!("{} {}", tr("Currently"), utilities::byte_size(size))
                    }
                    None => "Calculating size...".to_string(),
                };
                let mut on = s.cleaner_directories.iter().any(|d| d == key);
                if toggle(ui, label, &size_text, &mut on) {
                    s.cleaner_directories.retain(|d| d != key);
                    if on {
                        s.cleaner_directories.push(key.to_string());
                    }
                }
            }
        });
        if theme::button(ui, "Clean now").clicked() {
            SETTINGS.set(self.settings.clone());
            self.jobs_running += 1;
            let jobs = self.jobs.clone();
            std::thread::spawn(move || {
                cleaner::do_cleaning();
                let _ = jobs.send("Cleanup finished".into());
            });
        }
    }

    fn page_deployment(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        theme::section(ui, "Channel");
        row(
            ui,
            "Channel",
            "Roblox build channel. Leave as 'production' unless you know you need another.",
            |ui| {
                if theme::button(ui, "Reset").clicked() {
                    self.channel_text = deployment::DEFAULT_CHANNEL.into();
                }
                ui.add(theme::text_field(&mut self.channel_text).desired_width(180.0));
            },
        );
        row(
            ui,
            "Channel change action",
            "What to do when Roblox tries to move you to another channel.",
            |ui| {
                combo(
                    ui,
                    "ccm",
                    &mut s.channel_change_mode,
                    &[
                        ChannelChangeMode::Automatic,
                        ChannelChangeMode::Prompt,
                        ChannelChangeMode::Ignore,
                    ],
                    |m| match m {
                        ChannelChangeMode::Automatic => "Change automatically".into(),
                        ChannelChangeMode::Prompt => "Ask me".into(),
                        ChannelChangeMode::Ignore => "Don't change".into(),
                    },
                );
            },
        );
        row(
            ui,
            "Distribution",
            "Which Roblox distribution to install.",
            |ui| {
                combo(
                    ui,
                    "dist",
                    &mut s.distributor_type,
                    &[DistributorType::Global, DistributorType::VngGames],
                    |d| Distribution::label(d).into(),
                );
            },
        );

        toggle(
            ui,
            "Use my Roblox login for private channels",
            "Reads the Roblox app's saved login (only sent to roblox.com) so beta/private channels you're enrolled in work.",
            &mut s.allow_cookie_access,
        );

        theme::section(ui, "Installation");
        toggle(
            ui,
            "Static directory",
            "Always install Roblox to Versions\\WindowsPlayer (handy for firewall rules). Turns off file reuse.",
            &mut s.static_directory,
        );
        row(
            ui,
            "Reinstall Roblox",
            "Roblox will be fully reinstalled the next time you launch it.",
            |ui| {
                if theme::button(ui, "Reinstall on next launch").clicked() {
                    STATE.write().force_reinstall = true;
                    STATE.save();
                    self.snackbar = Some((
                        "Roblox will be reinstalled on next launch".into(),
                        Instant::now(),
                    ));
                }
            },
        );
    }

    fn page_mods(&mut self, ui: &mut egui::Ui) {
        row(
            ui,
            "Manage mods",
            "Files in the Modifications folder replace Roblox's files at the same path.",
            |ui| {
                if theme::primary_button(ui, "Open Mods Folder").clicked() {
                    let _ = std::fs::create_dir_all(crate::common::paths::modifications());
                    utilities::open_in_shell(
                        &crate::common::paths::modifications().to_string_lossy(),
                    );
                }
            },
        );

        theme::section(ui, "Presets");
        for preset in mods::PRESETS {
            let current = self.mod_presets.get(preset.key).cloned();
            if preset.variants.len() == 1 {
                let mut on = current.is_some();
                if toggle(ui, preset.label, preset.description, &mut on) {
                    if on {
                        self.mod_presets
                            .insert(preset.key.into(), preset.variants[0].0.into());
                    } else {
                        self.mod_presets.remove(preset.key);
                    }
                }
            } else {
                row(ui, preset.label, preset.description, |ui| {
                    let mut sel = current.clone();
                    let mut opts: Vec<Option<String>> = vec![None];
                    opts.extend(preset.variants.iter().map(|(v, _)| Some(v.to_string())));
                    let name = |o: &Option<String>| match o.as_deref() {
                        None => "Default".to_string(),
                        Some("From2006") => "2006".to_string(),
                        Some("From2013") => "2013".to_string(),
                        Some(v) => v.to_string(),
                    };
                    egui::ComboBox::from_id_salt(preset.key)
                        .icon(theme::combo_icon)
                        .selected_text(tr(&name(&sel)).to_string())
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for o in &opts {
                                ui.selectable_value(&mut sel, o.clone(), tr(&name(o)));
                            }
                        });
                    if sel != current {
                        match sel {
                            Some(v) => self.mod_presets.insert(preset.key.into(), v),
                            None => self.mod_presets.remove(preset.key),
                        };
                    }
                });
            }
        }

        row(
            ui,
            "Emoji type",
            "Replace Roblox's emoji font. Downloaded when you save.",
            |ui| {
                combo(
                    ui,
                    "emoji",
                    &mut self.settings.emoji_font,
                    &EmojiType::ALL,
                    |e| e.label().into(),
                );
            },
        );

        theme::section(ui, "Miscellaneous");
        let has_font = crate::common::paths::custom_font().exists();
        row(
            ui,
            "Custom font",
            "Replace the font used across all of Roblox. Must be a TTF, OTF or TTC file.",
            |ui| {
                if has_font {
                    if theme::button(ui, "Remove applied font").clicked() {
                        mods::remove_custom_font();
                    }
                } else if theme::button(ui, "Choose font...").clicked()
                    && let Some(f) = rfd::FileDialog::new()
                        .add_filter("Font files", &["ttf", "otf", "ttc"])
                        .pick_file()
                {
                    match mods::set_custom_font(&f) {
                        Ok(()) => self.snackbar = Some(("Font applied".into(), Instant::now())),
                        Err(e) => crate::platform::win::error(&e),
                    }
                }
            },
        );

        self.section_racing_wheel(ui);
    }

    fn section_racing_wheel(&mut self, ui: &mut egui::Ui) {
        use crate::integrations::wheel;
        theme::section(ui, "Racing wheel");
        theme::hint(
            ui,
            "Drive in Roblox with a racing wheel and pedals. Made for the Thrustmaster TX and works with most wheels. Nothing extra to install.",
        );
        ui.add_space(6.0);
        toggle(
            ui,
            "Use a racing wheel",
            "Active whenever Roblox is running.",
            &mut self.settings.racing_wheel.enabled,
        );
        #[cfg(debug_assertions)]
        if std::env::var_os("RUSTSTRAP_PREVIEW_WHEEL").is_some()
            && self.settings.racing_wheel.gas.is_none()
        {
            self.settings.racing_wheel.enabled = true;
            self.settings.racing_wheel.gas = Some(wheel::Pedal {
                axis: 1,
                rest: 65535,
                pressed: 0,
            });
        }
        if !self.settings.racing_wheel.enabled {
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        self.wheel.refresh(&self.settings.racing_wheel.device_name);

        let driver = *self
            .wheel
            .driver
            .get_or_insert_with(wheel::driver_installed);
        let mut recheck = false;
        row(
            ui,
            "Smooth analog steering (optional)",
            if driver {
                "ViGEmBus is installed, so the wheel works as an Xbox controller with smooth steering and pedals."
            } else {
                "Works without it: the wheel drives with the W, A, S and D keys. Install the free ViGEmBus driver for smoother analog steering."
            },
            |ui| {
                if driver {
                    icon::show(ui, icon::CHECK, 20.0, theme::EMBER);
                } else {
                    if theme::button(ui, "Check again").clicked() {
                        recheck = true;
                    }
                    ui.add_space(8.0);
                    if theme::primary_button(ui, "Download").clicked() {
                        utilities::open_url(wheel::VIGEMBUS_URL);
                    }
                }
            },
        );
        if recheck {
            self.wheel.driver = None;
        }

        let device = self.wheel.device.clone();
        let reading = device.as_ref().and_then(wheel::read);
        row(
            ui,
            "Wheel",
            match &device {
                Some(d) => d.name.as_str(),
                None => "No wheel found. Plug it in and install the Thrustmaster drivers.",
            },
            |ui| {
                if device.is_some() {
                    icon::show(ui, icon::CHECK, 20.0, theme::EMBER);
                }
            },
        );
        let (Some(device), Some(reading)) = (device, reading) else {
            return;
        };

        if let Some(detect) = &self.wheel.detect
            && let Some(found) = wheel::detect_pedal(
                &detect.baseline,
                &reading,
                &device,
                self.settings.racing_wheel.steering_axis,
            )
        {
            let w = &mut self.settings.racing_wheel;
            if detect.gas {
                w.gas = Some(found);
            } else {
                w.brake = Some(found);
            }
            w.device_name = device.name.clone();
            self.wheel.detect = None;
            self.snack(format!(
                "{} {}",
                tr("Pedal set to axis"),
                wheel::AXIS_NAMES[found.axis as usize]
            ));
        }
        if self
            .wheel
            .detect
            .as_ref()
            .is_some_and(|d| d.started.elapsed() > Duration::from_secs(20))
        {
            self.wheel.detect = None;
        }

        let pad = wheel::map(&reading, &device, &self.settings.racing_wheel);
        theme::content_card(ui, |ui| {
            let p = theme::palette(ui.ctx());
            for (label, value, centered) in [
                ("Steering", pad.thumb_lx as f32 / i16::MAX as f32, true),
                ("Gas", pad.right_trigger as f32 / 255.0, false),
                ("Brake", pad.left_trigger as f32 / 255.0, false),
            ] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [90.0, 20.0],
                        egui::Label::new(
                            RichText::new(tr(label)).size(13.0).color(p.text_secondary),
                        ),
                    );
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 10.0),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(rect, 5.0, p.control);
                    let fill = if centered {
                        let mid = rect.center().x;
                        let end = mid + value * rect.width() / 2.0;
                        egui::Rect::from_x_y_ranges(mid.min(end)..=mid.max(end), rect.y_range())
                    } else {
                        egui::Rect::from_min_size(
                            rect.min,
                            egui::vec2(rect.width() * value, rect.height()),
                        )
                    };
                    if fill.width() > 0.5 {
                        painter.rect_filled(fill, 5.0, theme::RUST);
                    }
                    if centered {
                        painter.line_segment(
                            [rect.center_top(), rect.center_bottom()],
                            egui::Stroke::new(1.0, p.text_tertiary),
                        );
                    }
                });
                ui.add_space(4.0);
            }
        });

        for gas in [true, false] {
            let current = if gas {
                self.settings.racing_wheel.gas
            } else {
                self.settings.racing_wheel.brake
            };
            let detecting = self.wheel.detect.as_ref().is_some_and(|d| d.gas == gas);
            let title = if gas { "Gas pedal" } else { "Brake pedal" };
            let description = if detecting {
                if gas {
                    tr("Press the gas pedal all the way down now.").to_string()
                } else {
                    tr("Press the brake pedal all the way down now.").to_string()
                }
            } else {
                match current {
                    Some(p) => format!(
                        "{} {}",
                        tr("Set to axis"),
                        wheel::AXIS_NAMES[p.axis as usize]
                    ),
                    None => tr("Not set up yet. Press Set up, then press the pedal.").to_string(),
                }
            };
            let mut start = false;
            let mut cancel = false;
            row(ui, title, &description, |ui| {
                if detecting {
                    cancel = theme::button(ui, "Cancel").clicked();
                } else {
                    start = theme::primary_button(ui, "Set up").clicked();
                }
            });
            if start {
                self.wheel.detect = Some(PedalDetect {
                    gas,
                    baseline: reading,
                    started: Instant::now(),
                });
            }
            if cancel {
                self.wheel.detect = None;
            }
        }

        let w = &mut self.settings.racing_wheel;
        row(
            ui,
            "Steering sensitivity",
            "How far you turn the wheel for full steering in Roblox. Lower means less turning.",
            |ui| {
                ui.add(
                    egui::Slider::new(&mut w.full_lock_percent, 10..=100)
                        .suffix(tr("% of rotation")),
                );
            },
        );
        theme::hint(
            ui,
            if driver {
                "Wheel buttons 1 to 10 work as A, B, X, Y, LB, RB, Back, Start, LS and RS. The D-pad stays the D-pad. Set the wheel's rotation in the Thrustmaster Control Panel."
            } else {
                "Wheel buttons 1 to 6 press Space, E, F, R, Q and Shift. Keys are only pressed while Roblox is the active window. Set the wheel's rotation in the Thrustmaster Control Panel."
            },
        );
    }

    fn page_fastflags(&mut self, ui: &mut egui::Ui) {
        if REMOTE_DATA.get().kill_flags {
            theme::info_bar(ui, "Fast Flags are temporarily disabled for safety.");
        }
        toggle(
            ui,
            "Allow Ruststrap to manage Fast Flags",
            "Disabling this will prevent anything configured here from being applied to Roblox.",
            &mut self.settings.use_fast_flag_manager,
        );
        let mut dpi = FAST_FLAGS.get_preset("Rendering.DisableScaling").as_deref() == Some("True");
        if toggle(
            ui,
            "Preserve rendering quality with display scaling",
            "Roblox renders at native resolution even with Windows display scaling.",
            &mut dpi,
        ) {
            FAST_FLAGS.set_preset("Rendering.DisableScaling", dpi.then(|| "True".into()));
            self.flag_rows = flag_rows();
        }

        theme::section(ui, "Profiles");
        theme::hint(
            ui,
            "Save your current flags under a name and switch between sets.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                theme::text_field(&mut self.profile_name)
                    .hint_text(tr("Profile name"))
                    .desired_width(260.0),
            );
            if theme::primary_button(ui, "Save profile").clicked() {
                let flags: serde_json::Map<String, serde_json::Value> = self
                    .flag_rows
                    .iter()
                    .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                    .collect();
                match crate::roblox::fastflags::profiles::save(&self.profile_name, &flags) {
                    Ok(name) => {
                        self.snackbar = Some((format!("Saved profile '{name}'"), Instant::now()))
                    }
                    Err(e) => crate::platform::win::error(&e),
                }
            }
        });
        for name in crate::roblox::fastflags::profiles::list() {
            row(ui, &name, "", |ui| {
                if theme::button(ui, "Delete").clicked() {
                    crate::roblox::fastflags::profiles::delete(&name);
                }
                if theme::button(ui, "Load").clicked()
                    && let Some(map) = crate::roblox::fastflags::profiles::load(&name)
                {
                    self.flag_rows = map
                        .into_iter()
                        .map(|(k, v)| {
                            let v = v
                                .as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| v.to_string());
                            (k, v)
                        })
                        .collect();
                    self.snackbar =
                        Some((format!("Loaded '{name}'. Save to apply."), Instant::now()));
                }
            });
        }

        theme::section(ui, "Fast Flag Editor");
        theme::hint(
            ui,
            "Use with caution. Roblox ignores flags that aren't on its allowlist. Performance options are on the Performance page.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                theme::text_field(&mut self.new_flag.0)
                    .hint_text(tr("Name"))
                    .desired_width(300.0),
            );
            ui.add(
                theme::text_field(&mut self.new_flag.1)
                    .hint_text(tr("Value"))
                    .desired_width(140.0),
            );
            if theme::primary_button(ui, "Add").clicked() && !self.new_flag.0.trim().is_empty() {
                let (k, v) = std::mem::take(&mut self.new_flag);
                self.flag_rows.retain(|(rk, _)| rk != k.trim());
                self.flag_rows.push((k.trim().to_string(), v));
            }
            if theme::button(ui, "Import JSON").clicked()
                && let Some(f) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                && let Ok(text) = std::fs::read_to_string(f)
            {
                match serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text) {
                    Ok(map) => {
                        for (k, v) in map {
                            let v = v
                                .as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| v.to_string());
                            self.flag_rows.retain(|(rk, _)| *rk != k);
                            self.flag_rows.push((k, v));
                        }
                    }
                    Err(e) => {
                        crate::platform::win::error(&format!("That isn't a valid JSON object: {e}"))
                    }
                }
            }
            if theme::button(ui, "Copy JSON").clicked() {
                let map: serde_json::Map<String, serde_json::Value> = self
                    .flag_rows
                    .iter()
                    .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                    .collect();
                ui.ctx()
                    .copy_text(serde_json::to_string_pretty(&map).unwrap_or_default());
                self.snackbar = Some(("Copied to clipboard".into(), Instant::now()));
            }
        });
        ui.add_space(4.0);
        ui.add(
            theme::text_field(&mut self.flag_filter)
                .hint_text(tr("Filter flags"))
                .desired_width(300.0),
        );
        ui.add_space(6.0);

        let filter = self.flag_filter.to_ascii_lowercase();
        let mut remove = None;
        theme::content_card(ui, |ui| {
            if self.flag_rows.is_empty() {
                theme::hint(ui, "No Fast Flags configured.");
                return;
            }
            egui::Grid::new("flags")
                .striped(true)
                .num_columns(3)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.label(theme::semibold(tr("Name"), 14.0));
                    ui.label(theme::semibold(tr("Value"), 14.0));
                    ui.label("");
                    ui.end_row();
                    for (i, (k, v)) in self.flag_rows.iter_mut().enumerate() {
                        if !filter.is_empty() && !k.to_ascii_lowercase().contains(&filter) {
                            continue;
                        }
                        ui.label(k.as_str());
                        ui.add(theme::text_field(v).desired_width(180.0));
                        let (r, resp) =
                            ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                        let c = if resp.hovered() {
                            theme::palette(ui.ctx()).text
                        } else {
                            theme::palette(ui.ctx()).text_secondary
                        };
                        icon::paint(ui, icon::TRASH, r.center(), 16.0, c);
                        if resp.clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(i) = remove {
            self.flag_rows.remove(i);
        }
    }

    fn page_global_settings(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        theme::section(ui, "Roblox app");
        row(
            ui,
            "Roblox theme",
            "Forces the Roblox app into light or dark mode.",
            |ui| {
                combo(
                    ui,
                    "rtheme",
                    &mut s.roblox_theme,
                    &[RobloxTheme::Default, RobloxTheme::Dark, RobloxTheme::Light],
                    |t| format!("{t:?}"),
                );
            },
        );
        toggle(
            ui,
            "Allow Roblox to run in the background",
            "Roblox's tray icon and launch at startup. Turning this off saves memory and speeds up boot.",
            &mut s.enable_roblox_background_app,
        );
        toggle(
            ui,
            "Use the game's language",
            "Launches Roblox in the language the game you're joining asks for.",
            &mut s.force_roblox_language,
        );

        theme::section(ui, "In-game settings");
        if !GLOBAL_SETTINGS.loaded() {
            theme::hint(
                ui,
                "Roblox's settings file doesn't exist yet. Launch Roblox once first.",
            );
            return;
        }
        let mut sens: f32 = GLOBAL_SETTINGS
            .get("User.MouseSensitivity")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        row(
            ui,
            "Camera sensitivity",
            "How fast the camera turns with your mouse.",
            |ui| {
                if ui
                    .add(egui::Slider::new(&mut sens, 0.1..=4.0).step_by(0.01))
                    .changed()
                {
                    GLOBAL_SETTINGS.set("User.MouseSensitivity", format!("{sens:.2}"));
                }
            },
        );
        let mut transparency: f32 = GLOBAL_SETTINGS
            .get("UI.Transparency")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        row(
            ui,
            "UI transparency",
            "How see-through menu backgrounds are.",
            |ui| {
                if ui
                    .add(egui::Slider::new(&mut transparency, 0.0..=1.0).step_by(0.1))
                    .changed()
                {
                    GLOBAL_SETTINGS.set("UI.Transparency", format!("{transparency:.1}"));
                }
            },
        );
        let mut size: u8 = GLOBAL_SETTINGS
            .get("UI.FontSize")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        row(ui, "Text size", "Size of text in Roblox's menus.", |ui| {
            if ui.add(egui::Slider::new(&mut size, 1..=4)).changed() {
                GLOBAL_SETTINGS.set("UI.FontSize", size);
            }
        });
        let mut ro = GLOBAL_SETTINGS.read_only();
        if toggle(
            ui,
            "Read-only",
            "Prevents Roblox from changing these settings in-game.",
            &mut ro,
        ) {
            GLOBAL_SETTINGS.set_read_only(ro);
        }
    }

    fn page_appearance(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        theme::section(ui, "Ruststrap");
        row(
            ui,
            "Language",
            "The language Ruststrap's windows use.",
            |ui| {
                let current = if s.language == "system" {
                    tr("System default").to_string()
                } else {
                    crate::ui::i18n::LANGUAGES
                        .iter()
                        .find(|l| l.code == s.language)
                        .map(|l| l.name.to_string())
                        .unwrap_or_else(|| "English".into())
                };
                let mut picked = None;
                egui::ComboBox::from_id_salt("language")
                    .icon(theme::combo_icon)
                    .selected_text(current)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(s.language == "system", tr("System default"))
                            .clicked()
                        {
                            picked = Some("system".to_string());
                        }
                        for lang in crate::ui::i18n::LANGUAGES {
                            if ui
                                .selectable_label(s.language == lang.code, lang.name)
                                .clicked()
                            {
                                picked = Some(lang.code.to_string());
                            }
                        }
                    });
                if let Some(code) = picked {
                    s.language = code;
                    crate::ui::i18n::set_language(&s.language);
                }
            },
        );
        row(
            ui,
            "Theme",
            "Light or dark theme for Ruststrap's windows.",
            |ui| {
                if combo(
                    ui,
                    "uitheme",
                    &mut s.theme,
                    &[UiTheme::Dark, UiTheme::Light],
                    |t| format!("{t:?}"),
                ) {
                    theme::apply(ui.ctx(), s.theme);
                }
            },
        );
        row(
            ui,
            "Bootstrapper title",
            "Shown on the window while Roblox is starting.",
            |ui| {
                ui.add(theme::text_field(&mut s.bootstrapper_title).desired_width(220.0));
            },
        );

        theme::section(ui, "Roblox");
        theme::hint(
            ui,
            "These need 'Enable window tweaks' on the Integrations page.",
        );
        ui.add_space(4.0);
        row(
            ui,
            "Window title",
            "The title of the Roblox window.",
            |ui| {
                ui.add(theme::text_field(&mut s.roblox_title).desired_width(220.0));
            },
        );
        icon_picker(
            ui,
            "Window icon",
            "roblox_icon",
            &mut s.roblox_icon,
            &mut s.roblox_icon_custom_location,
        );

        theme::section(ui, "Launch window");
        icon_picker(
            ui,
            "Launch window icon",
            "boot_icon",
            &mut s.bootstrapper_icon,
            &mut s.bootstrapper_icon_custom_location,
        );
    }

    fn page_shortcuts(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "General");
        toggle(
            ui,
            "Desktop icon",
            "A Ruststrap shortcut on your desktop.",
            &mut self.desktop_shortcut,
        );
        toggle(
            ui,
            "Start menu icon",
            "A Ruststrap shortcut in the Start menu.",
            &mut self.start_menu_shortcut,
        );
        theme::section(ui, "Game shortcuts");
        row(
            ui,
            "Create a game shortcut",
            "Puts a desktop shortcut that launches straight into a game. Enter its place ID (the number in the game's URL).",
            |ui| {
                if theme::primary_button(ui, "Create").clicked() {
                    match self.game_place.trim().parse::<i64>() {
                        Ok(id) => {
                            self.jobs_running += 1;
                            let jobs = self.jobs.clone();
                            std::thread::spawn(move || {
                                let msg = match crate::integrations::game_shortcut::create(id) {
                                    Ok(name) => format!("Created a shortcut for {name}"),
                                    Err(e) => format!("Couldn't create the shortcut: {e:#}"),
                                };
                                let _ = jobs.send(msg);
                            });
                        }
                        Err(_) => crate::platform::win::error("Enter a place ID, e.g. 1818."),
                    }
                }
                ui.add(
                    theme::text_field(&mut self.game_place)
                        .hint_text(tr("Place ID"))
                        .desired_width(140.0),
                );
            },
        );

        theme::section(ui, "Folders");
        row(
            ui,
            "Ruststrap folder",
            &crate::common::paths::base().to_string_lossy(),
            |ui| {
                if theme::button(ui, "Open").clicked() {
                    utilities::open_in_shell(&crate::common::paths::base().to_string_lossy());
                }
            },
        );
    }

    fn page_about(&mut self, ui: &mut egui::Ui) {
        let logo = self.logo.clone();
        theme::content_card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                if let Some(l) = &logo {
                    ui.add(egui::Image::new(l).fit_to_exact_size(egui::vec2(88.0, 88.0)));
                }
                ui.add_space(6.0);
                ui.label(theme::semibold(app::PROJECT_NAME, 26.0));
                ui.label(
                    RichText::new(format!("{} {}", tr("Version"), app::VERSION))
                        .color(theme::palette(ui.ctx()).text_secondary),
                );
                ui.add_space(2.0);
                ui.label(tr(
                    "A Rust rewrite of Fishstrap, which is a fork of Bloxstrap.",
                ));
                ui.add_space(4.0);
            });
        });
        row(
            ui,
            "GitHub repository",
            "Source code, releases and documentation.",
            |ui| {
                if theme::button(ui, "Open").clicked() {
                    utilities::open_url(&format!("https://github.com/{}", app::PROJECT_REPOSITORY));
                }
            },
        );
        row(
            ui,
            "Report an issue",
            "Something not working? Let us know.",
            |ui| {
                if theme::button(ui, "Open").clicked() {
                    utilities::open_url(app::PROJECT_SUPPORT_LINK);
                }
            },
        );
        theme::section(ui, "Uninstall");
        row(
            ui,
            "Uninstall Ruststrap",
            "Removes Ruststrap and hands Roblox links back to the official launcher. You can keep your settings and mods.",
            |ui| {
                if theme::button(ui, "Uninstall").clicked() {
                    let exe = crate::common::paths::application();
                    let exe = if exe.exists() {
                        exe
                    } else {
                        crate::common::paths::process()
                    };
                    if std::process::Command::new(exe)
                        .arg("-uninstall")
                        .spawn()
                        .is_ok()
                    {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            },
        );

        theme::section(ui, "Licenses");
        theme::hint(
            ui,
            "Ruststrap is MIT licensed. Based on Fishstrap (MIT) and Bloxstrap (MIT).",
        );
        theme::hint(ui, "Ruststrap is not affiliated with Roblox Corporation.");
    }

    fn matches_search(&self, page: Page) -> bool {
        let q = self.search.trim().to_ascii_lowercase();
        q.is_empty()
            || page.title().to_ascii_lowercase().contains(&q)
            || page.keywords().contains(&q)
    }
}

impl crate::ui::App for SettingsApp {
    fn ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        if !self.polished {
            self.polished = theme::polish_native_window(self.settings.theme == UiTheme::Dark);
        }
        let logo = self
            .logo
            .get_or_insert_with(|| theme::logo_texture(&ctx))
            .clone();
        let p = theme::palette(&ctx);

        theme::title_bar(
            root,
            &format!("{} {}", app::PROJECT_NAME, tr("Settings")),
            &logo,
            true,
        );

        egui::Panel::bottom("actions")
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin { left: 14, right: 14, top: 10, bottom: 10 })
                    .stroke(egui::Stroke::new(1.0, p.divider)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    theme::toggle_switch(ui, &mut self.test_mode)
                        .on_hover_text(tr("Launches Roblox, then reopens settings when it closes so you can try changes quickly."));
                    ui.add_space(4.0);
                    ui.label(tr("Test mode"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, "Close").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if theme::primary_button(ui, "Save").clicked() {
                            self.save();
                        }
                        if theme::primary_button(ui, "Save and launch").clicked() {
                            self.save();
                            *self.close_action.lock().unwrap() = CloseAction::LaunchRoblox { test_mode: self.test_mode };
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });

        egui::Panel::left("nav")
            .exact_size(262.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 12,
                        bottom: 12,
                    }),
            )
            .show(root, |ui| {
                theme::search_box(ui, &mut self.search, 238.0);
                ui.add_space(8.0);
                let mut clicked = None;
                for page in Page::NAV {
                    if !self.matches_search(page) {
                        continue;
                    }
                    let resp = theme::nav_item(ui, page.icon(), page.title(), self.page == page);
                    if resp.clicked() {
                        clicked = Some(page);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let resp = theme::nav_item(
                        ui,
                        Page::About.icon(),
                        Page::About.title(),
                        self.page == Page::About,
                    );
                    if resp.clicked() {
                        clicked = Some(Page::About);
                    }
                });
                if let Some(page) = clicked
                    && page != self.page
                {
                    self.page = page;
                    self.page_changed = Instant::now();
                }
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.background)
                    .inner_margin(egui::Margin {
                        left: 4,
                        right: 0,
                        top: 8,
                        bottom: 0,
                    }),
            )
            .show(root, |ui| {
                let remote = REMOTE_DATA.get();
                if remote.alert_enabled && !remote.alert_content.is_empty() {
                    ui.add_space(4.0);
                    ui.scope(|ui| {
                        ui.set_max_width(ui.available_width() - 14.0);
                        theme::info_bar(ui, &remote.alert_content);
                    });
                }
                centered_column(ui, |ui| {
                    ui.label(theme::semibold(tr(self.page.title()), 28.0).color(p.text));
                });
                ui.add_space(4.0);
                let mut scroll = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .id_salt(self.page.key());
                #[cfg(debug_assertions)]
                if let Some(offset) = std::env::var("RUSTSTRAP_PREVIEW_SCROLL")
                    .ok()
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                scroll.show(ui, |ui| {
                    centered_column(ui, |ui| {
                        theme::fade_in(ui, self.page_changed);
                        let desc = self.page.description();
                        if !desc.is_empty() {
                            ui.label(RichText::new(tr(desc)).size(14.0).color(p.text_secondary));
                        }
                        match self.page {
                            Page::Integrations => self.page_integrations(ui),
                            Page::Performance => self.page_performance(ui),
                            Page::Behaviour => self.page_behaviour(ui),
                            Page::Deployment => self.page_deployment(ui),
                            Page::Mods => self.page_mods(ui),
                            Page::FastFlags => self.page_fastflags(ui),
                            Page::GlobalSettings => self.page_global_settings(ui),
                            Page::Appearance => self.page_appearance(ui),
                            Page::Shortcuts => self.page_shortcuts(ui),
                            Page::About => self.page_about(ui),
                        }
                        ui.add_space(14.0);
                    })
                });
            });

        while let Ok(msg) = self.job_results.try_recv() {
            self.jobs_running = self.jobs_running.saturating_sub(1);
            if msg == "Cleanup finished" {
                *self.cleaner_sizes.lock().unwrap() = None;
                self.cleaner_scan_started = false;
            }
            if !msg.is_empty() {
                self.snackbar = Some((msg, Instant::now()));
            }
        }
        if self.jobs_running > 0 {
            ctx.request_repaint_after(Duration::from_millis(300));
        }

        if let Some((msg, at)) = self.snackbar.clone() {
            let age = at.elapsed().as_secs_f32();
            if age < 3.0 {
                let shown = theme::ease_out(age / 0.22) * theme::ease_out((3.0 - age) / 0.3);
                egui::Area::new(egui::Id::unique("snackbar"))
                    .order(egui::Order::Foreground)
                    .anchor(
                        egui::Align2::CENTER_BOTTOM,
                        egui::vec2(0.0, -56.0 - 12.0 * shown),
                    )
                    .show(&ctx, |ui| {
                        ui.multiply_opacity(shown);
                        egui::Frame::NONE
                            .fill(p.card)
                            .stroke(egui::Stroke::new(1.0, p.control_stroke))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 20,
                                top: 12,
                                bottom: 12,
                            })
                            .shadow(egui::Shadow {
                                offset: [0, 4],
                                blur: 16,
                                spread: 0,
                                color: egui::Color32::from_black_alpha(90),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    icon::show(ui, icon::CHECK, 18.0, theme::EMBER);
                                    ui.add_space(4.0);
                                    ui.label(theme::semibold(tr(&msg), 14.0));
                                });
                            });
                    });
                if age < 0.25 || age > 2.65 {
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f32(2.65 - age));
                }
            } else {
                self.snackbar = None;
            }
        }

        theme::resize_handles(&ctx);
    }
}

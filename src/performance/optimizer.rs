use std::path::Path;
use std::time::{Duration, Instant};

use crate::common::app::{FAST_FLAGS, SETTINGS, STATE};
use crate::common::settings::{GpuPreference, ProcessPriority};
use crate::platform::registry;
use crate::platform::win;
use crate::roblox::fastflags::RenderingMode;
use crate::roblox::global_settings::GLOBAL_SETTINGS;

pub const MAX_FPS_CAP: u32 = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RobloxProfile {
    Potato,
    Performance,
    Balanced,
    Quality,
    RobloxDefault,
}

impl RobloxProfile {
    pub const ALL: [RobloxProfile; 5] = [
        Self::Potato,
        Self::Performance,
        Self::Balanced,
        Self::Quality,
        Self::RobloxDefault,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Potato => "Potato",
            Self::Performance => "Max FPS",
            Self::Balanced => "Balanced",
            Self::Quality => "Quality",
            Self::RobloxDefault => "Roblox default",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Potato => {
                "Everything at the minimum: graphics level 1, lowest meshes and textures, no anti-aliasing, no grass, grey sky, frozen lighting updates, lower render resolution on scaled displays, 240 FPS cap."
            }
            Self::Performance => {
                "Graphics level 1, no anti-aliasing, low meshes, no grass, grey sky, frozen lighting updates, 240 FPS cap. Textures stay readable."
            }
            Self::Balanced => {
                "Graphics level 5 with Roblox's own anti-aliasing and medium mesh detail."
            }
            Self::Quality => "Graphics level 10, 4x MSAA, full-detail meshes and textures.",
            Self::RobloxDefault => "Removes every graphics override Ruststrap set.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RobloxTuning {
    pub fps_limit: u32,
    pub graphics_level: u8,
    pub msaa: Option<u8>,
    pub render_quality: Option<u8>,
    pub mesh_detail: Option<i32>,
    pub texture_quality: Option<u8>,
    pub remove_grass: bool,
    pub gray_sky: bool,
    pub pause_voxelizer: bool,
    pub native_resolution: bool,
    pub reduced_motion: bool,
    pub rendering_mode: RenderingMode,
}

impl RobloxTuning {
    pub fn for_profile(profile: RobloxProfile, keep_fps: u32) -> Self {
        let max_cap = if keep_fps == 0 { MAX_FPS_CAP } else { keep_fps };
        match profile {
            RobloxProfile::Potato => Self {
                fps_limit: max_cap,
                graphics_level: 1,
                msaa: Some(1),
                render_quality: Some(1),
                mesh_detail: Some(0),
                texture_quality: Some(0),
                remove_grass: true,
                gray_sky: true,
                pause_voxelizer: true,
                native_resolution: false,
                reduced_motion: true,
                rendering_mode: RenderingMode::D3D11,
            },
            RobloxProfile::Performance => Self {
                fps_limit: max_cap,
                graphics_level: 1,
                msaa: Some(1),
                render_quality: Some(3),
                mesh_detail: Some(1),
                texture_quality: None,
                remove_grass: true,
                gray_sky: true,
                pause_voxelizer: true,
                native_resolution: false,
                reduced_motion: false,
                rendering_mode: RenderingMode::D3D11,
            },
            RobloxProfile::Balanced => Self {
                fps_limit: keep_fps,
                graphics_level: 5,
                msaa: None,
                render_quality: None,
                mesh_detail: Some(2),
                texture_quality: None,
                remove_grass: false,
                gray_sky: false,
                pause_voxelizer: false,
                native_resolution: false,
                reduced_motion: false,
                rendering_mode: RenderingMode::Default,
            },
            RobloxProfile::Quality => Self {
                fps_limit: keep_fps,
                graphics_level: 10,
                msaa: Some(4),
                render_quality: None,
                mesh_detail: Some(3),
                texture_quality: Some(3),
                remove_grass: false,
                gray_sky: false,
                pause_voxelizer: false,
                native_resolution: true,
                reduced_motion: false,
                rendering_mode: RenderingMode::Default,
            },
            RobloxProfile::RobloxDefault => Self {
                fps_limit: 0,
                graphics_level: 0,
                msaa: None,
                render_quality: None,
                mesh_detail: None,
                texture_quality: None,
                remove_grass: false,
                gray_sky: false,
                pause_voxelizer: false,
                native_resolution: false,
                reduced_motion: false,
                rendering_mode: RenderingMode::Default,
            },
        }
    }

    pub fn current() -> Self {
        let ff = &*FAST_FLAGS;
        let num = |p: &str| ff.get_preset(p).and_then(|v| v.parse::<i64>().ok());
        let is_true = |p: &str| {
            ff.get_preset(p)
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        };
        Self {
            fps_limit: GLOBAL_SETTINGS
                .get("Rendering.FramerateCap")
                .and_then(|v| v.parse::<i64>().ok())
                .filter(|v| *v > 0 && *v != 60)
                .unwrap_or(0) as u32,
            graphics_level: GLOBAL_SETTINGS
                .get("Rendering.SavedQualityLevel")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            msaa: num("Rendering.MSAA").map(|v| v as u8),
            render_quality: num("Rendering.FRMQualityOverride").map(|v| v as u8),
            mesh_detail: ff.mesh_quality(),
            texture_quality: is_true("Rendering.TextureQuality.Enabled")
                .then(|| num("Rendering.TextureQuality.Level").map(|v| v as u8))
                .flatten(),
            remove_grass: num("Rendering.Grass.Max") == Some(0),
            gray_sky: is_true("Rendering.GraySky"),
            pause_voxelizer: is_true("Rendering.PauseVoxelizer"),
            native_resolution: is_true("Rendering.DisableScaling"),
            reduced_motion: GLOBAL_SETTINGS
                .get("UI.ReducedMotion")
                .is_some_and(|v| v.eq_ignore_ascii_case("true")),
            rendering_mode: ff.rendering_mode(),
        }
    }

    pub fn apply(&self) {
        let ff = &*FAST_FLAGS;
        let s = |v: i64| Some(v.to_string());
        let flag = |on: bool| on.then(|| "True".to_string());

        ff.set_value("DFIntTaskSchedulerTargetFps", None);

        ff.set_preset("Rendering.MSAA", self.msaa.and_then(|v| s(v as i64)));
        ff.set_preset(
            "Rendering.FRMQualityOverride",
            self.render_quality.and_then(|v| s(v as i64)),
        );
        ff.set_mesh_quality(self.mesh_detail);
        match self.texture_quality {
            Some(level) => {
                ff.set_preset("Rendering.TextureQuality.Enabled", flag(true));
                ff.set_preset("Rendering.TextureQuality.Level", s(level as i64));
            }
            None => ff.set_preset("Rendering.TextureQuality", None),
        }
        ff.set_preset(
            "Rendering.Grass",
            self.remove_grass.then(|| "0".to_string()),
        );
        ff.set_preset("UI.GrassMotion", self.remove_grass.then(|| "0".to_string()));
        ff.set_preset("Rendering.GraySky", flag(self.gray_sky));
        ff.set_preset("Rendering.PauseVoxelizer", flag(self.pause_voxelizer));
        ff.set_preset("Rendering.DisableScaling", flag(self.native_resolution));
        ff.set_rendering_mode(self.rendering_mode);

        if GLOBAL_SETTINGS.loaded() {
            GLOBAL_SETTINGS.set("Rendering.SavedQualityLevel", self.graphics_level);
            GLOBAL_SETTINGS.set("UI.ReducedMotion", self.reduced_motion);
            let cap = if self.fps_limit == 0 {
                -1
            } else {
                self.fps_limit.min(MAX_FPS_CAP) as i64
            };
            GLOBAL_SETTINGS.set("Rendering.FramerateCap", cap);
        }
    }
}

pub fn nvidia_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        std::env::var_os("WINDIR")
            .map(|w| {
                std::path::Path::new(&w)
                    .join("System32")
                    .join("nvapi64.dll")
                    .exists()
            })
            .unwrap_or(false)
    })
}

pub fn wanted_nvidia_tweaks(
    opts: &crate::common::settings::Optimizations,
) -> super::nvidia::Tweaks {
    use super::nvidia::Tweaks;
    match (opts.nvidia_tweaks, opts.nvidia_remove_textures) {
        (false, _) => Tweaks::Off,
        (true, false) => Tweaks::Performance,
        (true, true) => Tweaks::PerformanceNoTextures,
    }
}

pub fn sync_nvidia(wanted: super::nvidia::Tweaks) -> Result<bool, super::nvidia::NvError> {
    const IDENT: &str = "Optimizer::Nvidia";
    if STATE.get().nvidia_applied == wanted.arg() {
        return Ok(false);
    }
    let mut backup = STATE.get().nvidia_backup.clone();
    let result = super::nvidia::apply(wanted, &mut backup);
    log::info!("[{IDENT}] Applying {wanted:?}: {result:?}");
    if result.is_ok() {
        let mut st = STATE.write();
        st.nvidia_applied = wanted.arg().into();
        st.nvidia_backup = backup;
        drop(st);
        STATE.save();
    }
    result.map(|_| true)
}

pub fn save_roblox_tuning() {
    FAST_FLAGS.save();
    GLOBAL_SETTINGS.save();
}

const FSO_LAYER: &str = "DISABLEDXMAXIMIZEDWINDOWEDMODE";

pub fn directx_preference(gpu: GpuPreference, windowed_optimizations: bool) -> Option<String> {
    let mut value = String::new();
    if gpu != GpuPreference::SystemDefault {
        value.push_str(gpu.registry_value());
    }
    if windowed_optimizations {
        value.push_str("SwapEffectUpgradeEnable=1;");
    }
    (!value.is_empty()).then_some(value)
}

pub fn apply_before_launch(exe: &Path) {
    let opts = SETTINGS.get().optimizations.clone();
    let exe_str = exe.to_string_lossy();

    let dx = directx_preference(opts.gpu_preference, opts.windowed_game_optimizations);
    registry::set_gpu_preference(&exe_str, dx.as_deref());
    registry::set_compat_layer(&exe_str, FSO_LAYER, opts.disable_fullscreen_optimizations);
    if opts.disable_game_dvr {
        registry::disable_game_dvr();
    }

    log::info!(
        "[Optimizer::ApplyBeforeLaunch] directx={dx:?} disableFSO={} gameDvrOff={}",
        opts.disable_fullscreen_optimizations,
        opts.disable_game_dvr
    );
}

const HIGH_PERFORMANCE_SCHEME: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE_PERFORMANCE_SCHEME: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

fn powercfg(args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new("powercfg");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn parse_scheme_guid(output: &str) -> Option<String> {
    regex::Regex::new(
        r"([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})",
    )
    .unwrap()
    .captures(output)
    .map(|c| c[1].to_ascii_lowercase())
}

fn best_power_scheme() -> &'static str {
    let list = powercfg(&["/list"])
        .unwrap_or_default()
        .to_ascii_lowercase();
    if list.contains(ULTIMATE_PERFORMANCE_SCHEME) {
        ULTIMATE_PERFORMANCE_SCHEME
    } else {
        HIGH_PERFORMANCE_SCHEME
    }
}

pub fn restore_power_plan_if_stale() {
    let saved = STATE.get().saved_power_scheme.clone();
    if let Some(guid) = saved
        && !win::is_roblox_running()
    {
        log::info!("[Optimizer] Restoring leftover power scheme {guid}");
        powercfg(&["/setactive", &guid]);
        STATE.write().saved_power_scheme = None;
        STATE.save();
    }
}

pub struct RuntimeOptimizer {
    pid: u32,
    hwnd: isize,
    priority: ProcessPriority,
    no_throttling: bool,
    p_cores: bool,
    trim_in_background: bool,
    close_crash_handler: bool,
    potato: bool,
    saved_scheme: Option<String>,
    started: Instant,
    last_trim: Instant,
    boosts_applied: u8,
    crash_handler_done: bool,
}

impl RuntimeOptimizer {
    pub fn start(pid: u32, hwnd: isize) -> Self {
        const IDENT: &str = "Optimizer::Runtime";
        let opts = SETTINGS.get().optimizations.clone();

        let mut saved_scheme = None;
        if opts.power_plan_boost
            && let Some(current) = powercfg(&["/getactivescheme"])
                .as_deref()
                .and_then(parse_scheme_guid)
        {
            let target = best_power_scheme();
            if current != target {
                if powercfg(&["/setactive", target]).is_some() {
                    log::info!("[{IDENT}] Switched power plan to {target} (was {current})");
                    STATE.write().saved_power_scheme = Some(current.clone());
                    STATE.save();
                    saved_scheme = Some(current);
                } else {
                    log::warn!("[{IDENT}] High performance power plan isn't available on this PC");
                }
            }
        }

        if opts.potato_mode {
            win::background_self();
            log::info!("[{IDENT}] Lowered Ruststrap's own priority while playing");
        }

        Self {
            pid,
            hwnd,
            priority: opts.process_priority,
            no_throttling: opts.disable_power_throttling,
            p_cores: opts.prefer_performance_cores,
            trim_in_background: opts.trim_memory_in_background,
            close_crash_handler: opts.close_crash_handler,
            potato: opts.potato_mode,
            saved_scheme,
            started: Instant::now(),
            last_trim: Instant::now(),
            boosts_applied: 0,
            crash_handler_done: false,
        }
    }

    pub fn tick(&mut self) {
        const IDENT: &str = "Optimizer::Runtime";
        let elapsed = self.started.elapsed();

        let due = [
            Duration::ZERO,
            Duration::from_secs(10),
            Duration::from_secs(30),
        ];
        if let Some(at) = due.get(self.boosts_applied as usize)
            && elapsed >= *at
        {
            if self.priority != ProcessPriority::Normal {
                let ok = win::set_priority(self.pid, self.priority);
                log::info!("[{IDENT}] Set priority {:?}: {ok}", self.priority);
            }
            if self.p_cores {
                let ok = win::prefer_performance_cores(self.pid);
                log::info!("[{IDENT}] Preferred performance cores: {ok}");
            }
            if self.no_throttling {
                let ok = win::disable_power_throttling(self.pid);
                log::info!("[{IDENT}] Disabled power throttling: {ok}");
            }
            if self.potato {
                let ok = win::raise_gpu_priority(self.pid);
                log::info!("[{IDENT}] Raised GPU scheduling priority: {ok}");
                if self.boosts_applied == 2 {
                    let ok = win::keep_resident(self.pid);
                    log::info!("[{IDENT}] Kept Roblox's memory resident: {ok}");
                }
            }
            self.boosts_applied += 1;
        }

        if self.close_crash_handler
            && !self.crash_handler_done
            && elapsed >= Duration::from_secs(15)
        {
            win::kill_by_name("RobloxCrashHandler");
            self.crash_handler_done = true;
            log::info!("[{IDENT}] Closed RobloxCrashHandler");
        }

        if self.trim_in_background && self.last_trim.elapsed() >= Duration::from_secs(30) {
            self.last_trim = Instant::now();
            let focused = win::window::foreground_pid() == Some(self.pid);
            let minimized = self.hwnd != 0 && win::window::is_minimized(self.hwnd);
            if !focused || minimized {
                let ok = win::trim_working_set(self.pid);
                log::info!("[{IDENT}] Trimmed background Roblox memory: {ok}");
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(guid) = self.saved_scheme.take() {
            log::info!("[Optimizer::Runtime] Restoring power plan {guid}");
            powercfg(&["/setactive", &guid]);
            STATE.write().saved_power_scheme = None;
            STATE.save();
        }
    }
}

impl Drop for RuntimeOptimizer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static FLAGS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn parses_powercfg_output() {
        let out = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        assert_eq!(
            parse_scheme_guid(out).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(parse_scheme_guid("nothing"), None);
    }

    #[test]
    fn directx_value() {
        assert_eq!(
            directx_preference(GpuPreference::SystemDefault, false),
            None
        );
        assert_eq!(
            directx_preference(GpuPreference::HighPerformance, true).as_deref(),
            Some("GpuPreference=2;SwapEffectUpgradeEnable=1;")
        );
        assert_eq!(
            directx_preference(GpuPreference::SystemDefault, true).as_deref(),
            Some("SwapEffectUpgradeEnable=1;")
        );
    }

    #[test]
    fn only_allowlisted_flags_are_written() {
        const ALLOWLIST: &[&str] = &[
            "DFIntCSGLevelOfDetailSwitchingDistance",
            "DFIntCSGLevelOfDetailSwitchingDistanceL12",
            "DFIntCSGLevelOfDetailSwitchingDistanceL23",
            "DFIntCSGLevelOfDetailSwitchingDistanceL34",
            "FFlagHandleAltEnterFullscreenManually",
            "DFFlagTextureQualityOverrideEnabled",
            "DFIntTextureQualityOverride",
            "FIntDebugForceMSAASamples",
            "DFFlagDisableDPIScale",
            "FFlagDebugGraphicsPreferD3D11",
            "FFlagDebugSkyGray",
            "DFFlagDebugPauseVoxelizer",
            "DFIntDebugFRMQualityLevelOverride",
            "FIntFRMMaxGrassDistance",
            "FIntFRMMinGrassDistance",
            "FFlagDebugGraphicsPreferVulkan",
            "FFlagDebugGraphicsPreferOpenGL",
            "FIntGrassMovementReducedMotionFactor",
            "DFIntCSGLevelOfDetailSwitchingDistanceStatic",
        ];
        let _guard = FLAGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for profile in RobloxProfile::ALL {
            FAST_FLAGS.replace_all(Default::default());
            RobloxTuning::for_profile(profile, 0).apply();
            for key in FAST_FLAGS.all().keys() {
                assert!(
                    ALLOWLIST.contains(&key.as_str()),
                    "{profile:?} wrote non-allowlisted flag {key}"
                );
            }
        }
    }

    #[test]
    fn potato_roundtrip_through_flags() {
        let _guard = FLAGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        FAST_FLAGS.replace_all(Default::default());
        RobloxTuning::for_profile(RobloxProfile::Potato, 0).apply();
        let now = RobloxTuning::current();
        assert_eq!(now.msaa, Some(1));
        assert_eq!(now.render_quality, Some(1));
        assert_eq!(now.mesh_detail, Some(0));
        assert_eq!(now.texture_quality, Some(0));
        assert!(now.remove_grass && now.gray_sky && now.pause_voxelizer);
        assert!(!now.native_resolution);
        assert_eq!(now.rendering_mode, RenderingMode::D3D11);

        RobloxTuning::for_profile(RobloxProfile::RobloxDefault, 0).apply();
        assert!(
            FAST_FLAGS
                .all()
                .keys()
                .all(|k| k == "FFlagHandleAltEnterFullscreenManually")
        );
    }
}

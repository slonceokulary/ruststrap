use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const THRUSTMASTER_VENDOR: u16 = 0x044F;
pub const VIGEMBUS_URL: &str = "https://github.com/nefarius/ViGEmBus/releases/latest";
pub const AXIS_NAMES: [&str; 6] = ["X", "Y", "Z", "R", "U", "V"];

const JOY_RETURNALL: u32 = 0xFF;
const POV_CENTERED: u32 = 0xFFFF;
const PEDAL_DEADZONE: f32 = 0.03;
const STEER_DEADZONE: f32 = 0.01;
const DETECT_THRESHOLD: f32 = 0.5;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Pedal {
    pub axis: u8,
    pub rest: u32,
    pub pressed: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct WheelSettings {
    pub enabled: bool,
    pub device_name: String,
    pub steering_axis: u8,
    pub full_lock_percent: u8,
    pub gas: Option<Pedal>,
    pub brake: Option<Pedal>,
}

impl Default for WheelSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            device_name: String::new(),
            steering_axis: 0,
            full_lock_percent: 30,
            gas: None,
            brake: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: u32,
    pub name: String,
    pub vendor: u16,
    pub ranges: [(u32, u32); 6],
    pub axis_count: u32,
    pub button_count: u32,
}

impl Device {
    pub fn is_thrustmaster(&self) -> bool {
        self.vendor == THRUSTMASTER_VENDOR
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub axes: [u32; 6],
    pub buttons: u32,
    pub pov: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
}

pub mod button {
    pub const UP: u16 = 0x0001;
    pub const DOWN: u16 = 0x0002;
    pub const LEFT: u16 = 0x0004;
    pub const RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LTHUMB: u16 = 0x0040;
    pub const RTHUMB: u16 = 0x0080;
    pub const LB: u16 = 0x0100;
    pub const RB: u16 = 0x0200;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}

pub const BUTTON_MAP: [(u16, &str); 10] = [
    (button::A, "A"),
    (button::B, "B"),
    (button::X, "X"),
    (button::Y, "Y"),
    (button::LB, "LB"),
    (button::RB, "RB"),
    (button::BACK, "Back"),
    (button::START, "Start"),
    (button::LTHUMB, "LS"),
    (button::RTHUMB, "RS"),
];

pub fn steering(raw: u32, (min, max): (u32, u32), full_lock_percent: u8) -> i16 {
    if max <= min {
        return 0;
    }
    let half = (max - min) as f32 / 2.0;
    let centered = (raw.clamp(min, max) as f32 - min as f32 - half) / half;
    let lock = (full_lock_percent.clamp(5, 100) as f32) / 100.0;
    let mut value = (centered / lock).clamp(-1.0, 1.0);
    if value.abs() < STEER_DEADZONE {
        value = 0.0;
    }
    (value * i16::MAX as f32).round() as i16
}

pub fn pedal(raw: u32, pedal: &Pedal) -> u8 {
    let travel = pedal.pressed as f32 - pedal.rest as f32;
    if travel.abs() < 1.0 {
        return 0;
    }
    let t = ((raw as f32 - pedal.rest as f32) / travel).clamp(0.0, 1.0);
    if t < PEDAL_DEADZONE {
        return 0;
    }
    let scaled = ((t - PEDAL_DEADZONE) / (1.0 - PEDAL_DEADZONE)).clamp(0.0, 1.0);
    (scaled * 255.0).round() as u8
}

pub fn dpad(pov: u32) -> u16 {
    if pov == POV_CENTERED || pov > 36000 {
        return 0;
    }
    let mut out = 0;
    let angle = pov % 36000;
    if angle >= 31500 || angle <= 4500 {
        out |= button::UP;
    }
    if (4500..=13500).contains(&angle) {
        out |= button::RIGHT;
    }
    if (13500..=22500).contains(&angle) {
        out |= button::DOWN;
    }
    if (22500..=31500).contains(&angle) {
        out |= button::LEFT;
    }
    out
}

pub fn map(reading: &Reading, device: &Device, settings: &WheelSettings) -> Gamepad {
    let axis = |i: u8| reading.axes[(i as usize).min(5)];
    let steer_axis = settings.steering_axis.min(5) as usize;
    let mut buttons = dpad(reading.pov);
    for (bit, (mapped, _)) in BUTTON_MAP.iter().enumerate() {
        if reading.buttons & (1 << bit) != 0 {
            buttons |= mapped;
        }
    }
    Gamepad {
        buttons,
        thumb_lx: steering(
            axis(steer_axis as u8),
            device.ranges[steer_axis],
            settings.full_lock_percent,
        ),
        right_trigger: settings.gas.map(|p| pedal(axis(p.axis), &p)).unwrap_or(0),
        left_trigger: settings.brake.map(|p| pedal(axis(p.axis), &p)).unwrap_or(0),
    }
}

pub fn detect_pedal(
    baseline: &Reading,
    now: &Reading,
    device: &Device,
    steering_axis: u8,
) -> Option<Pedal> {
    let mut best: Option<(f32, Pedal)> = None;
    for i in 0..(device.axis_count.min(6) as usize) {
        if i == steering_axis as usize {
            continue;
        }
        let (min, max) = device.ranges[i];
        if max <= min {
            continue;
        }
        let span = (max - min) as f32;
        let moved = (now.axes[i] as f32 - baseline.axes[i] as f32) / span;
        if moved.abs() < DETECT_THRESHOLD {
            continue;
        }
        let candidate = Pedal {
            axis: i as u8,
            rest: baseline.axes[i],
            pressed: if moved > 0.0 { max } else { min },
        };
        if best.is_none_or(|(m, _)| moved.abs() > m) {
            best = Some((moved.abs(), candidate));
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(windows)]
pub fn devices() -> Vec<Device> {
    use windows_sys::Win32::Media::Multimedia::{
        JOYCAPSW, JOYERR_NOERROR, JOYINFOEX, joyGetDevCapsW, joyGetNumDevs, joyGetPosEx,
    };
    let mut out = Vec::new();
    let count = unsafe { joyGetNumDevs() }.min(16);
    for id in 0..count {
        let mut info = JOYINFOEX {
            dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
            dwFlags: JOY_RETURNALL,
            ..Default::default()
        };
        if unsafe { joyGetPosEx(id, &mut info) } != JOYERR_NOERROR {
            continue;
        }
        let mut caps = JOYCAPSW::default();
        if unsafe {
            joyGetDevCapsW(
                id as usize,
                &mut caps,
                std::mem::size_of::<JOYCAPSW>() as u32,
            )
        } != JOYERR_NOERROR
        {
            continue;
        }
        let pname = caps.szPname;
        let len = pname.iter().position(|c| *c == 0).unwrap_or(pname.len());
        out.push(Device {
            id,
            name: String::from_utf16_lossy(&pname[..len]),
            vendor: caps.wMid,
            ranges: [
                (caps.wXmin, caps.wXmax),
                (caps.wYmin, caps.wYmax),
                (caps.wZmin, caps.wZmax),
                (caps.wRmin, caps.wRmax),
                (caps.wUmin, caps.wUmax),
                (caps.wVmin, caps.wVmax),
            ],
            axis_count: caps.wNumAxes,
            button_count: caps.wNumButtons,
        });
    }
    out
}

#[cfg(not(windows))]
pub fn devices() -> Vec<Device> {
    Vec::new()
}

#[cfg(debug_assertions)]
pub fn preview_device() -> Option<Device> {
    std::env::var_os("RUSTSTRAP_PREVIEW_WHEEL").map(|_| Device {
        id: u32::MAX,
        name: "Thrustmaster TX Racing Wheel (preview)".into(),
        vendor: THRUSTMASTER_VENDOR,
        ranges: [(0, 65535); 6],
        axis_count: 4,
        button_count: 13,
    })
}

#[cfg(windows)]
pub fn read(device: &Device) -> Option<Reading> {
    use windows_sys::Win32::Media::Multimedia::{JOYERR_NOERROR, JOYINFOEX, joyGetPosEx};
    #[cfg(debug_assertions)]
    if device.id == u32::MAX {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f32();
        let wave = |speed: f32| ((t * speed).sin() * 0.5 + 0.5) * 65535.0;
        return Some(Reading {
            axes: [
                wave(0.9) as u32,
                65535 - wave(1.7) as u32,
                65535 - (wave(0.6) * 0.4) as u32,
                65535,
                0,
                0,
            ],
            buttons: 0,
            pov: 0xFFFF,
        });
    }
    let mut info = JOYINFOEX {
        dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
        dwFlags: JOY_RETURNALL,
        ..Default::default()
    };
    if unsafe { joyGetPosEx(device.id, &mut info) } != JOYERR_NOERROR {
        return None;
    }
    Some(Reading {
        axes: [
            info.dwXpos,
            info.dwYpos,
            info.dwZpos,
            info.dwRpos,
            info.dwUpos,
            info.dwVpos,
        ],
        buttons: info.dwButtons,
        pov: info.dwPOV,
    })
}

#[cfg(not(windows))]
pub fn read(_device: &Device) -> Option<Reading> {
    None
}

pub fn pick(devices: &[Device], preferred: &str) -> Option<Device> {
    devices
        .iter()
        .find(|d| !preferred.is_empty() && d.name == preferred)
        .or_else(|| devices.iter().find(|d| d.is_thrustmaster()))
        .or_else(|| devices.first())
        .cloned()
}

pub fn driver_installed() -> bool {
    vigem_client::Client::connect().is_ok()
}

pub mod key {
    pub const W: u16 = 0x11;
    pub const A: u16 = 0x1E;
    pub const S: u16 = 0x1F;
    pub const D: u16 = 0x20;
    pub const SPACE: u16 = 0x39;
    pub const E: u16 = 0x12;
    pub const F: u16 = 0x21;
    pub const R: u16 = 0x13;
    pub const Q: u16 = 0x10;
    pub const SHIFT: u16 = 0x2A;
}

pub const KEY_ORDER: [u16; 10] = [
    key::W,
    key::A,
    key::S,
    key::D,
    key::SPACE,
    key::E,
    key::F,
    key::R,
    key::Q,
    key::SHIFT,
];

const PULSE_PERIOD: Duration = Duration::from_millis(60);

pub fn pulse(amount: f32, phase: f32) -> bool {
    if amount >= 0.92 {
        true
    } else if amount <= 0.06 {
        false
    } else {
        phase < amount
    }
}

pub fn keys(pad: &Gamepad, phase: f32) -> [bool; 10] {
    let steer = pad.thumb_lx as f32 / i16::MAX as f32;
    let gas = pad.right_trigger as f32 / 255.0;
    let brake = pad.left_trigger as f32 / 255.0;
    let held = |b: u16| pad.buttons & b != 0;
    [
        pulse(gas, phase),
        pulse(-steer, phase),
        pulse(brake, phase),
        pulse(steer, phase),
        held(button::A),
        held(button::B),
        held(button::X),
        held(button::Y),
        held(button::LB),
        held(button::RB),
    ]
}

#[cfg(windows)]
fn send_key(scan: u16, down: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, SendInput,
    };
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: KEYEVENTF_SCANCODE | if down { 0 } else { KEYEVENTF_KEYUP },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_key(_scan: u16, _down: bool) {}

struct Poller {
    device: Option<Device>,
    last_scan: Instant,
}

impl Poller {
    fn new() -> Self {
        Self {
            device: None,
            last_scan: Instant::now() - Duration::from_secs(10),
        }
    }

    fn poll(&mut self, settings: &WheelSettings) -> Gamepad {
        if self.device.is_none() && self.last_scan.elapsed() >= Duration::from_secs(2) {
            self.last_scan = Instant::now();
            self.device = pick(&devices(), &settings.device_name);
            if let Some(d) = &self.device {
                log::info!("[RacingWheel] Using {}", d.name);
            }
        }
        match &self.device {
            Some(d) => match read(d) {
                Some(reading) => map(&reading, d, settings),
                None => {
                    self.device = None;
                    Gamepad::default()
                }
            },
            None => Gamepad::default(),
        }
    }
}

pub fn run_bridge(settings: WheelSettings, stop: Arc<AtomicBool>, roblox_pid: u32) {
    const IDENT: &str = "RacingWheel";
    let pad = vigem_client::Client::connect().ok().and_then(|client| {
        let mut pad =
            vigem_client::Xbox360Wired::new(client, vigem_client::TargetId::XBOX360_WIRED);
        pad.plugin().ok()?;
        let _ = pad.wait_ready();
        Some(pad)
    });
    match pad {
        Some(pad) => {
            log::info!("[{IDENT}] Using a virtual Xbox controller");
            run_controller(settings, stop, pad);
        }
        None => {
            log::info!("[{IDENT}] No controller driver, using keyboard keys");
            run_keyboard(settings, stop, roblox_pid);
        }
    }
}

fn run_controller(
    settings: WheelSettings,
    stop: Arc<AtomicBool>,
    mut pad: vigem_client::Xbox360Wired<vigem_client::Client>,
) {
    let mut poller = Poller::new();
    let mut last_sent: Option<Gamepad> = None;
    let mut last_send = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let state = poller.poll(&settings);
        if last_sent != Some(state) || last_send.elapsed() >= Duration::from_millis(250) {
            let report = vigem_client::XGamepad {
                buttons: vigem_client::XButtons { raw: state.buttons },
                left_trigger: state.left_trigger,
                right_trigger: state.right_trigger,
                thumb_lx: state.thumb_lx,
                ..Default::default()
            };
            let _ = pad.update(&report);
            last_sent = Some(state);
            last_send = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let _ = pad.unplug();
}

fn run_keyboard(settings: WheelSettings, stop: Arc<AtomicBool>, roblox_pid: u32) {
    let mut poller = Poller::new();
    let mut held = [false; 10];
    let started = Instant::now();
    let release_all = |held: &mut [bool; 10]| {
        for (i, down) in held.iter_mut().enumerate() {
            if *down {
                send_key(KEY_ORDER[i], false);
                *down = false;
            }
        }
    };
    while !stop.load(Ordering::Relaxed) {
        let state = poller.poll(&settings);
        let focused = crate::platform::win::window::foreground_pid() == Some(roblox_pid);
        if !focused {
            release_all(&mut held);
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let period = PULSE_PERIOD.as_secs_f32();
        let phase = (started.elapsed().as_secs_f32() % period) / period;
        let wanted = keys(&state, phase);
        for i in 0..wanted.len() {
            if wanted[i] != held[i] {
                send_key(KEY_ORDER[i], wanted[i]);
                held[i] = wanted[i];
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    release_all(&mut held);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> Device {
        Device {
            id: 0,
            name: "Thrustmaster TX Racing Wheel".into(),
            vendor: THRUSTMASTER_VENDOR,
            ranges: [(0, 65535); 6],
            axis_count: 4,
            button_count: 13,
        }
    }

    #[test]
    fn steering_is_centered_and_reaches_full_lock_early() {
        assert_eq!(steering(32767, (0, 65535), 30), 0);
        assert_eq!(steering(0, (0, 65535), 30), -i16::MAX);
        assert_eq!(steering(65535, (0, 65535), 100), i16::MAX);
        let quarter = steering(32767 + 4915, (0, 65535), 30);
        assert!((16000..17000).contains(&quarter), "{quarter}");
        assert_eq!(steering(32767 + 4915 * 3, (0, 65535), 30), i16::MAX);
    }

    #[test]
    fn inverted_and_normal_pedals_map_to_full_trigger() {
        let inverted = Pedal {
            axis: 1,
            rest: 65535,
            pressed: 0,
        };
        assert_eq!(pedal(65535, &inverted), 0);
        assert_eq!(pedal(0, &inverted), 255);
        assert_eq!(pedal(64000, &inverted), 0);
        let normal = Pedal {
            axis: 2,
            rest: 0,
            pressed: 65535,
        };
        assert_eq!(pedal(65535, &normal), 255);
        assert!((120..140).contains(&pedal(32767, &normal)));
    }

    #[test]
    fn hat_maps_to_dpad_including_diagonals() {
        assert_eq!(dpad(POV_CENTERED), 0);
        assert_eq!(dpad(0), button::UP);
        assert_eq!(dpad(9000), button::RIGHT);
        assert_eq!(dpad(4500), button::UP | button::RIGHT);
        assert_eq!(dpad(27000), button::LEFT);
    }

    #[test]
    fn detects_the_pressed_pedal_and_its_direction() {
        let d = device();
        let rest = Reading {
            axes: [32767, 65535, 65535, 0, 0, 0],
            ..Default::default()
        };
        let mut pressed = rest;
        pressed.axes[2] = 1000;
        let found = detect_pedal(&rest, &pressed, &d, 0).unwrap();
        assert_eq!(
            found,
            Pedal {
                axis: 2,
                rest: 65535,
                pressed: 0
            }
        );
        let mut steering_only = rest;
        steering_only.axes[0] = 0;
        assert!(detect_pedal(&rest, &steering_only, &d, 0).is_none());
    }

    #[test]
    fn maps_a_full_reading() {
        let d = device();
        let settings = WheelSettings {
            enabled: true,
            gas: Some(Pedal {
                axis: 1,
                rest: 65535,
                pressed: 0,
            }),
            brake: Some(Pedal {
                axis: 2,
                rest: 65535,
                pressed: 0,
            }),
            ..Default::default()
        };
        let reading = Reading {
            axes: [32767, 0, 65535, 0, 0, 0],
            buttons: 0b11,
            pov: 18000,
        };
        let pad = map(&reading, &d, &settings);
        assert_eq!(pad.thumb_lx, 0);
        assert_eq!(pad.right_trigger, 255);
        assert_eq!(pad.left_trigger, 0);
        assert_eq!(pad.buttons, button::A | button::B | button::DOWN);
    }

    #[test]
    fn keyboard_pulses_match_how_far_you_press() {
        assert!(!pulse(0.0, 0.0));
        assert!(pulse(1.0, 0.99));
        let held = (0..100).filter(|i| pulse(0.3, *i as f32 / 100.0)).count();
        assert_eq!(held, 30);
        let pad = Gamepad {
            buttons: button::A,
            left_trigger: 0,
            right_trigger: 255,
            thumb_lx: -i16::MAX,
        };
        let k = keys(&pad, 0.5);
        assert_eq!(
            k,
            [
                true, true, false, false, true, false, false, false, false, false
            ]
        );
    }

    #[test]
    fn prefers_saved_then_thrustmaster() {
        let mut pad = device();
        pad.name = "Gamepad".into();
        pad.vendor = 0x045E;
        let wheel = device();
        let list = vec![pad.clone(), wheel.clone()];
        assert_eq!(pick(&list, "").unwrap().name, wheel.name);
        assert_eq!(pick(&list, "Gamepad").unwrap().name, "Gamepad");
    }
}

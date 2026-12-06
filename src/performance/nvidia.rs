use std::ffi::c_void;

const ROBLOX_EXES: &[&str] = &["RobloxPlayerBeta.exe"];
const PROFILE_NAME: &str = "Ruststrap Potato";

const INITIALIZE: u32 = 0x0150_e828;
const CREATE_SESSION: u32 = 0x0694_d52e;
const DESTROY_SESSION: u32 = 0xdad9_cff8;
const LOAD_SETTINGS: u32 = 0x375d_bd6b;
const SAVE_SETTINGS: u32 = 0xfcbc_7e14;
const CREATE_PROFILE: u32 = 0xcc17_6068;
const DELETE_PROFILE: u32 = 0x1709_3206;
const FIND_PROFILE_BY_NAME: u32 = 0x7e4a_9a0b;
const CREATE_APPLICATION: u32 = 0x4347_a9de;
const FIND_APPLICATION_BY_NAME: u32 = 0xeee5_66b2;
const SET_SETTING: u32 = 0x577d_d202;
const GET_SETTING: u32 = 0x73bf_8338;
const RESTORE_PROFILE_DEFAULT_SETTING: u32 = 0x53f0_381e;

const OK: i32 = 0;
const NO_NVIDIA_DEVICE: i32 = -6;
const INVALID_USER_PRIVILEGE: i32 = -137;
const SETTING_NOT_FOUND: i32 = -160;
const PROFILE_NOT_FOUND: i32 = -163;
const EXECUTABLE_NOT_FOUND: i32 = -166;

const PREFERRED_PSTATE: u32 = 0x1057_EB71;
const PRERENDERLIMIT: u32 = 0x007B_A09E;
const VSYNCMODE: u32 = 0x00A8_79CF;
const QUALITY_ENHANCEMENTS: u32 = 0x00CE_2691;
const TEXFILTER_DISABLE_TRILIN_SLOPE: u32 = 0x002E_CAF2;
const TEXFILTER_ANISO_OPTS2: u32 = 0x00E7_3211;
const TEXFILTER_BILINEAR_IN_ANISO: u32 = 0x0084_CD70;
const TEXFILTER_NO_NEG_LODBIAS: u32 = 0x0019_BB68;
const ANISO_MODE_SELECTOR: u32 = 0x10D2_BB16;
const ANISO_MODE_LEVEL: u32 = 0x101E_61A9;
const AUTO_LODBIASADJUST: u32 = 0x0063_8E8F;
const LODBIASADJUST: u32 = 0x0073_8E8F;
const OGL_THREAD_CONTROL: u32 = 0x20C1_221E;

const PERFORMANCE: &[(u32, u32)] = &[
    (PREFERRED_PSTATE, 0x1),
    (PRERENDERLIMIT, 0x1),
    (VSYNCMODE, 0x0841_6747),
    (QUALITY_ENHANCEMENTS, 0x14),
    (TEXFILTER_DISABLE_TRILIN_SLOPE, 0x1),
    (TEXFILTER_ANISO_OPTS2, 0x1),
    (TEXFILTER_BILINEAR_IN_ANISO, 0x1),
    (ANISO_MODE_SELECTOR, 0x1),
    (ANISO_MODE_LEVEL, 0x1),
    (OGL_THREAD_CONTROL, 0x1),
];

const NO_TEXTURES: &[(u32, u32)] = &[
    (TEXFILTER_NO_NEG_LODBIAS, 0x1),
    (AUTO_LODBIASADJUST, 0x0),
    (LODBIASADJUST, 120),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tweaks {
    Off,
    Performance,
    PerformanceNoTextures,
}

impl Tweaks {
    fn settings(self) -> Vec<(u32, u32)> {
        match self {
            Tweaks::Off => Vec::new(),
            Tweaks::Performance => PERFORMANCE.to_vec(),
            Tweaks::PerformanceNoTextures => [PERFORMANCE, NO_TEXTURES].concat(),
        }
    }

    pub fn arg(self) -> &'static str {
        match self {
            Tweaks::Off => "off",
            Tweaks::Performance => "performance",
            Tweaks::PerformanceNoTextures => "notextures",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum NvError {
    NoNvidia,
    NeedsAdmin,
    Status(&'static str, i32),
}

impl std::fmt::Display for NvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NvError::NoNvidia => write!(f, "no NVIDIA GPU or driver found"),
            NvError::NeedsAdmin => write!(f, "the NVIDIA driver needs administrator rights"),
            NvError::Status(call, code) => write!(f, "{call} failed with NVAPI status {code}"),
        }
    }
}

const fn version(size: usize) -> u32 {
    size as u32 | (1 << 16)
}

#[repr(C)]
struct Setting {
    version: u32,
    name: [u16; 2048],
    id: u32,
    kind: u32,
    location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: [u32; 1025],
    current: [u32; 1025],
}

#[repr(C)]
struct Profile {
    version: u32,
    name: [u16; 2048],
    gpu_support: u32,
    is_predefined: u32,
    num_apps: u32,
    num_settings: u32,
}

#[repr(C)]
struct Application {
    version: u32,
    is_predefined: u32,
    name: [u16; 2048],
    friendly_name: [u16; 2048],
    launcher: [u16; 2048],
}

const _: () = assert!(std::mem::size_of::<Setting>() == 12320);
const _: () = assert!(std::mem::size_of::<Profile>() == 4116);
const _: () = assert!(std::mem::size_of::<Application>() == 12296);

fn unicode(s: &str) -> Box<[u16; 2048]> {
    let mut out = Box::new([0u16; 2048]);
    for (slot, unit) in out.iter_mut().zip(s.encode_utf16().take(2047)) {
        *slot = unit;
    }
    out
}

fn zeroed<T>() -> Box<T> {
    unsafe { Box::new(std::mem::zeroed()) }
}

type Handle = *mut c_void;

struct Api {
    query: unsafe extern "C" fn(u32) -> *mut c_void,
}

impl Api {
    fn load() -> Result<Self, NvError> {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        unsafe {
            let lib = LoadLibraryW(name.as_ptr());
            if lib.is_null() {
                return Err(NvError::NoNvidia);
            }
            let query = GetProcAddress(lib, c"nvapi_QueryInterface".as_ptr().cast())
                .ok_or(NvError::NoNvidia)?;
            let api = Api {
                query: std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "C" fn(u32) -> *mut c_void,
                >(query),
            };
            let init: unsafe extern "C" fn() -> i32 = api.func(INITIALIZE)?;
            match init() {
                OK => Ok(api),
                NO_NVIDIA_DEVICE => Err(NvError::NoNvidia),
                code => Err(NvError::Status("NvAPI_Initialize", code)),
            }
        }
    }

    unsafe fn func<F: Copy>(&self, id: u32) -> Result<F, NvError> {
        let ptr = unsafe { (self.query)(id) };
        if ptr.is_null() {
            return Err(NvError::NoNvidia);
        }
        Ok(unsafe { std::mem::transmute_copy::<*mut c_void, F>(&ptr) })
    }
}

fn check(call: &'static str, code: i32) -> Result<(), NvError> {
    match code {
        OK => Ok(()),
        INVALID_USER_PRIVILEGE => Err(NvError::NeedsAdmin),
        code => Err(NvError::Status(call, code)),
    }
}

struct Session<'a> {
    api: &'a Api,
    handle: Handle,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        unsafe {
            if let Ok(destroy) = self
                .api
                .func::<unsafe extern "C" fn(Handle) -> i32>(DESTROY_SESSION)
            {
                destroy(self.handle);
            }
        }
    }
}

impl<'a> Session<'a> {
    fn open(api: &'a Api) -> Result<Self, NvError> {
        unsafe {
            let create: unsafe extern "C" fn(*mut Handle) -> i32 = api.func(CREATE_SESSION)?;
            let mut handle: Handle = std::ptr::null_mut();
            check("NvAPI_DRS_CreateSession", create(&mut handle))?;
            let session = Session { api, handle };
            let load: unsafe extern "C" fn(Handle) -> i32 = api.func(LOAD_SETTINGS)?;
            check("NvAPI_DRS_LoadSettings", load(handle))?;
            Ok(session)
        }
    }

    fn save(&self) -> Result<(), NvError> {
        unsafe {
            let save: unsafe extern "C" fn(Handle) -> i32 = self.api.func(SAVE_SETTINGS)?;
            check("NvAPI_DRS_SaveSettings", save(self.handle))
        }
    }

    fn profile_for_exe(
        &self,
        exe: &str,
        our_profile: &str,
        create: bool,
    ) -> Result<Option<(Handle, bool)>, NvError> {
        unsafe {
            let find_app: unsafe extern "C" fn(
                Handle,
                *const u16,
                *mut Handle,
                *mut Application,
            ) -> i32 = self.api.func(FIND_APPLICATION_BY_NAME)?;
            let name = unicode(exe);
            let mut app = zeroed::<Application>();
            app.version = version(std::mem::size_of::<Application>());
            let mut profile: Handle = std::ptr::null_mut();
            match find_app(self.handle, name.as_ptr(), &mut profile, &mut *app) {
                OK => {
                    let ours = self.find_profile(our_profile)? == Some(profile);
                    return Ok(Some((profile, ours)));
                }
                EXECUTABLE_NOT_FOUND => {}
                code => check("NvAPI_DRS_FindApplicationByName", code)?,
            }
            if !create {
                return Ok(None);
            }
            let profile = match self.find_profile(our_profile)? {
                Some(p) => p,
                None => {
                    let create_profile: unsafe extern "C" fn(
                        Handle,
                        *mut Profile,
                        *mut Handle,
                    ) -> i32 = self.api.func(CREATE_PROFILE)?;
                    let mut info = zeroed::<Profile>();
                    info.version = version(std::mem::size_of::<Profile>());
                    info.name = *unicode(our_profile);
                    let mut handle: Handle = std::ptr::null_mut();
                    check(
                        "NvAPI_DRS_CreateProfile",
                        create_profile(self.handle, &mut *info, &mut handle),
                    )?;
                    handle
                }
            };
            let create_app: unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32 =
                self.api.func(CREATE_APPLICATION)?;
            let mut app = zeroed::<Application>();
            app.version = version(std::mem::size_of::<Application>());
            app.name = *unicode(exe);
            check(
                "NvAPI_DRS_CreateApplication",
                create_app(self.handle, profile, &mut *app),
            )?;
            Ok(Some((profile, true)))
        }
    }

    fn find_profile(&self, name: &str) -> Result<Option<Handle>, NvError> {
        unsafe {
            let find: unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32 =
                self.api.func(FIND_PROFILE_BY_NAME)?;
            let name = unicode(name);
            let mut handle: Handle = std::ptr::null_mut();
            match find(self.handle, name.as_ptr(), &mut handle) {
                OK => Ok(Some(handle)),
                PROFILE_NOT_FOUND => Ok(None),
                code => check("NvAPI_DRS_FindProfileByName", code).map(|_| None),
            }
        }
    }

    fn set(&self, profile: Handle, id: u32, value: u32) -> Result<(), NvError> {
        unsafe {
            let set: unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32 =
                self.api.func(SET_SETTING)?;
            let mut setting = zeroed::<Setting>();
            setting.version = version(std::mem::size_of::<Setting>());
            setting.id = id;
            setting.current[0] = value;
            check(
                "NvAPI_DRS_SetSetting",
                set(self.handle, profile, &mut *setting),
            )
        }
    }

    fn get(&self, profile: Handle, id: u32) -> Result<Option<u32>, NvError> {
        unsafe {
            let get: unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32 =
                self.api.func(GET_SETTING)?;
            let mut setting = zeroed::<Setting>();
            setting.version = version(std::mem::size_of::<Setting>());
            match get(self.handle, profile, id, &mut *setting) {
                OK => Ok(Some(setting.current[0])),
                SETTING_NOT_FOUND => Ok(None),
                code => check("NvAPI_DRS_GetSetting", code).map(|_| None),
            }
        }
    }

    fn restore(&self, profile: Handle, id: u32) -> Result<(), NvError> {
        unsafe {
            let restore: unsafe extern "C" fn(Handle, Handle, u32) -> i32 =
                self.api.func(RESTORE_PROFILE_DEFAULT_SETTING)?;
            match restore(self.handle, profile, id) {
                OK | SETTING_NOT_FOUND => Ok(()),
                code => check("NvAPI_DRS_RestoreProfileDefaultSetting", code),
            }
        }
    }

    fn delete_profile(&self, profile: Handle) -> Result<(), NvError> {
        unsafe {
            let delete: unsafe extern "C" fn(Handle, Handle) -> i32 =
                self.api.func(DELETE_PROFILE)?;
            check("NvAPI_DRS_DeleteProfile", delete(self.handle, profile))
        }
    }
}

fn all_ids() -> impl Iterator<Item = u32> {
    PERFORMANCE.iter().chain(NO_TEXTURES).map(|(id, _)| *id)
}

pub type Backup = Vec<(u32, Option<u32>)>;

pub fn apply(tweaks: Tweaks, backup: &mut Option<Backup>) -> Result<(), NvError> {
    apply_for(ROBLOX_EXES, PROFILE_NAME, tweaks, backup)
}

fn apply_for(
    exes: &[&str],
    our_profile: &str,
    tweaks: Tweaks,
    backup: &mut Option<Backup>,
) -> Result<(), NvError> {
    let api = Api::load()?;
    let session = Session::open(&api)?;
    let wanted = tweaks.settings();
    for exe in exes {
        let Some((profile, ours)) =
            session.profile_for_exe(exe, our_profile, tweaks != Tweaks::Off)?
        else {
            continue;
        };
        if ours {
            if tweaks == Tweaks::Off {
                session.delete_profile(profile)?;
                continue;
            }
            for id in all_ids() {
                match wanted.iter().find(|(w, _)| *w == id) {
                    Some((_, value)) => session.set(profile, id, *value)?,
                    None => session.restore(profile, id)?,
                }
            }
            continue;
        }
        if backup.is_none() {
            if tweaks == Tweaks::Off {
                continue;
            }
            let mut saved = Vec::new();
            for id in all_ids() {
                saved.push((id, session.get(profile, id)?));
            }
            *backup = Some(saved);
        }
        let original = backup.clone().unwrap_or_default();
        for id in all_ids() {
            match wanted.iter().find(|(w, _)| *w == id) {
                Some((_, value)) => session.set(profile, id, *value)?,
                None => match original
                    .iter()
                    .find(|(o, _)| *o == id)
                    .and_then(|(_, v)| *v)
                {
                    Some(value) => session.set(profile, id, value)?,
                    None => session.restore(profile, id)?,
                },
            }
        }
        if tweaks == Tweaks::Off {
            *backup = None;
        }
    }
    session.save()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to the NVIDIA driver profile database"]
    fn throwaway_profile_roundtrip() {
        let exe = "ruststrap-nvapi-selftest.exe";
        let name = "Ruststrap Selftest";
        let mut backup = None;
        let result = apply_for(&[exe], name, Tweaks::PerformanceNoTextures, &mut backup);
        match result {
            Err(NvError::NoNvidia) => return,
            Err(NvError::NeedsAdmin) => panic!("needs admin"),
            other => other.unwrap(),
        }
        let api = Api::load().unwrap();
        let session = Session::open(&api).unwrap();
        let (profile, ours) = session.profile_for_exe(exe, name, false).unwrap().unwrap();
        assert!(ours);
        assert_eq!(session.get(profile, LODBIASADJUST).unwrap(), Some(120));
        assert_eq!(session.get(profile, PREFERRED_PSTATE).unwrap(), Some(1));
        drop(session);
        apply_for(&[exe], name, Tweaks::Off, &mut backup).unwrap();
        let session = Session::open(&api).unwrap();
        assert!(session.profile_for_exe(exe, name, false).unwrap().is_none());
    }
}

#[cfg(test)]
mod foreign_profile {
    use super::*;

    #[test]
    #[ignore = "writes to the NVIDIA driver profile database"]
    fn existing_profile_is_restored_exactly() {
        let exe = "ruststrap-nvapi-foreign.exe";
        let owner = "Ruststrap Selftest Owner";
        let mut owner_backup = None;
        match apply_for(&[exe], owner, Tweaks::Performance, &mut owner_backup) {
            Err(NvError::NoNvidia) => return,
            other => other.unwrap(),
        }
        let mut backup = None;
        apply_for(
            &[exe],
            PROFILE_NAME,
            Tweaks::PerformanceNoTextures,
            &mut backup,
        )
        .unwrap();
        assert!(backup.is_some());
        {
            let api = Api::load().unwrap();
            let session = Session::open(&api).unwrap();
            let (profile, ours) = session
                .profile_for_exe(exe, PROFILE_NAME, false)
                .unwrap()
                .unwrap();
            assert!(!ours);
            assert_eq!(session.get(profile, LODBIASADJUST).unwrap(), Some(120));
        }
        apply_for(&[exe], PROFILE_NAME, Tweaks::Off, &mut backup).unwrap();
        assert!(backup.is_none());
        {
            let api = Api::load().unwrap();
            let session = Session::open(&api).unwrap();
            let (profile, _) = session
                .profile_for_exe(exe, PROFILE_NAME, false)
                .unwrap()
                .unwrap();
            assert_eq!(session.get(profile, LODBIASADJUST).unwrap(), None);
            assert_eq!(session.get(profile, PREFERRED_PSTATE).unwrap(), Some(1));
            assert!(session.find_profile(PROFILE_NAME).unwrap().is_none());
        }
        apply_for(&[exe], owner, Tweaks::Off, &mut owner_backup).unwrap();
    }
}

use std::path::PathBuf;
use std::sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

use serde::{Serialize, de::DeserializeOwned};

pub struct JsonStore<T> {
    name: &'static str,
    path: fn() -> PathBuf,
    data: RwLock<T>,
    last_disk: Mutex<Option<String>>,
}

impl<T> JsonStore<T>
where
    T: Serialize + DeserializeOwned + Default + Clone,
{
    pub fn new(name: &'static str, path: fn() -> PathBuf) -> Self {
        Self {
            name,
            path,
            data: RwLock::new(T::default()),
            last_disk: Mutex::new(None),
        }
    }

    pub fn path(&self) -> PathBuf {
        (self.path)()
    }

    pub fn get(&self) -> RwLockReadGuard<'_, T> {
        self.data.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, T> {
        self.data.write().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> T {
        self.get().clone()
    }

    pub fn set(&self, value: T) {
        *self.write() = value;
    }

    pub fn load(&self) -> bool {
        let path = self.path();
        let ident = format!("JsonStore<{}>::Load", self.name);

        let contents = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                log::info!(
                    "[{ident}] {} not loaded ({e}), using defaults",
                    path.display()
                );
                *self.write() = T::default();
                return false;
            }
        };

        match serde_json::from_str::<T>(contents.trim_start_matches('\u{feff}')) {
            Ok(value) => {
                *self.write() = value;
                *self.last_disk.lock().unwrap() = Some(contents);
                log::info!("[{ident}] Loaded successfully");
                true
            }
            Err(e) => {
                log::warn!("[{ident}] Failed to parse {}: {e}", path.display());
                let backup = path.with_extension("json.bak");
                let _ = std::fs::copy(&path, &backup);
                *self.write() = T::default();
                false
            }
        }
    }

    pub fn save(&self) {
        let path = self.path();
        let ident = format!("JsonStore<{}>::Save", self.name);

        let json = match serde_json::to_string_pretty(&*self.get()) {
            Ok(j) => j,
            Err(e) => {
                log::error!("[{ident}] Serialization failed: {e}");
                return;
            }
        };

        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let tmp = path.with_extension("json.tmp");
        let result = std::fs::write(&tmp, &json).and_then(|_| std::fs::rename(&tmp, &path));

        match result {
            Ok(()) => {
                *self.last_disk.lock().unwrap() = Some(json);
            }
            Err(e) => log::error!("[{ident}] Failed to write {}: {e}", path.display()),
        }
    }

    pub fn has_file_on_disk_changed(&self) -> bool {
        let on_disk = std::fs::read_to_string(self.path()).ok();
        *self.last_disk.lock().unwrap() != on_disk
    }
}

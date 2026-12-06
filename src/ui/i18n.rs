use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    data: &'static str,
}

pub const LANGUAGES: &[Language] = &[
    Language {
        code: "en",
        name: "English",
        data: "{}",
    },
    Language {
        code: "pl",
        name: "Polski",
        data: include_str!("../../assets/i18n/pl.json"),
    },
    Language {
        code: "de",
        name: "Deutsch",
        data: include_str!("../../assets/i18n/de.json"),
    },
    Language {
        code: "es",
        name: "Español",
        data: include_str!("../../assets/i18n/es.json"),
    },
    Language {
        code: "fr",
        name: "Français",
        data: include_str!("../../assets/i18n/fr.json"),
    },
    Language {
        code: "pt-BR",
        name: "Português (Brasil)",
        data: include_str!("../../assets/i18n/pt-BR.json"),
    },
    Language {
        code: "ru",
        name: "Русский",
        data: include_str!("../../assets/i18n/ru.json"),
    },
];

static TABLE: RwLock<Option<&'static HashMap<String, String>>> = RwLock::new(None);
static CACHE: OnceLock<RwLock<HashMap<&'static str, &'static HashMap<String, String>>>> =
    OnceLock::new();

fn table_for(code: &str) -> Option<&'static HashMap<String, String>> {
    let lang = LANGUAGES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(code))?;
    if lang.code == "en" {
        return None;
    }
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(t) = cache.read().unwrap().get(lang.code) {
        return Some(t);
    }
    let parsed: HashMap<String, String> = serde_json::from_str(lang.data).unwrap_or_default();
    let leaked: &'static HashMap<String, String> = Box::leak(Box::new(parsed));
    cache.write().unwrap().insert(lang.code, leaked);
    Some(leaked)
}

pub fn system_language() -> &'static str {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let name = String::from_utf16_lossy(&buf[..len as usize - 1]);
            if let Some(l) = LANGUAGES
                .iter()
                .find(|l| l.code.eq_ignore_ascii_case(&name))
            {
                return l.code;
            }
            let short = name.split('-').next().unwrap_or_default();
            if let Some(l) = LANGUAGES
                .iter()
                .find(|l| l.code.split('-').next() == Some(short))
            {
                return l.code;
            }
        }
    }
    "en"
}

pub fn resolve(setting: &str) -> &'static str {
    if setting.is_empty() || setting == "system" {
        return system_language();
    }
    LANGUAGES
        .iter()
        .find(|l| l.code == setting)
        .map(|l| l.code)
        .unwrap_or("en")
}

pub fn set_language(setting: &str) {
    #[cfg(debug_assertions)]
    if let Ok(code) = std::env::var("RUSTSTRAP_PREVIEW_LANG") {
        *TABLE.write().unwrap() = table_for(resolve(&code));
        return;
    }
    *TABLE.write().unwrap() = table_for(resolve(setting));
}

pub fn tr(text: &str) -> &str {
    #[cfg(debug_assertions)]
    record(text);
    match *TABLE.read().unwrap() {
        Some(table) => table.get(text).map(String::as_str).unwrap_or(text),
        None => text,
    }
}

#[cfg(debug_assertions)]
fn record(text: &str) {
    use std::io::Write;
    static SEEN: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let Ok(path) = std::env::var("RUSTSTRAP_I18N_DUMP") else {
        return;
    };
    if text.trim().is_empty() {
        return;
    }
    let seen = SEEN.get_or_init(Default::default);
    if seen.lock().unwrap().insert(text.to_string())
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    {
        let _ = writeln!(f, "{}", serde_json::to_string(text).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_parses_and_keeps_placeholders() {
        for lang in LANGUAGES {
            let table: HashMap<String, String> = serde_json::from_str(lang.data).expect(lang.code);
            for (en, translated) in &table {
                assert_eq!(
                    en.matches("{}").count(),
                    translated.matches("{}").count(),
                    "{}: {en}",
                    lang.code
                );
                assert!(!translated.trim().is_empty(), "{}: {en}", lang.code);
            }
        }
    }
}

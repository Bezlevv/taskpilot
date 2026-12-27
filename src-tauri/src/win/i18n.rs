use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(code: &str) {
    LANG.store(if code == "en" { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn is_en() -> bool {
    LANG.load(Ordering::Relaxed) == 1
}

pub fn tr(ru: &str, en: &str) -> String {
    if is_en() {
        en.to_string()
    } else {
        ru.to_string()
    }
}

pub fn t(ru: &'static str, en: &'static str) -> &'static str {
    if is_en() {
        en
    } else {
        ru
    }
}

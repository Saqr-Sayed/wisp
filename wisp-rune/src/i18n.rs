//! Arabic/English strings shared with the Vue UI (`wisp-ui/src/i18n`).

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Lang::Ar)
    }
}

/// Resolve the stored `language` setting (`auto`/`ar`/`en`), falling back to
/// the system locale with Arabic as the default.
pub fn resolve_lang(setting: &str) -> Lang {
    match setting.trim().to_ascii_lowercase().as_str() {
        "ar" => Lang::Ar,
        "en" => Lang::En,
        _ => {
            let locale = std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LC_MESSAGES"))
                .or_else(|_| std::env::var("LANG"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if locale.starts_with("en") { Lang::En } else { Lang::Ar }
        }
    }
}

fn table(lang: Lang) -> &'static HashMap<String, String> {
    static AR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    match lang {
        Lang::Ar => AR.get_or_init(|| parse(include_str!("../../wisp-ui/src/i18n/ar.json"))),
        Lang::En => EN.get_or_init(|| parse(include_str!("../../wisp-ui/src/i18n/en.json"))),
    }
}

fn parse(src: &str) -> HashMap<String, String> {
    serde_json::from_str(src).unwrap_or_default()
}

/// Localized string; unknown keys return the key unchanged.
pub fn t(lang: Lang, key: &str) -> String {
    match key {
        "app.banner.dismiss" => return if lang == Lang::Ar { "إخفاء" } else { "Dismiss" }.to_string(),
        "app.viewAll" => return if lang == Lang::Ar { "عرض الكل" } else { "View all" }.to_string(),
        "timeline.now" => return if lang == Lang::Ar { "الآن" } else { "Now" }.to_string(),
        "tray.show" => return if lang == Lang::Ar { "إظهار Wisp" } else { "Show Wisp" }.to_string(),
        "tray.quit" => return if lang == Lang::Ar { "خروج" } else { "Quit" }.to_string(),
        "settings.startup.label" => {
            return if lang == Lang::Ar { "التشغيل عند تسجيل الدخول" } else { "Launch at login" }.to_string()
        }
        "settings.startup.hint" => {
            return if lang == Lang::Ar {
                "تشغيل Wisp تلقائياً عند تسجيل الدخول"
            } else {
                "Start Wisp automatically when you sign in"
            }
            .to_string()
        }
        _ => {}
    }
    table(lang).get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// Localized string with `{name}` placeholders replaced.
pub fn tf(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut s = t(lang, key);
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

/// Display label for a category key (built-in keys map through `category.*`).
pub fn category_label(lang: Lang, key: &str) -> String {
    if key.is_empty() {
        return t(lang, "category.other");
    }
    let lookup = format!("category.{key}");
    let translated = t(lang, &lookup);
    if translated != lookup { translated } else { key.to_string() }
}

/// System-event label: `event.<detail>` when translated, else the detail.
pub fn event_label(lang: Lang, detail: &str) -> String {
    let lookup = format!("event.{detail}");
    let translated = t(lang, &lookup);
    if translated != lookup { translated } else { detail.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_and_english_placeholders() {
        let ar = tf(Lang::Ar, "timeline.empty.results", &[("q", "wisp")]);
        assert!(ar.contains("wisp"));
        assert!(ar.contains("لا نتائج"));
        let en = tf(Lang::En, "analysis.section.items", &[("n", "3")]);
        assert_eq!(en, "3 items");
    }

    #[test]
    fn labels_fall_back_for_custom_names() {
        assert_eq!(category_label(Lang::En, "media"), "Media");
        assert_eq!(category_label(Lang::En, "custom"), "custom");
        assert_eq!(event_label(Lang::En, "boot"), "System boot");
        assert_eq!(event_label(Lang::En, "custom_event"), "custom_event");
    }

    #[test]
    fn explicit_language_setting_wins() {
        assert_eq!(resolve_lang("ar"), Lang::Ar);
        assert_eq!(resolve_lang("en"), Lang::En);
        assert_eq!(resolve_lang("auto"), resolve_lang(""));
    }
}

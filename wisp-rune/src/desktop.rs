//! System tray and desktop-integration helpers for the Rune frontend.

use std::sync::{Arc, Mutex};

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::i18n::{self, Lang};
use crate::State;

pub const APP_ID: &str = "com.saqr.wisp";

pub type TraySlot = Arc<Mutex<Option<(Tray, Lang)>>>;

pub fn new_tray_slot() -> TraySlot {
    Arc::new(Mutex::new(None))
}

fn menu(lang: Lang) -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", i18n::t(lang, "tray.show")),
        TrayItem::Separator,
        TrayItem::action("quit", i18n::t(lang, "tray.quit")),
    ]
}

fn tooltip(lang: Lang) -> String {
    if lang == Lang::Ar { "Wisp — تتبع النشاط" } else { "Wisp — activity tracker" }.to_string()
}

fn tray_icon() -> TrayIcon {
    TrayIcon::from_png_resized(include_bytes!("../assets/tray-icon.png"), 64)
        .expect("embedded tray icon is a valid PNG")
}

/// Install the tray icon once the first frame is ready. The returned tray lives
/// in `slot`, which State keeps alive for the rest of the app's run.
pub fn install_tray(handle: AppHandle<State>, slot: TraySlot) {
    let lang = i18n::resolve_lang("auto");
    let spec = TraySpec::new(APP_ID, "Wisp", tray_icon())
        .tooltip(tooltip(lang))
        .menu(menu(lang));
    let event_handle = handle.clone();
    match Tray::new(spec, move |event: TrayEvent| match event {
        TrayEvent::Activate { token } => {
            if let Some(token) = token {
                event_handle.activate(token);
            } else {
                event_handle.open();
            }
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => event_handle.open(),
            "quit" => event_handle.quit(),
            _ => {}
        },
        _ => {}
    }) {
        Ok(tray) => {
            if let Ok(mut guard) = slot.lock() {
                *guard = Some((tray, lang));
            }
            handle.update(|s, _| s.sync_tray_menu());
        }
        Err(err) => eprintln!("wisp-rune: tray unavailable: {err}"),
    }
}

pub fn tray_visible(slot: Option<&TraySlot>) -> bool {
    slot.and_then(|slot| slot.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|(tray, _)| tray.host_shown()))
        .unwrap_or(false)
}

pub fn sync_tray_language(slot: &TraySlot, lang: Lang) {
    let Ok(mut guard) = slot.lock() else { return };
    let Some((tray, current)) = guard.as_mut() else { return };
    if *current == lang {
        return;
    }
    tray.set_menu(menu(lang));
    tray.set_tooltip(tooltip(lang));
    *current = lang;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_is_valid_rgba() {
        let icon = tray_icon();
        assert_eq!(icon.bitmap_count(), 1);
    }

    #[test]
    fn tray_visibility_defaults_to_false() {
        assert!(!tray_visible(None));
        let slot = new_tray_slot();
        assert!(!tray_visible(Some(&slot)));
    }
}

use chrono::{Local, TimeZone};
use rune::tok::type_;
use rune::{Color, Cursor, El, TextEdit, TextStyle, col, el, text, text_input};

use crate::theme::Palette;

pub const BODY: TextStyle = type_::BODY;

pub fn style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

pub fn clock(ts: i64) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

pub fn panel(p: Palette) -> El {
    col()
        .w_full()
        .fill(p.surface)
        .border(1.0, p.border)
        .radius(14.0)
        .padding(20.0)
        .gap(14.0)
        .shadow(1.0, 2.0, p.shadow)
        .shadow(2.0, 4.0, p.shadow)
}

pub fn field(edit: &TextEdit, p: Palette, height: f32) -> El {
    text_input(edit, BODY)
        .color(p.ink)
        .h(height)
        .px(12.0)
        .radius(10.0)
        .fill(p.surface_soft)
        .border(1.0, p.border)
        .focus_border(p.accent)
}

pub fn pill(key: impl Into<String>, label: &str, active: bool, p: Palette) -> El {
    let key = key.into();
    el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .px(14.0)
        .py(7.0)
        .radius(999.0)
        .fill(if active { p.accent } else { Color::TRANSPARENT })
        .hover_fill(if active { p.accent.brightness(1.05) } else { p.surface_soft.alpha(0.8) })
        .press_fill(if active { p.accent.brightness(0.92) } else { p.surface_soft })
        .child(
            text(label.to_string())
                .font(style(13.0, if active { 800.0 } else { 700.0 }))
                .color(if active { p.accent_ink } else { p.ink_muted }),
        )
}

pub fn text_button(key: impl Into<String>, label: &str, p: Palette, danger: bool) -> El {
    let key = key.into();
    el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .px(10.0)
        .py(6.0)
        .radius(9.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, p.border)
        .hover_fill(p.surface_soft)
        .press_fill(p.border)
        .child(
            text(label.to_string())
                .font(style(12.5, 700.0))
                .color(if danger { p.danger } else { p.ink_muted }),
        )
}

/// Small filled primary action.
pub fn primary_button(key: impl Into<String>, label: &str, p: Palette) -> El {
    let key = key.into();
    el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .px(12.0)
        .py(6.0)
        .radius(9.0)
        .fill(p.accent)
        .hover_fill(p.accent.brightness(1.07))
        .press_fill(p.accent.brightness(0.92))
        .child(text(label.to_string()).font(style(12.5, 800.0)).color(p.accent_ink))
}

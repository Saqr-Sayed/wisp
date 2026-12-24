use chrono::{Local, TimeZone};
use rune::tok::type_;
use rune::{Color, Cursor, El, TextEdit, TextStyle, col, el, text, text_input};

use crate::theme::Palette;

pub const LABEL: TextStyle = type_::LABEL;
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
        .padding(16.0)
        .gap(12.0)
}

pub fn field(edit: &TextEdit, p: Palette, height: f32) -> El {
    text_input(edit, BODY)
        .color(p.ink)
        .h(height)
        .px(10.0)
        .radius(8.0)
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
        .px(10.0)
        .py(5.0)
        .radius(9.0)
        .fill(if active { p.accent } else { Color::TRANSPARENT })
        .hover_fill(if active { p.accent.brightness(1.05) } else { p.surface_soft.alpha(0.8) })
        .press_fill(if active { p.accent.brightness(0.92) } else { p.surface_soft })
        .child(
            text(label.to_string())
                .font(LABEL)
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
        .px(8.0)
        .py(4.0)
        .radius(7.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, p.border)
        .hover_fill(p.surface_soft)
        .press_fill(p.border)
        .child(
            text(label.to_string())
                .font(style(11.5, 600.0))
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
        .px(10.0)
        .py(4.0)
        .radius(7.0)
        .fill(p.accent)
        .hover_fill(p.accent.brightness(1.07))
        .press_fill(p.accent.brightness(0.92))
        .child(text(label.to_string()).font(style(11.5, 700.0)).color(p.accent_ink))
}

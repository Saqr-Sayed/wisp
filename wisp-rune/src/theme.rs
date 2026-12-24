//! Rose palette and category colours matching `wisp-ui/src/style.css`.

use rune::Color;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub surface_soft: Color,
    pub border: Color,
    pub ink: Color,
    pub ink_muted: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub shadow: Color,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color::srgb(0x17130e),
            surface: Color::srgb(0x241e17),
            surface_soft: Color::srgb(0x201a12),
            border: Color::srgb(0x33291f),
            ink: Color::srgb(0xf5f0e8),
            ink_muted: Color::srgb(0xb5a992),
            accent: Color::srgb(0xff5c8a),
            accent_ink: Color::srgb(0x1c1917),
            danger: Color::srgb(0xf87171),
            danger_soft: Color::srgb(0x3a1d1d),
            shadow: Color::srgb(0x000000).alpha(0.32),
        }
    } else {
        Palette {
            bg: Color::srgb(0xfdf0ec),
            surface: Color::srgb(0xffffff),
            surface_soft: Color::srgb(0xf9e0d5),
            border: Color::srgb(0xf5d5c9),
            ink: Color::srgb(0x1c1917),
            ink_muted: Color::srgb(0x6b6459),
            accent: Color::srgb(0xe94560),
            accent_ink: Color::srgb(0xffffff),
            danger: Color::srgb(0xdc2626),
            danger_soft: Color::srgb(0xfef2f2),
            shadow: Color::srgb(0xe94560).alpha(0.10),
        }
    }
}

/// Built-in category colour from the stylesheet (custom categories carry their own hex).
pub fn category_color(category: &str, dark: bool, custom: Option<&str>) -> Color {
    if let Some(hex) = custom.and_then(parse_hex) {
        return hex;
    }
    let key = if category.is_empty() { "other" } else { category };
    let rgb = match (key, dark) {
        ("media", false) => 0xe94560,
        ("media", true) => 0xff5c8a,
        ("reading", false) => 0x16a34a,
        ("reading", true) => 0x34d399,
        ("games", false) => 0x9333ea,
        ("games", true) => 0xc084fc,
        ("entertainment", false) => 0xf59e0b,
        ("entertainment", true) => 0xfbbf24,
        ("productivity", false) => 0x2563eb,
        ("productivity", true) => 0x60a5fa,
        ("browsing", false) => 0x64748b,
        ("browsing", true) => 0x94a3b8,
        ("other", false) => 0x8a7f6e,
        ("other", true) => 0xa8a29e,
        (_, false) => 0x8a7f6e,
        (_, true) => 0xa8a29e,
    };
    Color::srgb(rgb)
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 && h.len() != 8 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    if h.len() == 6 {
        Some(Color::srgb(v))
    } else {
        Some(Color::srgba(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_and_fallback_category_colors() {
        assert!(parse_hex("#16a34a").is_some());
        assert!(parse_hex("nope").is_none());
        assert_eq!(category_color("media", true, None), Color::srgb(0xff5c8a));
        assert_eq!(category_color("weird", false, Some("#112233")), parse_hex("#112233").unwrap());
        assert!(palette(true).bg != palette(false).bg);
    }
}

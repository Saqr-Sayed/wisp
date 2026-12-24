//! Episode-label parsing ported verbatim from `AnalysisTab.vue#parseEpisode`.
//!
//! Label → (season, episode) for numeric sorting:
//! "SpongeBob S01E03" → (1,3), "الدرس 26" → (0,26), "Show 3x05" → (3,5);
//! no match → (0,0). AR-Indic digits (٠-٩, ۰-۹) are normalized first.

/// Map Eastern Arabic (U+0660-669) and Extended Arabic (U+06F0-6F9) digits to Latin.
fn normalize_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{0660}'..='\u{0669}' => (b'0' + (c as u8 - 0x60)) as char,
            '\u{06F0}'..='\u{06F9}' => (b'0' + (c as u8 - 0xF0)) as char,
            _ => c,
        })
        .collect()
}

/// `Name S01E03` (case-insensitive, non-empty prefix required).
fn parse_sxxexx(t: &str) -> Option<(u32, u32)> {
    let b = t.as_bytes();
    let mut i = b.len();
    let mut n = 0;
    while i > 0 && b[i - 1].is_ascii_digit() && n < 3 {
        i -= 1;
        n += 1;
    }
    if n == 0 || (i > 0 && b[i - 1].is_ascii_digit()) {
        // No digits, or a longer run than E\d{1,3} can match (regex backtracking fails too).
        return None;
    }
    let ep: u32 = t[i..].parse().ok()?;
    if i == 0 || !matches!(b[i - 1], b'e' | b'E') {
        return None;
    }
    i -= 1;
    let ep_end = i;
    let mut m = 0;
    while i > 0 && b[i - 1].is_ascii_digit() && m < 2 {
        i -= 1;
        m += 1;
    }
    if m == 0 {
        return None;
    }
    let season: u32 = t[i..ep_end].parse().ok()?;
    if i == 0 || !matches!(b[i - 1], b's' | b'S') {
        return None;
    }
    i -= 1;
    while i > 0 && b[i - 1].is_ascii_whitespace() {
        i -= 1;
    }
    if i == 0 {
        return None;
    }
    Some((season, ep))
}

/// `Show 3x05` (lowercase x only, prefix optional).
fn parse_nxm(t: &str) -> Option<(u32, u32)> {
    let b = t.as_bytes();
    let mut i = b.len();
    let mut n = 0;
    while i > 0 && b[i - 1].is_ascii_digit() && n < 3 {
        i -= 1;
        n += 1;
    }
    if n == 0 || (i > 0 && b[i - 1].is_ascii_digit()) {
        return None;
    }
    let ep: u32 = t[i..].parse().ok()?;
    if i == 0 || b[i - 1] != b'x' {
        return None;
    }
    i -= 1;
    let ep_end = i;
    let mut m = 0;
    while i > 0 && b[i - 1].is_ascii_digit() && m < 2 {
        i -= 1;
        m += 1;
    }
    if m == 0 {
        return None;
    }
    let season: u32 = t[i..ep_end].parse().ok()?;
    let _ = i;
    Some((season, ep))
}

/// Trailing ASCII digit run (at most `max` chars), returning (head, digits).
fn split_trailing_digits(t: &str, max: usize) -> Option<(&str, u32)> {
    let b = t.as_bytes();
    let mut i = b.len();
    let mut n = 0;
    while i > 0 && b[i - 1].is_ascii_digit() && n < max {
        i -= 1;
        n += 1;
    }
    if n == 0 || (i > 0 && b[i - 1].is_ascii_digit()) {
        // Zero digits, or more digits than `max` (regex backtracking fails there too).
        return None;
    }
    let num: u32 = t[i..].parse().ok()?;
    Some((&t[..i], num))
}

/// `(الحلقة|الدرس|الجزء) <n>` at the end.
fn parse_arabic(t: &str) -> Option<(u32, u32)> {
    // Arabic branch allows any digit count.
    let b = t.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == b.len() {
        return None;
    }
    let num: u32 = t[i..].parse().ok()?;
    let head = t[..i].trim_end();
    for kw in ["الحلقة", "الدرس", "الجزء"] {
        if head.ends_with(kw) {
            return Some((0, num));
        }
    }
    None
}

/// `ep[.]/episode <n>` at the end (case-insensitive).
fn parse_ep_prefix(t: &str) -> Option<(u32, u32)> {
    let up = t.to_uppercase();
    let (head, num) = split_trailing_digits(&up, 3)?;
    let head = head.trim_end();
    if head.ends_with("EPISODE") || head.ends_with("EP.") || head.ends_with("EP") {
        Some((0, num))
    } else {
        None
    }
}

/// Parse an episode label into (season, episode) for numeric sorting.
pub fn parse_episode(label: &str) -> (u32, u32) {
    let t = normalize_digits(label);
    if let Some(r) = parse_sxxexx(&t) {
        return r;
    }
    if let Some(r) = parse_nxm(&t) {
        return r;
    }
    if let Some(r) = parse_arabic(&t) {
        return r;
    }
    if let Some(r) = parse_ep_prefix(&t) {
        return r;
    }
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sxxexx() {
        assert_eq!(parse_episode("SpongeBob S01E03"), (1, 3));
        assert_eq!(parse_episode("show s2e10"), (2, 10));
    }

    #[test]
    fn parse_nxm() {
        assert_eq!(parse_episode("Show 3x05"), (3, 5));
    }

    #[test]
    fn parse_arabic_words() {
        assert_eq!(parse_episode("الدرس 26"), (0, 26));
        assert_eq!(parse_episode("الحلقة 12"), (0, 12));
        assert_eq!(parse_episode("الجزء 3"), (0, 3));
    }

    #[test]
    fn parse_ar_indic_digits() {
        assert_eq!(parse_episode("الحلقة ٧"), (0, 7));
        assert_eq!(parse_episode("الدرس ٢٦"), (0, 26));
    }

    #[test]
    fn parse_ep_prefix_and_nomatch() {
        assert_eq!(parse_episode("Show ep 7"), (0, 7));
        assert_eq!(parse_episode("Show episode 12"), (0, 12));
        assert_eq!(parse_episode("no match here"), (0, 0));
    }
}

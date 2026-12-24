//! Category color cache ported from `wisp-ui/src/lib/dbus.ts`
//! (`setCategoryCache` / `categoryColor`, fallback `#8a7f6e`).
//!
//! Label localization (`categoryLabel`, `CATEGORY_LABELS`) stays in the UI
//! layer (gettext); this module only caches name → color.

use std::collections::HashMap;
use std::sync::Mutex;

/// Default color for unknown categories (matches TS fallback).
pub const FALLBACK_COLOR: &str = "#8a7f6e";

static CACHE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Refresh the cache after startup or after editing categories.
pub fn set_category_cache(cats: Vec<(String, String)>) {
    *CACHE.lock().unwrap() = Some(cats.into_iter().collect());
}

/// Cached color for a category, or the fallback when unknown.
pub fn category_color(cat: &str) -> String {
    CACHE
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(cat).cloned())
        .unwrap_or_else(|| FALLBACK_COLOR.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // NOTE: single test — the cache is process-global and Rust runs tests
    // in parallel threads, so split tests would race on set/verify.
    #[test]
    fn color_cache_hit_and_fallback() {
        set_category_cache(vec![("أخرى".to_string(), "#123456".to_string())]);
        assert_eq!(category_color("أخرى"), "#123456");
        assert_eq!(category_color("missing"), "#8a7f6e");
        set_category_cache(vec![]);
        assert_eq!(category_color("أخرى"), "#8a7f6e");
    }
}

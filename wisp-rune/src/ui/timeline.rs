use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, col, el, row, text};

use super::common;
use crate::data::TimelineRow;
use crate::i18n::{category_label, event_label, t, tf, Lang};
use crate::logic::format::{event_duration, format_duration};
use crate::theme::Palette;
use crate::State;

fn badge(label: String, color: Color) -> El {
    el()
        .px(9.0)
        .py(3.0)
        .radius(999.0)
        .fill(color.alpha(0.16))
        .shrink()
        .child(
            text(label)
                .font(common::style(11.5, 700.0))
                .color(color),
        )
}

fn row_el(
    r: &TimelineRow,
    expanded: bool,
    p: Palette,
    lang: Lang,
    now: i64,
    category_colors: &dyn Fn(&str) -> Color,
) -> El {
    let id = r.id;
    let mut entry = col()
        .w_full()
        .py(9.0)
        .px(10.0)
        .gap(6.0)
        .radius(10.0)
        .fill(if expanded { p.surface_soft } else { Color::TRANSPARENT })
        .hover_fill(p.surface_soft)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| {
            if s.expanded_id == Some(id) {
                s.expanded_id = None;
            } else {
                s.expanded_id = Some(id);
            }
        });

    let time = common::clock(r.start_time);
    let mut line = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(
            text(time)
                .font(common::style(12.5, 600.0))
                .color(p.ink_muted)
                .w(50.0)
                .shrink(),
        );

    if r.is_system() {
        let label = event_label(lang, &r.detail);
        line = line.child(badge(label, p.ink_muted));
        if !r.window_title.is_empty() {
            line = line.child(
                text(r.window_title.clone())
                    .font(common::style(13.5, 600.0).italic())
                    .color(p.ink)
                    .grow(1.0)
                    .truncate(),
            );
        } else {
            line = line.child(el().grow(1.0));
        }
        if let Some(dur) = r.duration {
            line = line.child(
                text(format_duration(Some(dur.max(0))))
                    .font(common::style(12.5, 600.0))
                    .color(p.ink_muted)
                    .w(74.0)
                    .shrink(),
            );
        }
    } else {
        let cat = r.category.clone();
        let cat_label = category_label(lang, &cat);
        let color = category_colors(&cat);
        line = line
            .child(badge(cat_label.clone(), color))
            .child(
                text(r.app_label())
                    .font(common::style(14.0, 700.0))
                    .color(p.ink)
                    .shrink(),
            );
        if !r.site.is_empty() {
            line = line.child(
                text(r.site.clone())
                    .font(common::style(12.5, 700.0))
                    .color(p.accent)
                    .shrink(),
            );
        }
        line = line.child(
            text(r.window_title.clone())
                .font(common::style(13.5, 500.0))
                .color(p.ink_muted)
                .grow(1.0)
                .truncate(),
        );
        let secs = event_duration(r.start_time, r.duration, now).max(0);
        line = line.child(
            text(format_duration(Some(secs)))
                .font(common::style(12.5, 600.0))
                .color(p.ink_muted)
                .w(74.0)
                .shrink(),
        );
    }
    entry = entry.child(line);

    if expanded {
        let mut detail = col()
            .w_full()
            .gap(4.0)
            .padding(12.0)
            .radius(10.0)
            .fill(p.surface_soft);
        let start = common::clock(r.start_time);
        let end = r
            .end_time
            .map(common::clock)
            .unwrap_or_else(|| t(lang, "timeline.now"));
        if r.is_system() {
            let label = event_label(lang, &r.detail);
            detail = detail.child(detail_line(format!("{label} — {start} → {end}"), p));
            if let Some(dur) = r.duration {
                detail = detail.child(detail_line(
                    format!(
                        "{}: {}",
                        t(lang, "timeline.duration"),
                        format_duration(Some(dur.max(0)))
                    ),
                    p,
                ));
            }
            if !r.window_title.is_empty() {
                detail = detail.child(detail_line(r.window_title.clone(), p));
            }
        } else {
            let secs = event_duration(r.start_time, r.duration, now).max(0);
            detail = detail
                .child(detail_line(format!("{start} → {end}"), p))
                .child(detail_line(
                    format!(
                        "{}: {}",
                        t(lang, "timeline.duration"),
                        format_duration(Some(secs))
                    ),
                    p,
                ))
                .child(detail_line(category_label(lang, &r.category), p));
            if !r.site.is_empty() {
                detail = detail.child(detail_line(r.site.clone(), p));
            }
            let series_episode: Vec<String> = [r.series.clone(), r.episode.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if !series_episode.is_empty() {
                detail = detail.child(detail_line(series_episode.join(" · "), p));
            }
            if !r.window_title.is_empty() {
                detail = detail.child(detail_line(r.window_title.clone(), p));
            }
        }
        entry = entry.child(detail);
    }
    entry
}

fn detail_line(value: String, p: Palette) -> El {
    text(value)
        .font(common::style(13.0, 500.0))
        .color(p.ink_muted)
        .wrap()
}

const ROW_ESTIMATE: f32 = 42.0;

fn rows_version(prefix: &str, rows: &[TimelineRow]) -> u64 {
    let mut hasher = DefaultHasher::new();
    prefix.hash(&mut hasher);
    rows.len().hash(&mut hasher);
    for row in rows {
        row.id.hash(&mut hasher);
    }
    hasher.finish()
}

pub fn page(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    let searching = !s.searched.text.trim().is_empty();
    let count = if searching {
        s.snapshot.search_results.len()
    } else {
        s.snapshot.logs.len()
    };
    let count_label = tf(lang, "timeline.eventCount", &[("n", &count.to_string())]);
    let head = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            text(count_label)
                .font(common::style(13.0, 600.0))
                .color(p.ink_muted),
        );

    let mut card = common::panel(p)
        .key("timeline-card")
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(12.0)
        .child(head);

    if !s.snapshot.ribbon.is_empty() {
        let mut ribbon = row().key("tl-ribbon").w_full().h(12.0).gap(3.0);
        for (cat, secs) in &s.snapshot.ribbon {
            let color = s.category_custom_color(cat, dark);
            ribbon = ribbon.child(
                el().key(format!("rib-{cat}"))
                    .grow((*secs).max(1) as f32)
                    .h(12.0)
                    .radius(6.0)
                    .fill(color),
            );
        }
        card = card.child(ribbon);
    }

    let mut search_row = row().w_full().gap(8.0).center_y().child(
        common::field(&s.searched, p, 40.0)
            .key("tl-search")
            .label(t(lang, "timeline.searchPlaceholder"))
            .radius(999.0)
            .px(16.0)
            .placeholder(t(lang, "timeline.searchPlaceholder"), p.ink_muted)
            .grow(1.0)
            .on_edit(|s: &mut State| &mut s.searched)
            .on_input_change(|s: &mut State, _tx: &mut rune::Tx| {
                s.expanded_id = None;
                s.refresh();
            }),
    );
    if searching {
        search_row = search_row.child(
            common::text_button("tl-clear", "✕", p, false).on_press(|s: &mut State| {
                s.searched.replace_text("");
                s.expanded_id = None;
                s.refresh();
            }),
        );
    }
    card = card.child(search_row);

    let mut list = col()
        .key("tl-list")
        .w_full()
        .gap(3.0)
        .growth(GrowthSpec::default());
    if searching {
        if s.snapshot.search_results.is_empty() {
            list = list.child(empty_row(
                tf(lang, "timeline.empty.results", &[("q", &s.searched.text)]),
                p,
            ));
        } else {
            list = list
                .virtual_rows(
                    s.snapshot.search_results.len(),
                    ROW_ESTIMATE,
                    |s: &State, i| Cow::Owned(format!("search-{}", s.snapshot.search_results[i].id)),
                    move |s: &State, i| {
                        let r = &s.snapshot.search_results[i];
                        let color_fn = |cat: &str| s.category_custom_color(cat, dark);
                        row_el(r, s.expanded_id == Some(r.id), p, lang, s.snapshot.now, &color_fn)
                    },
                )
                .virtual_rows_version(rows_version("search", &s.snapshot.search_results));
        }
    } else if s.snapshot.logs.is_empty() {
        list = list.child(empty_row(t(lang, "timeline.empty.events"), p));
    } else {
        list = list
            .virtual_rows(
                s.snapshot.logs.len(),
                ROW_ESTIMATE,
                |s: &State, i| Cow::Owned(format!("log-{}", s.snapshot.logs[i].id)),
                move |s: &State, i| {
                    let r = &s.snapshot.logs[i];
                    let color_fn = |cat: &str| s.category_custom_color(cat, dark);
                    row_el(r, s.expanded_id == Some(r.id), p, lang, s.snapshot.now, &color_fn)
                },
            )
            .virtual_rows_version(rows_version("log", &s.snapshot.logs));
    }

    card = card.child(
        col()
            .key("tl-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(list),
    );
    card
}

fn empty_row(msg: String, p: Palette) -> El {
    col()
        .key("tl-empty")
        .w_full()
        .center()
        .min_h(200.0)
        .child(
            text(msg)
                .font(common::style(14.0, 500.0))
                .color(p.ink_muted),
        )
}

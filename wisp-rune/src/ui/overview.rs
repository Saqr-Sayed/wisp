use std::collections::HashMap;

use chrono::{Datelike, Local, TimeZone};
use rune::{Color, Cursor, El, LineCap, ScrollSpec, Shape, canvas, col, el, row, text};

use super::common;
use crate::data::TimelineRow;
use crate::i18n::{category_label, event_label, t, tf, Lang};
use crate::logic::dates;
use crate::logic::format::{event_duration, format_duration};
use crate::logic::overview::ComputedOverview;
use crate::theme::Palette;
use crate::{GroupBy, Period, State, View};

const CHART_H: f32 = 150.0;

fn week_title(s: &State, lang: Lang) -> String {
    if s.week_offset == 0 {
        return t(lang, "overview.thisWeek");
    }
    let days = dates::days_of_week(s.week_offset);
    let (Some(&first), Some(&last)) = (days.first(), days.last()) else {
        return t(lang, "overview.thisWeek");
    };
    let a = Local
        .timestamp_opt(first, 0)
        .single()
        .map(|d| d.day().to_string())
        .unwrap_or_default();
    let b = Local
        .timestamp_opt(last, 0)
        .single()
        .map(|d| d.day().to_string())
        .unwrap_or_default();
    let month = Local
        .timestamp_opt(last, 0)
        .single()
        .map(|d| t(lang, &format!("months.{}", d.month0())))
        .unwrap_or_default();
    tf(
        lang,
        "overview.weekRange.format",
        &[("a", &a), ("b", &b), ("month", &month)],
    )
}

fn range_label(s: &State, lang: Lang) -> String {
    match s.period {
        Period::Day => week_title(s, lang),
        Period::Week => t(lang, "overview.last8Weeks"),
        Period::Month => Local
            .timestamp_opt(s.selected_day, 0)
            .single()
            .map(|d| d.year().to_string())
            .unwrap_or_default(),
    }
}

fn select_column(s: &mut State, period: Period, index: usize) {
    match period {
        Period::Day => s.select_day(index),
        Period::Week => {
            let offset = 7i64 - index as i64;
            if let Some(&mid) = dates::days_of_week(offset).first() {
                let dow = dates::dow(s.selected_day);
                if let Some(&day) = dates::days_of_week(offset).get(dow as usize) {
                    s.selected_day = day;
                } else {
                    s.selected_day = mid;
                }
                s.refresh();
            }
        }
        Period::Month => {
            let year = Local
                .timestamp_opt(s.selected_day, 0)
                .single()
                .map(|d| d.year())
                .unwrap_or(1970);
            if let Some(dt) = Local.with_ymd_and_hms(year, index as u32 + 1, 1, 0, 0, 0).single() {
                s.selected_day = dt.timestamp();
                s.refresh();
            }
        }
    }
}

fn nav_button(key: &'static str, glyph: &str, enabled: bool, p: Palette, prev: bool) -> El {
    let label = if prev { "previous" } else { "next" };
    let base = el()
        .key(key)
        .size(32.0, 32.0)
        .center()
        .radius(10.0)
        .fill(if enabled { p.surface_soft } else { Color::TRANSPARENT })
        .border(1.0, if enabled { p.border } else { Color::TRANSPARENT });
    let glyph = text(glyph.to_string())
        .mirror_in_rtl()
        .font(common::style(18.0, 700.0))
        .color(if enabled { p.ink } else { p.ink_muted.alpha(0.35) });
    if enabled {
        base.key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .hover_fill(p.surface_soft)
            .press_fill(p.border)
            .on_press(move |s: &mut State| {
                if prev {
                    s.nav_prev();
                } else {
                    s.nav_next();
                }
            })
            .child(glyph)
    } else {
        base.child(glyph)
    }
}

fn day_title(s: &State, lang: Lang) -> String {
    let Some(dt) = Local.timestamp_opt(s.selected_day, 0).single() else {
        return range_label(s, lang);
    };
    let weekday = t(lang, &format!("weekdays.full.{}", dates::dow(s.selected_day) % 7));
    let month = t(lang, &format!("months.{}", dt.month0()));
    if lang == Lang::Ar {
        format!("{weekday}، {} {month}", dt.day())
    } else {
        format!("{weekday}, {} {month}", dt.day())
    }
}

pub fn page(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    let Some(ov) = s.snapshot.overview.as_ref() else {
        return col()
            .key("overview-loading")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .child(text("…").font(common::style(20.0, 600.0)).color(p.ink_muted));
    };

    let range = if s.period == Period::Day {
        day_title(s, lang)
    } else {
        range_label(s, lang)
    };
    let nav_enabled = s.period != Period::Week;
    let head = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            text(range)
                .font(common::style(16.0, 900.0))
                .color(p.ink),
        )
        .child(el().grow(1.0))
        .child(nav_button("ov-prev", "‹", nav_enabled, p, true))
        .child(nav_button("ov-next", "›", nav_enabled, p, false));

    let (card1_label, card1_avg_label, card2_label, card2_avg_label) = match s.period {
        Period::Day => (
            t(lang, "overview.today"),
            t(lang, "overview.avgDayLabel"),
            week_title(s, lang),
            t(lang, "overview.avgWeekLabel"),
        ),
        Period::Week => (
            t(lang, "overview.thisWeek"),
            t(lang, "overview.avgWeekLabel"),
            t(lang, "overview.thisMonth"),
            t(lang, "overview.avgMonthLabel"),
        ),
        Period::Month => (
            t(lang, "overview.thisMonth"),
            t(lang, "overview.avgMonthLabel"),
            t(lang, "overview.thisYear"),
            t(lang, "overview.avgMonthLabel"),
        ),
    };

    let cards = col()
        .w(214.0)
        .shrink()
        .gap(10.0)
        .child(mini_card(
            card1_label.clone(),
            ov.card1_total,
            &card1_avg_label,
            ov.card1_avg,
            p.accent,
            p,
        ))
        .child(mini_card(
            card2_label,
            ov.card2_total,
            &card2_avg_label,
            ov.card2_avg,
            p.ink,
            p,
        ));

    let chart = chart(s, ov, ov.avg_line_secs, p, lang, dark);

    let body = row()
        .w_full()
        .gap(20.0)
        .items_start()
        .child(cards)
        .child(chart);

    let top_card = common::panel(p)
        .key("overview-card")
        .padding(20.0)
        .shrink()
        .gap(14.0)
        .child(head)
        .child(body);

    let lower = row()
        .key("overview-lower")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .items_stretch()
        .child(analysis_summary(s, p, lang, dark))
        .child(timeline_preview(s, p, lang, dark));

    let right = col()
        .key("overview-main")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(14.0)
        .child(top_card)
        .child(lower);

    row()
        .key("overview-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .items_stretch()
        .child(gauge_card(s, ov, p, lang, dark, &card1_label, &card1_avg_label))
        .child(right)
}

fn arc_path(cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32) -> String {
    let (sx, sy) = (start_deg.to_radians(), end_deg.to_radians());
    let (x0, y0) = (cx + r * sx.cos(), cy + r * sx.sin());
    let (x1, y1) = (cx + r * sy.cos(), cy + r * sy.sin());
    let large = if end_deg - start_deg > 180.0 { 1 } else { 0 };
    format!("M {x0:.2} {y0:.2} A {r:.1} {r:.1} 0 {large} 1 {x1:.2} {y1:.2}")
}

fn ring_slices(s: &State, dark: bool) -> Vec<(String, i64, Color)> {
    let mut ribbon: Vec<(&str, i64)> = s
        .snapshot
        .ribbon
        .iter()
        .map(|(cat, secs)| (cat.as_str(), (*secs).max(0)))
        .filter(|(_, secs)| *secs > 0)
        .collect();
    ribbon.sort_by(|a, b| b.1.cmp(&a.1));
    let total: i64 = ribbon.iter().map(|(_, secs)| *secs).sum();
    if total <= 0 {
        return Vec::new();
    }
    let mut slices = Vec::new();
    let mut rest = 0i64;
    for (idx, (cat, secs)) in ribbon.iter().enumerate() {
        if idx < 3 {
            slices.push((
                category_label(s.lang(), cat),
                *secs,
                s.category_custom_color(cat, dark),
            ));
        } else {
            rest += *secs;
        }
    }
    if rest > 0 {
        slices.push((
            category_label(s.lang(), "other"),
            rest,
            s.category_custom_color("other", dark),
        ));
    }
    let _ = total;
    slices
}

fn gauge_card(
    s: &State,
    ov: &ComputedOverview,
    p: Palette,
    lang: Lang,
    dark: bool,
    card1_label: &str,
    card1_avg_label: &str,
) -> El {
    let slices = ring_slices(s, dark);
    let total: i64 = slices.iter().map(|(_, secs, _)| *secs).sum();

    // Ring: 200×200 view box, r=86, stroke=13, gaps of 5° between rounded slices.
    let track = "M 100 14 A 86 86 0 1 1 100 186 A 86 86 0 1 1 100 14";
    let mut shape = Shape::new()
        .stroke_svg(track, 13.0, LineCap::Round, p.track)
        .view_box(200.0, 200.0);
    if total > 0 {
        let gap = 5.0f32;
        let mut cursor = -90.0f32;
        for (_, secs, color) in &slices {
            let sweep = (*secs as f32 / total as f32) * 360.0;
            if sweep >= 359.5 {
                shape = shape.stroke_svg(track, 13.0, LineCap::Round, *color);
            } else if sweep > gap {
                let start = cursor + gap / 2.0;
                let end = cursor + sweep - gap / 2.0;
                let path = arc_path(100.0, 100.0, 86.0, start, end);
                shape = shape.stroke_svg(&path, 13.0, LineCap::Round, *color);
            }
            cursor += sweep;
        }
    }

    let delta = ov.card1_total - ov.card1_avg;
    let delta_color = if delta > 0 { p.positive } else { p.ink_muted };
    let delta_text = if delta == 0 {
        format!("{} {}", card1_avg_label, format_duration(Some(ov.card1_avg.max(0))))
    } else {
        let sign = if delta > 0 { "+" } else { "−" };
        format!(
            "{sign}{} {}",
            format_duration(Some(delta.abs())),
            t(lang, "overview.vsAverage")
        )
    };

    let ring = el()
        .size(196.0, 196.0)
        .center()
        .child(canvas(shape).size(196.0, 196.0))
        .child(
            el()
                .absolute(0.0, 0.0)
                .size(196.0, 196.0)
                .center()
                .child(
                    col()
                        .items_center()
                        .gap(2.0)
                        .child(
                            text(card1_label.to_string())
                                .font(common::style(11.5, 700.0))
                                .color(p.ink_muted),
                        )
                        .child(
                            text(format_duration(Some(ov.card1_total.max(0))))
                                .font(common::style(27.0, 900.0))
                                .color(p.ink),
                        )
                        .child(
                            text(delta_text)
                                .font(common::style(10.5, 700.0))
                                .color(delta_color),
                        ),
                ),
        );

    // 2×2 legend of the top three categories plus the combined remainder.
    let mut legend = col().w_full().gap(8.0);
    let mut idx = 0;
    let mut line_idx = 0;
    while idx < slices.len() {
        let mut line = row()
            .key(format!("ov-legend-row-{line_idx}"))
            .w_full()
            .gap(10.0)
            .items_center();
        for _ in 0..2 {
            if let Some((label, secs, color)) = slices.get(idx) {
                line = line.child(
                    row()
                        .key(format!("ov-legend-{idx}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .gap(6.0)
                        .child(el().size(7.0, 7.0).radius(4.0).fill(*color).shrink())
                        .child(
                            text(label.clone())
                                .font(common::style(12.0, 600.0))
                                .color(p.ink_muted)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(
                            text(format_duration(Some(*secs)))
                                .font(common::style(12.0, 700.0))
                                .color(p.ink)
                                .shrink(),
                        ),
                );
            }
            idx += 1;
        }
        legend = legend.child(line);
        line_idx += 1;
    }
    if slices.is_empty() {
        legend = legend.child(
            text(t(lang, "analysis.empty.data"))
                .key("ov-legend-empty")
                .font(common::style(12.5, 500.0))
                .color(p.ink_muted),
        );
    }

    // Weekly rhythm mini bars (selected column highlighted).
    let max_total = ov.columns.iter().map(|c| c.total_secs).max().unwrap_or(0).max(1);
    let bar_w = if ov.columns.len() > 8 { 10.0 } else { 14.0 };
    let mut rhythm = row().w_full().h(72.0).gap(4.0).items_end();
    for (idx, c) in ov.columns.iter().enumerate() {
        let frac = (c.total_secs.max(0) as f32 / max_total as f32).clamp(0.0, 1.0);
        let bar_h = (frac * 44.0).max(4.0);
        let color = if c.is_today {
            p.accent
        } else if c.is_selected {
            p.accent_2
        } else if dark {
            p.track.brightness(1.6)
        } else {
            p.border.brightness(0.86)
        };
        let label = match s.period {
            Period::Day => {
                let full = t(lang, &format!("weekdays.full.{}", idx % 7));
                full.chars().next().map(|ch| ch.to_string()).unwrap_or_default()
            }
            Period::Week | Period::Month => String::new(),
        };
        let mut item = col()
            .key(format!("ov-rhythm-{idx}"))
            .grow(1.0)
            .min_w(0.0)
            .gap(4.0)
            .items_center()
            .child(
                col()
                    .h(44.0)
                    .justify_end()
                    .items_center()
                    .child(el().w(bar_w).h(bar_h).radius(4.0).fill(color)),
            );
        if !label.is_empty() {
            item = item.child(
                text(label)
                    .font(common::style(9.5, if c.is_today { 800.0 } else { 600.0 }))
                    .color(if c.is_today { p.accent } else { p.ink_muted }),
            );
        }
        rhythm = rhythm.child(item);
    }

    // Top apps within the selected period (from timeline rows).
    let now = s.snapshot.now;
    let mut app_totals: HashMap<String, (i64, String)> = HashMap::new();
    for r in &s.snapshot.logs {
        if r.is_system() {
            continue;
        }
        let secs = event_duration(r.start_time, r.duration, now).max(0);
        if secs <= 0 {
            continue;
        }
        let entry = app_totals
            .entry(r.app_label())
            .or_insert((0, r.category.clone()));
        entry.0 += secs;
    }
    let mut top_apps: Vec<(String, i64, String)> = app_totals
        .into_iter()
        .map(|(app, (secs, cat))| (app, secs, cat))
        .collect();
    top_apps.sort_by(|a, b| b.1.cmp(&a.1));

    let mut card = common::panel(p)
        .key("overview-gauge")
        .w(296.0)
        .shrink()
        .h_full()
        .min_h(0.0)
        .padding(20.0)
        .gap(14.0)
        .items_center()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(t(lang, "overview.breakdown"))
                        .font(common::style(13.0, 800.0))
                        .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(el().size(7.0, 7.0).radius(4.0).fill(p.positive)),
        )
        .child(ring)
        .child(legend)
        .child(el().w_full().h(1.0).fill(p.border))
        .child(
            text(t(
                lang,
                if s.period == Period::Month {
                    "overview.rhythmYear"
                } else {
                    "overview.rhythm"
                },
            ))
            .font(common::style(12.5, 700.0))
            .color(p.ink_muted)
            .w_full(),
        )
        .child(rhythm);

    if !top_apps.is_empty() {
        card = card
            .child(el().key("ov-top-spacer").grow(1.0))
            .child(
                text(t(lang, "overview.topApps"))
                    .key("ov-top-title")
                    .font(common::style(12.5, 700.0))
                    .color(p.ink_muted)
                    .w_full(),
            );
        let mut list = col().key("ov-top-list").w_full().gap(8.0);
        for (idx, (app, secs, cat)) in top_apps.iter().take(5).enumerate() {
            let color = s.category_custom_color(cat, dark);
            list = list.child(
                row()
                    .key(format!("ov-top-{idx}"))
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(el().size(7.0, 7.0).radius(4.0).fill(color).shrink())
                    .child(
                        text(app.clone())
                            .font(common::style(12.5, 700.0))
                            .color(p.ink)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(format_duration(Some(*secs)))
                            .font(common::style(12.0, 600.0))
                            .color(p.ink_muted)
                            .shrink(),
                    ),
            );
        }
        card = card.child(list);
    }
    card
}

fn mini_card(
    label: String,
    total: i64,
    avg_label: &str,
    avg: i64,
    total_color: Color,
    p: Palette,
) -> El {
    col()
        .w_full()
        .padding(12.0)
        .gap(2.0)
        .fill(p.surface_soft)
        .border(1.0, p.border)
        .radius(12.0)
        .child(text(label).font(common::style(11.5, 700.0)).color(p.ink_muted))
        .child(
            text(format_duration(Some(total.max(0))))
                .font(common::style(25.0, 900.0))
                .color(total_color),
        )
        .child(
            text(format!("{avg_label} {}", format_duration(Some(avg.max(0)))))
                .font(common::style(11.0, 600.0))
                .color(p.ink_muted),
        )
}

fn chart(
    s: &State,
    ov: &crate::logic::overview::ComputedOverview,
    avg_line_secs: i64,
    p: Palette,
    lang: Lang,
    dark: bool,
) -> El {
    let step = match s.period {
        Period::Day => 2i64,
        Period::Week => 5,
        Period::Month => 10,
    };
    let max_total = ov.columns.iter().map(|c| c.total_secs).max().unwrap_or(0);
    let max_secs = max_total.max(avg_line_secs).max(1);
    let max_hours = ((max_secs as f64 / 3600.0).ceil() as i64).max(1);
    let mut ticks: Vec<i64> = (0..=max_hours).step_by(step as usize).collect();
    if ticks.last().copied() != Some(max_hours) {
        ticks.push(max_hours);
    }
    let plot_top = CHART_H;
    let wrapper_h = CHART_H + 44.0;

    let mut chart_el = el().key("ov-chart").grow(1.0).min_w(0.0).h(wrapper_h);

    // Horizontal grid lines (non-interactive, behind the columns).
    for &h in &ticks {
        let y = plot_top - (h as f32 / max_hours as f32) * CHART_H;
        let y = y.clamp(0.0, plot_top - 1.0);
        chart_el = chart_el.child(
            el().key(format!("ov-grid-{h}"))
                .absolute(0.0, y)
                .w_full()
                .h(1.0)
                .fill(p.border.alpha(0.75)),
        );
    }
    let avg_ratio = (avg_line_secs.max(0) as f32 / (max_hours as f32 * 3600.0)).clamp(0.0, 1.0);
    let avg_y = (plot_top - avg_ratio * CHART_H).clamp(0.0, plot_top - 1.0);
    chart_el = chart_el.child(
        el().key("ov-avg")
            .absolute(0.0, avg_y)
            .w_full()
            .h(2.0)
            .fill(p.accent.alpha(0.7)),
    );

    let bar_w = match s.period {
        Period::Day => 22.0,
        Period::Week => 34.0,
        Period::Month => 20.0,
    };

    let period = s.period;
    let mut cols = row().w_full().h(wrapper_h).gap(6.0).items_start();
    for (idx, c) in ov.columns.iter().enumerate() {
        let (label, sub) = match s.period {
            Period::Day => (
                t(lang, &format!("weekdays.full.{}", idx % 7)),
                c.sub.clone(),
            ),
            Period::Week => (c.label.clone(), c.sub.clone()),
            Period::Month => (t(lang, &format!("months.{}", idx % 12)), String::new()),
        };
        let bar_h = (((c.total_secs.max(0) as f32) / (max_hours as f32 * 3600.0)) * CHART_H)
            .round()
            .max(4.0)
            .min(CHART_H);
        let over_h = (((c.over_secs.max(0) as f32) / (max_hours as f32 * 3600.0)) * CHART_H)
            .round()
            .min(bar_h);
        let fill = if c.is_today {
            p.accent
        } else if c.is_selected {
            p.accent_2
        } else if dark {
            p.track.brightness(1.6)
        } else {
            p.border.brightness(0.86)
        };
        let mut bar = col()
            .w(bar_w)
            .h(bar_h)
            .radius(6.0)
            .fill(fill)
            .items_stretch()
            .justify_start();
        if over_h > 0.0 {
            bar = bar.child(
                el().w_full()
                    .h(over_h)
                    .radius(6.0)
                    .fill(p.danger),
            );
        }
        let label_color = if c.is_today { p.accent } else { p.ink_muted };
        let mut column = col()
            .key(format!("ov-col-{}", c.key))
            .role("button")
            .label(format!("{label} {sub}"))
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .grow(1.0)
            .h(wrapper_h)
            .px(4.0)
            .gap(3.0)
            .items_center()
            .radius(12.0)
            .fill(if c.is_selected { p.surface_soft } else { Color::TRANSPARENT })
            .hover_fill(p.surface_soft.alpha(0.7))
            .press_fill(p.surface_soft)
            .on_press(move |s: &mut State| select_column(s, period, idx))
            .child(
                col()
                    .h(CHART_H)
                    .items_center()
                    .justify_end()
                    .child(bar),
            )
            .child(
                text(label)
                    .font(common::style(11.5, if c.is_today { 800.0 } else { 600.0 }))
                    .color(label_color),
            );
        if !sub.is_empty() {
            column = column.child(
                text(sub)
                    .font(common::style(10.5, if c.is_today { 800.0 } else { 500.0 }))
                    .color(label_color),
            );
        }
        cols = cols.child(column);
    }
    chart_el = chart_el.child(cols);

    let mut axis = col()
        .w(32.0)
        .h(CHART_H)
        .justify_between()
        .items_end();
    for &h in ticks.iter().rev() {
        axis = axis.child(
            text(h.to_string())
                .font(common::style(11.5, 500.0))
                .color(p.ink_muted),
        );
    }

    row()
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .items_start()
        .child(chart_el)
        .child(axis)
}

fn panel_header(
    title: String,
    meta: String,
    button_key: &'static str,
    p: Palette,
    lang: Lang,
    on_all: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(text(title).font(common::style(16.0, 900.0)).color(p.ink))
        .child(text(meta).font(common::style(12.5, 600.0)).color(p.ink_muted))
        .child(el().grow(1.0))
        .child(
            common::text_button(button_key, &t(lang, "app.viewAll"), p, false)
                .on_press(move |s: &mut State| on_all(s)),
        )
}

fn analysis_summary(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    let total: i64 = s.snapshot.ribbon.iter().map(|(_, secs)| (*secs).max(0)).sum();
    let header = panel_header(
        t(lang, "analysis.title"),
        format_duration(Some(total)),
        "ov-analysis-all",
        p,
        lang,
        |s| {
            s.switch_view(View::Analysis);
            s.set_group(GroupBy::Category);
        },
    );

    let mut body = col().w_full().gap(14.0).padding(2.0);
    if s.snapshot.ribbon.is_empty() {
        body = body.child(
            text(t(lang, "analysis.empty.data"))
                .key("ov-cats-empty")
                .font(common::style(13.5, 500.0))
                .color(p.ink_muted)
                .padding(12.0),
        );
    }
    for (cat, secs) in s.snapshot.ribbon.iter().take(6) {
        let secs = (*secs).max(0);
        let frac = if total > 0 {
            (secs as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pct = if total > 0 {
            ((secs as f64 / total as f64) * 100.0).round() as i64
        } else {
            0
        };
        let color = s.category_custom_color(cat, dark);
        body = body.child(
            row()
                .key(format!("ov-cat-{cat}"))
                .w_full()
                .center_y()
                .gap(12.0)
                .child(
                    text(category_label(lang, cat))
                        .font(common::style(14.0, 700.0))
                        .color(p.ink)
                        .w(130.0)
                        .shrink()
                        .truncate(),
                )
                .child(
                    el()
                        .grow(1.0)
                        .h(10.0)
                        .radius(999.0)
                        .fill(p.surface_soft)
                        .child(
                            el()
                                .w_frac(frac)
                                .h(10.0)
                                .radius(999.0)
                                .fill(color),
                        ),
                )
                .child(
                    text(format!("{} · {}%", format_duration(Some(secs)), pct))
                        .font(common::style(13.0, 600.0))
                        .color(p.ink_muted)
                        .w(132.0)
                        .shrink(),
                ),
        );
    }

    common::panel(p)
        .key("ov-analysis-panel")
        .grow(3.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(14.0)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body),
        )
}

fn timeline_preview(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    let count_label = tf(
        lang,
        "timeline.eventCount",
        &[("n", &s.snapshot.logs.len().to_string())],
    );
    let header = panel_header(
        t(lang, "timeline.title"),
        count_label,
        "ov-timeline-all",
        p,
        lang,
        |s| s.switch_view(View::Timeline),
    );

    let mut body = col().w_full().gap(3.0).padding(2.0);
    if s.snapshot.logs.is_empty() {
        body = body.child(
            text(t(lang, "timeline.empty.events"))
                .key("ov-logs-empty")
                .font(common::style(13.5, 500.0))
                .color(p.ink_muted)
                .padding(12.0),
        );
    }
    for r in s.snapshot.logs.iter().rev().take(6) {
        body = body.child(preview_row(r, p, lang, dark, s.snapshot.now, s));
    }

    common::panel(p)
        .key("ov-timeline-panel")
        .grow(2.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(14.0)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body),
        )
}

fn preview_row(
    r: &TimelineRow,
    p: Palette,
    lang: Lang,
    dark: bool,
    now: i64,
    s: &State,
) -> El {
    let id = r.id;
    let mut line = row()
        .key(format!("ov-log-{id}"))
        .w_full()
        .center_y()
        .gap(8.0)
        .padding(8.0)
        .radius(10.0)
        .hover_fill(p.surface_soft)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| {
            s.expanded_id = Some(id);
            s.switch_view(View::Timeline);
        })
        .child(
            text(common::clock(r.start_time))
                .font(common::style(12.5, 600.0))
                .color(p.ink_muted)
                .w(46.0)
                .shrink(),
        );

    if r.is_system() {
        line = line
            .child(
                el()
                    .size(8.0, 8.0)
                    .radius(4.0)
                    .fill(p.ink_muted.alpha(0.4))
                    .shrink(),
            )
            .child(
                text(event_label(lang, &r.detail))
                    .font(common::style(13.0, 600.0))
                    .color(p.ink_muted)
                    .grow(1.0)
                    .truncate(),
            );
        if let Some(dur) = r.duration {
            line = line.child(
                text(format_duration(Some(dur.max(0))))
                    .font(common::style(12.5, 600.0))
                    .color(p.ink_muted)
                    .w(68.0)
                    .shrink(),
            );
        }
    } else {
        let color = s.category_custom_color(&r.category, dark);
        let secs = event_duration(r.start_time, r.duration, now).max(0);
        line = line
            .child(el().size(8.0, 8.0).radius(4.0).fill(color).shrink())
            .child(
                text(r.app_label())
                    .font(common::style(13.5, 700.0))
                    .color(p.ink)
                    .shrink(),
            )
            .child(
                text(r.window_title.clone())
                    .font(common::style(13.0, 500.0))
                    .color(p.ink_muted)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                text(format_duration(Some(secs)))
                    .font(common::style(12.5, 600.0))
                    .color(p.ink_muted)
                    .w(68.0)
                    .shrink(),
            );
    }
    line
}

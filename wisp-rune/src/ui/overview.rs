use chrono::{Datelike, Local, TimeZone};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, text};

use super::common;
use crate::i18n::{t, tf, Lang};
use crate::logic::dates;
use crate::logic::format::format_duration;
use crate::theme::Palette;
use crate::{Period, State};

const CHART_H: f32 = 140.0;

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
        .size(28.0, 28.0)
        .center()
        .radius(8.0)
        .fill(if enabled { p.surface_soft } else { Color::TRANSPARENT })
        .border(1.0, if enabled { p.border } else { Color::TRANSPARENT });
    let glyph = text(glyph.to_string())
        .font(common::style(16.0, 700.0))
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

    let title = t(lang, "overview.title");
    let range = range_label(s, lang);
    let nav_enabled = s.period != Period::Week;
    let head = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(text(title).font(common::style(14.0, 800.0)).color(p.ink))
        .child(
            text(range)
                .font(common::style(12.0, 700.0))
                .color(p.ink_muted),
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
        .w(210.0)
        .shrink()
        .gap(10.0)
        .child(mini_card(
            card1_label,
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

    let _ = dark;
    let chart = chart(s, ov, ov.avg_line_secs, p, lang);

    let body = row()
        .w_full()
        .gap(20.0)
        .items_start()
        .child(cards)
        .child(chart);

    let card = common::panel(p)
        .key("overview-card")
        .padding(18.0)
        .child(head)
        .child(body);

    col()
        .key("overview-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(card)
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
        .padding(10.0)
        .gap(2.0)
        .fill(p.surface_soft)
        .radius(10.0)
        .child(text(label).font(common::style(11.0, 700.0)).color(p.ink_muted))
        .child(
            text(format_duration(Some(total.max(0))))
                .font(common::style(24.0, 900.0))
                .color(total_color),
        )
        .child(
            text(format!("{avg_label} {}", format_duration(Some(avg.max(0)))))
                .font(common::style(10.5, 600.0))
                .color(p.ink_muted),
        )
}

fn chart(
    s: &State,
    ov: &crate::logic::overview::ComputedOverview,
    avg_line_secs: i64,
    p: Palette,
    lang: Lang,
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
    let wrapper_h = CHART_H + 46.0;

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
            .h(1.5)
            .fill(p.accent.alpha(0.8)),
    );

    let bar_w = match s.period {
        Period::Day => 22.0,
        Period::Week => 30.0,
        Period::Month => 22.0,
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
            .max(3.0)
            .min(CHART_H);
        let over_h = (((c.over_secs.max(0) as f32) / (max_hours as f32 * 3600.0)) * CHART_H)
            .round()
            .min(bar_h);
        let mut bar = col()
            .w(bar_w)
            .h(bar_h)
            .radius(6.0)
            .fill(p.accent)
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
            .px(2.0)
            .items_center()
            .radius(10.0)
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
                    .font(common::style(10.5, if c.is_today { 800.0 } else { 600.0 }))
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
        .w(28.0)
        .h(CHART_H)
        .justify_between()
        .items_end();
    for &h in ticks.iter().rev() {
        axis = axis.child(
            text(h.to_string())
                .font(common::style(10.0, 500.0))
                .color(p.ink_muted),
        );
    }

    row()
        .grow(1.0)
        .min_w(0.0)
        .gap(6.0)
        .items_start()
        .child(chart_el)
        .child(axis)
}

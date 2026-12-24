use std::collections::HashMap;

use rune::{Cursor, El, ScrollSpec, col, el, row, text};

use super::common;
use crate::i18n::{category_label, t, tf, Lang};
use crate::logic::episodes::parse_episode;
use crate::logic::format::format_duration;
use crate::theme::Palette;
use crate::{GroupBy, State, View};

const SECTIONS: [(&str, &str); 3] = [
    ("reading", "analysis.section.reading"),
    ("watching", "analysis.section.watching"),
    ("listening", "analysis.section.listening"),
];

#[derive(Clone)]
struct SeriesAgg {
    name: String,
    secs: i64,
    episodes: Vec<(String, i64)>,
    has_series: bool,
}

fn aggregate_content(s: &State) -> HashMap<String, Vec<SeriesAgg>> {
    let mut sections: HashMap<String, Vec<SeriesAgg>> = HashMap::new();
    for (bucket, series, name, secs) in &s.snapshot.content {
        let list = sections.entry(bucket.clone()).or_default();
        if !series.is_empty() {
            let pos = match list.iter().position(|it| it.has_series && it.name == *series) {
                Some(pos) => pos,
                None => {
                    list.push(SeriesAgg {
                        name: series.clone(),
                        secs: 0,
                        episodes: Vec::new(),
                        has_series: true,
                    });
                    list.len() - 1
                }
            };
            let node = &mut list[pos];
            node.secs += secs;
            if let Some(ep) = node.episodes.iter_mut().find(|(n, _)| n == name) {
                ep.1 += secs;
            } else {
                node.episodes.push((name.clone(), *secs));
            }
        } else if let Some(node) = list.iter_mut().find(|it| !it.has_series && it.name == *name) {
            node.secs += secs;
        } else {
            list.push(SeriesAgg {
                name: name.clone(),
                secs: *secs,
                episodes: Vec::new(),
                has_series: false,
            });
        }
    }
    for list in sections.values_mut() {
        list.sort_by(|a, b| b.secs.cmp(&a.secs));
        for item in list.iter_mut() {
            item.episodes.sort_by(|a, b| {
                let pa = parse_episode(&a.0);
                let pb = parse_episode(&b.0);
                pa.cmp(&pb).then_with(|| a.0.cmp(&b.0))
            });
        }
    }
    sections
}

fn search_for(s: &mut State, value: &str) {
    s.searched.replace_text(value);
    s.view = View::Timeline;
    s.refresh();
}

fn save_rename(s: &mut State) {
    let Some(old) = s.editing_series.take() else {
        return;
    };
    let new = s.series_edit.text.trim().to_string();
    s.editing_series = None;
    if new.is_empty() || new == old {
        return;
    }
    s.mutate(crate::data::Command::RenameSeries(old, new));
    s.refresh();
}

pub fn page(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    let mut tabs = row()
        .gap(2.0)
        .padding(4.0)
        .radius(999.0)
        .fill(p.surface_soft)
        .center_y();
    for group in [GroupBy::Category, GroupBy::App, GroupBy::Site, GroupBy::Series] {
        let active = s.group == group;
        let label = t(lang, group.tab_label_key());
        let key = format!("analysis-tab-{}", group.key());
        tabs = tabs.child(
            common::pill(key, &label, active, p)
                .on_press(move |s: &mut State| s.set_group(group)),
        );
    }

    let head = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(tabs)
        .child(el().grow(1.0));

    let content = if s.group == GroupBy::Series {
        content_tree(s, p, lang)
    } else {
        flat_bars(s, p, lang, dark)
    };

    common::panel(p)
        .key("analysis-card")
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .child(head)
        .child(
            col()
                .key("analysis-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .gap(10.0)
                .child(content),
        )
}

fn flat_bars(s: &State, p: Palette, lang: Lang, dark: bool) -> El {
    if s.snapshot.report.is_empty() {
        return empty_state(&t(lang, "analysis.empty.data"), p);
    }
    let total: i64 = s.snapshot.report.iter().map(|(_, secs)| *secs).sum();
    let mut list = col().key("analysis-flat").w_full().gap(16.0).padding(6.0);
    for (key, secs) in &s.snapshot.report {
        let secs = (*secs).max(0);
        let label = if s.group == GroupBy::Category {
            category_label(lang, key)
        } else {
            key.clone()
        };
        let color = if s.group == GroupBy::Category {
            s.category_custom_color(key, dark)
        } else {
            p.accent
        };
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
        let bar = el()
            .w_frac(frac)
            .h(12.0)
            .radius(999.0)
            .fill(color);
        let row = row()
            .key(format!("report-row-{key}"))
            .w_full()
            .center_y()
            .gap(14.0)
            .py(2.0)
            .child(
                text(label)
                    .font(common::style(14.0, 700.0))
                    .color(p.ink)
                    .w(170.0)
                    .shrink()
                    .truncate(),
            )
            .child(
                el()
                    .grow(1.0)
                    .h(12.0)
                    .radius(999.0)
                    .fill(p.surface_soft)
                    .child(bar),
            )
            .child(
                text(format!(
                    "{} · {}%",
                    format_duration(Some(secs)),
                    pct
                ))
                .font(common::style(13.0, 600.0))
                .color(p.ink_muted)
                .w(160.0)
                .shrink(),
            );
        list = list.child(row);
    }
    list
}

fn empty_state(msg: &str, p: Palette) -> El {
    col()
        .key("analysis-empty")
        .w_full()
        .grow(1.0)
        .min_h(200.0)
        .center()
        .child(
            text(msg.to_string())
                .font(common::style(14.5, 500.0))
                .color(p.ink_muted),
        )
}

fn content_tree(s: &State, p: Palette, lang: Lang) -> El {
    if s.snapshot.content.is_empty() {
        return empty_state(&t(lang, "analysis.empty.episodes"), p);
    }
    let sections = aggregate_content(s);
    let mut list = col().key("analysis-tree").w_full().gap(20.0).padding(4.0);
    for (bucket, label_key) in SECTIONS {
        let items = sections.get(bucket).cloned().unwrap_or_default();
        let total: i64 = items.iter().map(|it| it.secs).sum();
        let header = row()
            .key(format!("content-sec-{bucket}"))
            .w_full()
            .center_y()
            .gap(8.0)
            .child(
                text(t(lang, label_key))
                    .font(common::style(15.0, 900.0))
                    .color(p.ink),
            )
            .child(el().grow(1.0))
            .child(
                text(format!(
                    "{} · {}",
                    format_duration(Some(total)),
                    tf(lang, "analysis.section.items", &[("n", &items.len().to_string())])
                ))
                .font(common::style(12.5, 600.0))
                .color(p.ink_muted),
            );
        let mut section = col()
            .key(format!("content-block-{bucket}"))
            .w_full()
            .gap(8.0)
            .child(header);
        if items.is_empty() {
            section = section.child(
                text(t(lang, "analysis.empty.data"))
                    .key(format!("content-empty-{bucket}"))
                    .font(common::style(13.5, 500.0))
                    .color(p.ink_muted)
                    .padding(8.0),
            );
        }
        for item in &items {
            let item_key = format!("content-{bucket}-{}", item.name);
            if item.has_series {
                section = section.child(series_row(s, p, lang, bucket, item));
            } else {
                let name = item.name.clone();
                section = section.child(
                    row()
                        .key(format!("item-{item_key}"))
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .padding(9.0)
                        .px(10.0)
                        .radius(10.0)
                        .hover_fill(p.surface_soft)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut State| search_for(s, &name))
                        .child(
                            text("–")
                                .font(common::style(13.0, 500.0))
                                .color(p.ink_muted),
                        )
                        .child(
                            text(item.name.clone())
                                .font(common::style(14.0, 700.0))
                                .color(p.ink)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            text(format_duration(Some(item.secs.max(0))))
                                .font(common::style(13.0, 600.0))
                                .color(p.ink_muted),
                        ),
                );
            }
        }
        list = list.child(section);
    }
    list
}

fn series_row(
    s: &State,
    p: Palette,
    lang: Lang,
    bucket: &str,
    item: &SeriesAgg,
) -> El {
    let collapse_key = format!("{bucket}:{}", item.name);
    let collapsed = s.collapsed_series.contains(&collapse_key);
    let editing = s.editing_series.as_deref() == Some(item.name.as_str());

    let bucket_owned = bucket.to_string();
    let item_name = item.name.clone();
    let chevron = text(if collapsed { "▸" } else { "▾" })
        .font(common::style(14.0, 700.0))
        .color(p.ink_muted)
        .key(format!("series-toggle-{bucket}-{}", item.name))
        .role("button")
        .label(if collapsed { "expand" } else { "collapse" })
        .focusable(true)
        .cursor(Cursor::Pointer)
        .padding(4.0)
        .on_press(move |s: &mut State| {
            let key = format!("{bucket_owned}:{item_name}");
            if !s.collapsed_series.remove(&key) {
                s.collapsed_series.insert(key);
            }
        });

    let mut head = row()
        .key(format!("series-head-{bucket}-{}", item.name))
        .w_full()
        .center_y()
        .gap(10.0)
        .padding(8.0)
        .px(10.0)
        .radius(10.0)
        .fill(p.surface_soft.alpha(0.55))
        .child(chevron);

    if editing {
        let input = common::field(&s.series_edit, p, 34.0)
            .key(format!("series-input-{bucket}-{}", item.name))
            .label(t(lang, "analysis.edit.seriesPlaceholder"))
            .placeholder(t(lang, "analysis.edit.seriesPlaceholder"), p.ink_muted)
            .grow(1.0)
            .on_edit(|s: &mut State| &mut s.series_edit)
            .on_submit(|s: &mut State, _tx| save_rename(s));
        head = head
            .child(input)
            .child(
                common::primary_button(
                    format!("series-save-{bucket}-{}", item.name),
                    &t(lang, "analysis.edit.rename"),
                    p,
                )
                .on_press(|s: &mut State| save_rename(s)),
            )
            .child(
                common::text_button(
                    format!("series-cancel-{bucket}-{}", item.name),
                    "✕",
                    p,
                    false,
                )
                .on_press(|s: &mut State| s.editing_series = None),
            );
    } else {
        let name_for_search = item.name.clone();
        head = head
            .child(
                el()
                    .key(format!("series-name-{bucket}-{}", item.name))
                    .role("button")
                    .label(item.name.clone())
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut State| search_for(s, &name_for_search))
                    .child(
                        text(item.name.clone())
                            .font(common::style(14.0, 700.0))
                            .color(p.ink),
                    ),
            )
            .child(
                common::text_button(
                    format!("series-rename-{bucket}-{}", item.name),
                    "✎",
                    p,
                    false,
                )
                .on_press({
                    let item_name = item.name.clone();
                    move |s: &mut State| {
                        s.series_edit.replace_text(&item_name);
                        s.editing_series = Some(item_name.clone());
                    }
                }),
            );
    }

    head = head
        .child(el().grow(1.0))
        .child(
            text(tf(
                lang,
                if item.episodes.len() == 1 {
                    "analysis.episodesCount.one"
                } else {
                    "analysis.episodesCount.other"
                },
                &[("n", &item.episodes.len().to_string())],
            ))
            .font(common::style(12.0, 600.0))
            .color(p.ink_muted),
        )
        .child(
            text(format_duration(Some(item.secs.max(0))))
                .font(common::style(13.0, 700.0))
                .color(p.ink),
        );

    let mut wrapper = col().key(format!("series-item-{bucket}-{}", item.name)).w_full().gap(2.0).child(head);
    if !collapsed {
        let mut eps = col()
            .key(format!("series-eps-{bucket}-{}", item.name))
            .w_full()
            .gap(2.0)
            .px(26.0)
            .py(4.0);
        for (ep_name, ep_secs) in &item.episodes {
            let search_value = ep_name.clone();
            eps = eps.child(
                row()
                    .key(format!("episode-{bucket}-{}-{ep_name}", item.name))
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .padding(8.0)
                    .px(10.0)
                    .radius(8.0)
                    .hover_fill(p.surface_soft)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut State| search_for(s, &search_value))
                    .child(
                        text(ep_name.clone())
                            .font(common::style(13.0, 600.0))
                            .color(p.ink_muted)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        text(format_duration(Some((*ep_secs).max(0))))
                            .font(common::style(12.5, 600.0))
                            .color(p.ink_muted),
                    ),
            );
        }
        wrapper = wrapper.child(eps);
    }
    wrapper
}

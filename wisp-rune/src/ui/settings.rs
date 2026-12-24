use rune::{Cursor, Direction, El, ScrollSpec, col, el, row, text, Tx};

use super::common;
use crate::data::Command;
use crate::i18n::{category_label, t, tf, Lang};
use crate::theme::{parse_hex, Palette};
use crate::{ListsTab, State, View};

fn section(p: Palette, title: String, children: Vec<El>) -> El {
    let mut c = col()
        .w_full()
        .padding(20.0)
        .gap(12.0)
        .fill(p.surface)
        .border(1.0, p.border)
        .radius(14.0)
        .shadow(1.0, 2.0, p.shadow)
        .shadow(2.0, 4.0, p.shadow)
        .child(text(title).font(common::style(17.0, 900.0)).color(p.ink));
    for child in children {
        c = c.child(child);
    }
    c
}

fn segmented(
    key_prefix: &str,
    options: &[(&str, String)],
    active_value: &str,
    p: Palette,
) -> El {
    let mut group = row()
        .gap(2.0)
        .padding(4.0)
        .radius(999.0)
        .fill(p.surface_soft)
        .center_y();
    let prefix_owned = key_prefix.to_string();
    for (value, label) in options {
        let active = *value == active_value;
        let key = format!("{key_prefix}-{value}");
        let value_owned = value.to_string();
        let prefix = prefix_owned.clone();
        group = group.child(
            common::pill(key.clone(), label, active, p).on_press(move |s: &mut State| {
                if prefix.starts_with("lang") {
                    s.set_lang(&value_owned);
                } else {
                    s.set_theme(&value_owned);
                }
            }),
        );
    }
    group
}

fn map_field(
    state: &State,
    map: MapKind,
    key: &str,
    placeholder: &str,
    p: Palette,
    width: Option<f32>,
) -> El {
    let stored = match map {
        MapKind::Cat => state.cat_edits.get(key),
        MapKind::Member => state.member_edits.get(key),
        MapKind::Row => state.row_edits.get(key),
    };
    let value = stored.cloned().unwrap_or_default();
    let k = key.to_string();
    let mut f = common::field(&value, p, 34.0)
        .key(key.to_string())
        .placeholder(placeholder.to_string(), p.ink_muted)
        .on_edit(move |s: &mut State| match map {
            MapKind::Cat => s.cat_edits.entry(k.clone()).or_default(),
            MapKind::Member => s.member_edits.entry(k.clone()).or_default(),
            MapKind::Row => s.row_edits.entry(k.clone()).or_default(),
        });
    if let Some(w) = width {
        f = f.w(w).shrink();
    } else {
        f = f.grow(1.0).min_w(120.0);
    }
    f
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MapKind {
    Cat,
    Member,
    Row,
}

fn save_cat_rename(s: &mut State, id: i64) {
    let key = format!("cat-rename-{id}");
    let name = s
        .cat_edits
        .get(&key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();
    if name.is_empty() {
        return;
    }
    s.cat_edits.remove(&key);
    s.mutate(Command::RenameCategory(id, name));
    s.refresh();
}

fn save_cat_color(s: &mut State, id: i64) {
    let key = format!("cat-color-{id}");
    let color = s
        .cat_edits
        .get(&key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();
    if parse_hex(&color).is_none() {
        return;
    }
    s.cat_edits.remove(&key);
    s.mutate(Command::RecolorCategory(id, color));
    s.refresh();
}

fn add_category(s: &mut State) {
    let name = s.add_cat_name.text.trim().to_string();
    if name.is_empty() {
        return;
    }
    let color = s.add_cat_color.text.trim().to_string();
    let color = if parse_hex(&color).is_some() {
        color
    } else {
        "#8a7f6e".to_string()
    };
    s.add_cat_name.replace_text("");
    s.add_cat_color.replace_text("");
    s.mutate(Command::AddCategory(name, color));
    s.refresh();
}

fn add_member(s: &mut State, id: i64) {
    let key = format!("member-target-{id}");
    let target = s
        .member_edits
        .get(&key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();
    if target.is_empty() {
        return;
    }
    let kind = if s.member_site.contains(&id.to_string()) {
        "site"
    } else {
        "app"
    };
    s.member_edits.remove(&key);
    s.mutate(Command::AddMember(id, kind.to_string(), target));
    s.refresh();
}

fn rename_row(s: &mut State, kind: &str, target: &str) {
    let key = format!("list-rename-{kind}-{target}");
    let name = s
        .row_edits
        .get(&key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();
    if name.is_empty() {
        return;
    }
    s.row_edits.remove(&key);
    if kind == "app" {
        s.mutate(Command::RenameApp(target.to_string(), name));
    } else {
        s.mutate(Command::RenameSite(target.to_string(), name));
    }
    s.refresh();
}

fn set_limit_row(s: &mut State, kind: &str, target: &str) {
    let key = format!("list-limit-{kind}-{target}");
    let mins: Option<i64> = s
        .row_edits
        .get(&key)
        .and_then(|e| e.text.trim().parse::<i64>().ok())
        .filter(|m| *m > 0);
    let Some(mins) = mins else {
        return;
    };
    s.row_edits.remove(&key);
    s.mutate(Command::SetLimit(
        target.to_string(),
        kind.to_string(),
        mins,
    ));
    s.refresh();
}

fn categorize_row(s: &mut State, kind: &str, target: &str) {
    let key = format!("list-cat-{kind}-{target}");
    let name = s
        .row_edits
        .get(&key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default();
    if name.is_empty() {
        return;
    }
    let lang = s.lang();
    let id = s
        .snapshot
        .categories
        .iter()
        .find(|c| {
            c.name == name
                || (c.is_builtin == 1 && category_label(lang, &c.name) == name)
        })
        .map(|c| c.id);
    let Some(id) = id else {
        return;
    };
    s.row_edits.remove(&key);
    s.mutate(Command::AddMember(id, kind.to_string(), target.to_string()));
    s.refresh();
}

fn has_override(s: &State, kind: &str, target: &str) -> bool {
    if kind == "app" {
        s.snapshot.name_overrides.iter().any(|(a, _)| a == target)
    } else {
        s.snapshot.site_overrides.iter().any(|(a, _)| a == target)
    }
}

fn used_minutes(s: &State, kind: &str, target: &str) -> i64 {
    let key = match kind {
        "app" => format!("app:{target}"),
        "site" => format!("site:{}", target.to_lowercase()),
        "category" => format!("category:{target}"),
        _ => return 0,
    };
    let secs = s.snapshot.usage.get(&key).copied().unwrap_or(0);
    (secs + 30) / 60
}

fn categories_section(s: &State, p: Palette, lang: Lang) -> El {
    let mut children = vec![
        text(t(lang, "settings.categories.hint"))
            .font(common::style(12.5, 500.0))
            .color(p.ink_muted)
            .wrap(),
        text(t(lang, "settings.categories.reclassifyNotice"))
            .font(common::style(12.5, 700.0))
            .color(p.danger)
            .wrap(),
    ];

    let add_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            common::field(&s.add_cat_name, p, 34.0)
                .key("cat-add-name")
                .placeholder(t(lang, "settings.categories.name"), p.ink_muted)
                .on_edit(|s: &mut State| &mut s.add_cat_name)
                .grow(1.0)
                .min_w(140.0),
        )
        .child(
            common::field(&s.add_cat_color, p, 34.0)
                .key("cat-add-color")
                .dir(Direction::Ltr)
                .placeholder("#8a7f6e", p.ink_muted)
                .on_edit(|s: &mut State| &mut s.add_cat_color)
                .w(110.0)
                .shrink(),
        )
        .child(
            common::primary_button("cat-add", &t(lang, "settings.categories.new"), p)
                .on_press(add_category),
        );
    children.push(add_row);

    if s.snapshot.categories.is_empty() {
        children.push(
            text(t(lang, "settings.categories.empty"))
                .font(common::style(12.0, 500.0))
                .color(p.ink_muted),
        );
    }

    for c in &s.snapshot.categories {
        let id = c.id;
        let display_name = if c.is_builtin == 1 {
            category_label(lang, &c.name)
        } else {
            c.name.clone()
        };
        let swatch = el()
            .size(26.0, 26.0)
            .radius(8.0)
            .fill(parse_hex(&c.color).unwrap_or(p.accent))
            .shrink();
        let rename_key = format!("cat-rename-{id}");
        let color_key = format!("cat-color-{id}");
        let rename_input = map_field(
            s,
            MapKind::Cat,
            &rename_key,
            &display_name,
            p,
            Some(160.0),
        )
        .key(rename_key)
        .on_submit(move |s: &mut State, _tx| save_cat_rename(s, id));
        let color_input = map_field(
            s,
            MapKind::Cat,
            &color_key,
            &c.color,
            p,
            Some(104.0),
        )
        .dir(Direction::Ltr)
        .key(color_key)
        .on_submit(move |s: &mut State, _tx| save_cat_color(s, id));

        let members_count = s
            .snapshot
            .members
            .iter()
            .find(|(cid, _)| *cid == id)
            .map(|(_, m)| m.len())
            .unwrap_or(0);
        let open = s.open_members == Some(id);
        let mut top = row()
            .w_full()
            .center_y()
            .gap(10.0)
            .child(swatch)
            .child(
                text(display_name)
                    .font(common::style(14.0, 700.0))
                    .color(p.ink)
                    .w(140.0)
                    .shrink()
                    .truncate(),
            )
            .child(rename_input)
            .child(
                common::primary_button(format!("cat-rename-save-{id}"), "✓", p)
                    .on_press(move |s: &mut State| save_cat_rename(s, id)),
            )
            .child(color_input)
            .child(
                common::primary_button(format!("cat-color-save-{id}"), "✓", p)
                    .on_press(move |s: &mut State| save_cat_color(s, id)),
            )
            .child(el().grow(1.0))
            .child(
                common::text_button(
                    format!("cat-members-{id}"),
                    &format!("{} ({members_count})", t(lang, "settings.categories.members")),
                    p,
                    false,
                )
                .on_press(move |s: &mut State| {
                    s.open_members = if s.open_members == Some(id) { None } else { Some(id) };
                }),
            );
        if c.is_deletable == 1 {
            top = top.child(
                common::text_button(format!("cat-del-{id}"), &t(lang, "settings.categories.delete"), p, true)
                    .on_press(move |s: &mut State| {
                        s.mutate(Command::DeleteCategory(id));
                        s.refresh();
                    }),
            );
        }

        let mut cat_col = col()
            .key(format!("cat-row-{id}"))
            .w_full()
            .padding(12.0)
            .gap(10.0)
            .radius(12.0)
            .fill(p.surface_soft.alpha(0.4))
            .child(top);

        if open {
            let mut member_panel = col()
                .key(format!("cat-member-panel-{id}"))
                .w_full()
                .padding(12.0)
                .gap(8.0)
                .radius(10.0)
                .fill(p.surface)
                .border(1.0, p.border);
            let members: Vec<(String, String)> = s
                .snapshot
                .members
                .iter()
                .find(|(cid, _)| *cid == id)
                .map(|(_, m)| m.clone())
                .unwrap_or_default();
            for (kind, target) in members {
                let kind_label = if kind == "site" {
                    t(lang, "settings.categories.kind.site")
                } else {
                    t(lang, "settings.categories.kind.app")
                };
                let target_show = target.clone();
                let kind_del = kind.clone();
                member_panel = member_panel.child(
                    row()
                        .key(format!("cat-member-{id}-{kind}-{target}"))
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            el()
                                .px(6.0)
                                .py(2.0)
                                .radius(5.0)
                                .fill(p.surface_soft)
                                .child(
                                    text(kind_label)
                                        .font(common::style(11.5, 700.0))
                                        .color(p.ink_muted),
                                ),
                        )
                        .child(
                            text(target_show)
                                .font(common::style(13.0, 600.0))
                                .color(p.ink)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            common::text_button(
                                format!("cat-member-del-{id}-{kind}-{target}"),
                                "✕",
                                p,
                                true,
                            )
                            .on_press(move |s: &mut State| {
                                s.mutate(Command::DeleteMember(kind_del.clone(), target.clone()));
                                s.refresh();
                            }),
                        ),
                );
            }

            let is_site = s.member_site.contains(&id.to_string());
            let member_key = format!("member-target-{id}");
            let add_member_row = row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    common::pill(
                        format!("member-kind-app-{id}"),
                        &t(lang, "settings.categories.kind.app"),
                        !is_site,
                        p,
                    )
                    .on_press(move |s: &mut State| {
                        s.member_site.remove(&id.to_string());
                    }),
                )
                .child(
                    common::pill(
                        format!("member-kind-site-{id}"),
                        &t(lang, "settings.categories.kind.site"),
                        is_site,
                        p,
                    )
                    .on_press(move |s: &mut State| {
                        s.member_site.insert(id.to_string());
                    }),
                )
                .child(map_field(
                    s,
                    MapKind::Member,
                    &member_key,
                    &t(lang, "settings.categories.placeholder.target"),
                    p,
                    None,
                ))
                .child(
                    common::primary_button(
                        format!("cat-member-add-{id}"),
                        &t(lang, "settings.categories.addMember"),
                        p,
                    )
                    .on_press(move |s: &mut State| add_member(s, id)),
                );
            member_panel = member_panel.child(add_member_row);
            cat_col = cat_col.child(member_panel);
        }
        children.push(cat_col);
    }

    section(p, t(lang, "settings.section.categories"), children)
}

fn list_row(
    s: &State,
    p: Palette,
    lang: Lang,
    kind: &str,
    target: &str,
    display: &str,
) -> El {
    let ignored = s.row_is_ignored(kind, target);
    let override_exists = has_override(s, kind, target);
    let limit = s.limit_for(kind, target);
    let used = used_minutes(s, kind, target);
    let target_owned = target.to_string();
    let display_owned = display.to_string();

    let mut top = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(target.to_string())
                .dir(Direction::Ltr)
                .font(common::style(11.5, 500.0))
                .color(p.ink_muted)
                .max_w(300.0)
                .truncate(),
        )
        .child(
            text(display.to_string())
                .font(common::style(14.0, 700.0))
                .color(p.ink)
                .grow(1.0)
                .truncate(),
        );
    if ignored {
        top = top.child(
            text(t(lang, "settings.lists.ignored"))
                .font(common::style(12.0, 700.0))
                .color(p.ink_muted),
        );
    }

    let rename_key = format!("list-rename-{kind}-{target}");
    let limit_key = format!("list-limit-{kind}-{target}");
    let cat_key = format!("list-cat-{kind}-{target}");

    let mut actions1 = row()
        .w_full()
        .flex_wrap()
        .center_y()
        .gap(6.0)
        .child(map_field(
            s,
            MapKind::Row,
            &rename_key,
            &display_owned,
            p,
            Some(160.0),
        ))
        .child(
            common::text_button(
                format!("list-rename-save-{kind}-{target}"),
                &t(lang, "settings.lists.rename"),
                p,
                false,
            )
            .on_press({
                let kind = kind.to_string();
                let target = target_owned.clone();
                move |s: &mut State| rename_row(s, &kind, &target)
            }),
        );
    if override_exists {
        let kind_revert = kind.to_string();
        let target_revert = target_owned.clone();
        actions1 = actions1.child(
            common::text_button(
                format!("list-revert-{kind}-{target}"),
                &t(lang, "settings.lists.revert"),
                p,
                false,
            )
            .on_press(move |s: &mut State| {
                if kind_revert == "app" {
                    s.mutate(Command::RevertApp(target_revert.clone()));
                } else {
                    s.mutate(Command::RevertSite(target_revert.clone()));
                }
                s.refresh();
            }),
        );
    }
    if ignored {
        let kind = kind.to_string();
        let target = target_owned.clone();
        actions1 = actions1.child(
            common::text_button(
                format!("list-restore-{kind}-{target}"),
                &t(lang, "settings.lists.restore"),
                p,
                false,
            )
            .on_press(move |s: &mut State| {
                s.mutate(Command::Restore(kind.clone(), target.clone()));
                s.refresh();
            }),
        );
    } else {
        let kind_ignore = kind.to_string();
        let target_ignore = target_owned.clone();
        actions1 = actions1
            .child(
                common::text_button(
                    format!("list-ignore-{kind}-{target}"),
                    &t(lang, "settings.lists.ignored"),
                    p,
                    false,
                )
                .on_press(move |s: &mut State| {
                    s.mutate(Command::Ignore(kind_ignore.clone(), target_ignore.clone()));
                    s.refresh();
                }),
            )
            .child(
                common::text_button(
                    format!("list-archive-{kind}-{target}"),
                    &t(lang, "settings.lists.archive"),
                    p,
                    false,
                )
                .on_press({
                    let kind = kind.to_string();
                    let target = target_owned.clone();
                    move |s: &mut State| {
                        s.mutate(Command::Archive(kind.clone(), target.clone()));
                        s.refresh();
                    }
                }),
            );
    }

    let mut actions2 = row()
        .w_full()
        .flex_wrap()
        .center_y()
        .gap(6.0)
        .child(
            map_field(
                s,
                MapKind::Row,
                &limit_key,
                &t(lang, "settings.lists.limitPlaceholder"),
                p,
                Some(100.0),
            )
            .key(limit_key),
        )
        .child(
            common::text_button(
                format!("list-limit-save-{kind}-{target}"),
                &t(lang, "settings.lists.setLimit"),
                p,
                false,
            )
            .on_press({
                let kind = kind.to_string();
                let target = target_owned.clone();
                move |s: &mut State| set_limit_row(s, &kind, &target)
            }),
        );
    if let Some(max) = limit {
        actions2 = actions2
            .child(
                text(tf(
                    lang,
                    "settings.limits.used",
                    &[("used", &used.to_string()), ("max", &max.to_string())],
                ))
                .font(common::style(12.5, if used > max { 700.0 } else { 500.0 }))
                .color(if used > max { p.danger } else { p.ink_muted }),
            )
            .child(
                common::text_button(
                    format!("list-limit-clear-{kind}-{target}"),
                    &t(lang, "settings.lists.clearLimit"),
                    p,
                    false,
                )
                .on_press({
                    let target = target_owned.clone();
                    move |s: &mut State| {
                        s.mutate(Command::RemoveLimit(target.clone()));
                        s.refresh();
                    }
                }),
            );
    }
    if !ignored {
        actions2 = actions2
            .child(map_field(
                s,
                MapKind::Row,
                &cat_key,
                &t(lang, "settings.lists.categoryPlaceholder"),
                p,
                Some(130.0),
            ))
            .child(
                common::text_button(
                    format!("list-cat-add-{kind}-{target}"),
                    &t(lang, "settings.lists.addToCategory"),
                    p,
                    false,
                )
                .on_press({
                    let kind = kind.to_string();
                    let target = target_owned.clone();
                    move |s: &mut State| categorize_row(s, &kind, &target)
                }),
            );
    }

    col()
        .key(format!("list-row-{kind}-{target}"))
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .fill(p.surface_soft.alpha(if ignored { 0.25 } else { 0.4 }))
        .child(top)
        .child(actions1)
        .child(actions2)
}

fn lists_section(s: &State, p: Palette, lang: Lang) -> El {
    let is_apps = s.lists_tab == ListsTab::Apps;
    let tabs = row()
        .gap(2.0)
        .padding(4.0)
        .radius(999.0)
        .fill(p.surface_soft)
        .child(
            common::pill(
                "lists-tab-apps",
                &t(lang, "settings.lists.tab.apps"),
                is_apps,
                p,
            )
            .on_press(|s: &mut State| {
                s.lists_tab = ListsTab::Apps;
                s.archived_open = false;
            }),
        )
        .child(
            common::pill(
                "lists-tab-sites",
                &t(lang, "settings.lists.tab.sites"),
                !is_apps,
                p,
            )
            .on_press(|s: &mut State| {
                s.lists_tab = ListsTab::Sites;
                s.archived_open = false;
            }),
        );

    let search = common::field(&s.settings_search, p, 36.0)
        .key("settings-search")
        .placeholder(t(lang, "settings.lists.search"), p.ink_muted)
        .on_edit(|s: &mut State| &mut s.settings_search)
        .on_input_change(|_s: &mut State, tx: &mut Tx| tx.instant());

    let needle = s.settings_search.text.trim().to_lowercase();
    let source: Vec<(String, String)> = if is_apps {
        s.snapshot.known_apps.clone()
    } else {
        s.snapshot.known_sites.clone()
    };
    let total = source.len();
    let filtered: Vec<(String, String)> = source
        .into_iter()
        .filter(|(id, display)| {
            needle.is_empty()
                || id.to_lowercase().contains(&needle)
                || display.to_lowercase().contains(&needle)
        })
        .collect();

    let kind = if is_apps { "app" } else { "site" };
    let mut children = vec![tabs, search];
    if filtered.is_empty() {
        let key = if total == 0 {
            if is_apps {
                "settings.lists.empty.apps"
            } else {
                "settings.lists.empty.sites"
            }
        } else {
            "settings.lists.noResults"
        };
        children.push(
            text(t(lang, key))
                .font(common::style(13.5, 500.0))
                .color(p.ink_muted)
                .padding(8.0),
        );
    } else {
        for (id, display) in &filtered {
            children.push(list_row(s, p, lang, kind, id, display));
        }
    }

    // Archived section for the current tab's kind.
    let archived: Vec<(String, String)> = s
        .snapshot
        .archived
        .iter()
        .filter(|(k, _)| k == kind)
        .cloned()
        .collect();
    let archived_head = row()
        .key("archived-toggle")
        .role("button")
        .label(t(lang, "settings.lists.archivedSection"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .padding(4.0)
        .radius(6.0)
        .hover_fill(p.surface_soft)
        .on_press(|s: &mut State| s.archived_open = !s.archived_open)
        .child(
            text(format!(
                "{}▾ {} ({})",
                if s.archived_open { "▾" } else { "▸" },
                t(lang, "settings.lists.archivedSection"),
                archived.len()
            ))
            .font(common::style(13.0, 700.0))
            .color(p.ink_muted),
        );
    children.push(el().w_full().h(1.0).fill(p.border));
    children.push(archived_head);
    if s.archived_open {
        if archived.is_empty() {
            children.push(
                text(t(lang, "settings.lists.emptyArchived"))
                    .font(common::style(13.0, 500.0))
                    .color(p.ink_muted)
                    .padding(4.0),
            );
        } else {
            for (k, target) in archived {
                let target_del = target.clone();
                let kind_del = k.clone();
                children.push(
                    row()
                        .key(format!("archived-{k}-{target}"))
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .padding(6.0)
                        .radius(8.0)
                        .fill(p.surface_soft.alpha(0.35))
                        .child(
                            text(target.clone())
                                .font(common::style(13.0, 600.0))
                                .color(p.ink)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            common::text_button(
                                format!("archived-restore-{k}-{target}"),
                                &t(lang, "settings.lists.unarchive"),
                                p,
                                false,
                            )
                            .on_press(move |s: &mut State| {
                                s.mutate(Command::Unarchive(
                                    kind_del.clone(),
                                    target_del.clone(),
                                ));
                                s.refresh();
                            }),
                        ),
                );
            }
        }
    }

    section(p, t(lang, "settings.section.lists"), children)
}

pub fn page(s: &State, p: Palette, lang: Lang) -> El {
    let back = el()
        .key("settings-back")
        .role("button")
        .label(t(lang, "settings.back"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(34.0, 34.0)
        .center()
        .radius(10.0)
        .fill(p.surface)
        .border(1.0, p.border)
        .shadow(1.0, 2.0, p.shadow)
        .hover_fill(p.surface_soft)
        .press_fill(p.border)
        .on_press(|s: &mut State| s.switch_view(View::Overview))
        .child(
            text("←")
                .mirror_in_rtl()
                .font(common::style(17.0, 700.0))
                .color(p.ink),
        );
    let header = row()
        .w_full()
        .max_w(1060.0)
        .self_center()
        .center_y()
        .gap(12.0)
        .child(back)
        .child(
            text(t(lang, "settings.title"))
                .font(common::style(22.0, 900.0))
                .color(p.ink),
        );

    let general_panel = {
        let lang_options = [
            ("auto", t(lang, "settings.language.auto")),
            ("ar", "العربية".to_string()),
            ("en", "English".to_string()),
        ];
        let theme_options = [
            ("system", t(lang, "settings.theme.system")),
            ("light", t(lang, "settings.theme.light")),
            ("dark", t(lang, "settings.theme.dark")),
        ];
        let language_col = col()
            .gap(6.0)
            .child(
                text(t(lang, "settings.language.label"))
                    .font(common::style(13.0, 700.0))
                    .color(p.ink_muted),
            )
            .child(segmented("lang", &lang_options, &s.lang_setting, p));
        let theme_col = col()
            .gap(6.0)
            .child(
                text(t(lang, "settings.section.theme"))
                    .font(common::style(13.0, 700.0))
                    .color(p.ink_muted),
            )
            .child(segmented("theme", &theme_options, &s.theme_setting, p));
        let startup_col = s.snapshot.login_item_supported.then(|| {
            let on = s.snapshot.login_item_enabled;
            let toggle = el()
                .key("settings-startup")
                .role("switch")
                .label(t(lang, "settings.startup.label"))
                .checked(on)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .size(46.0, 26.0)
                .radius(13.0)
                .fill(if on { p.accent } else { p.surface_soft })
                .border(1.0, if on { p.accent } else { p.border })
                .on_press(|s: &mut State| s.set_login_item(!s.snapshot.login_item_enabled))
                .child(
                    el().key("settings-startup-knob")
                        .size(20.0, 20.0)
                        .radius(10.0)
                        .absolute(if on { 23.0 } else { 3.0 }, 3.0)
                        .fill(if on { p.accent_ink } else { p.ink_muted })
                        .shadow(1.0, 2.0, p.shadow),
                );
            col()
                .gap(6.0)
                .child(
                    text(t(lang, "settings.startup.label"))
                        .font(common::style(13.0, 700.0))
                        .color(p.ink_muted),
                )
                .child(
                    row()
                        .items_center()
                        .gap(10.0)
                        .child(toggle)
                        .child(
                            text(t(lang, "settings.startup.hint"))
                                .font(common::style(12.5, 500.0))
                                .color(p.ink_muted)
                                .max_w(230.0)
                                .wrap(),
                        ),
                )
        });
        let mut general_row = row()
            .w_full()
            .gap(36.0)
            .items_start()
            .child(language_col)
            .child(theme_col);
        if let Some(startup_col) = startup_col {
            general_row = general_row.child(startup_col);
        }
        section(
            p,
            t(lang, "settings.section.general"),
            vec![general_row],
        )
    };

    let body = col()
        .key("settings-body")
        .w_full()
        .max_w(1060.0)
        .self_center()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(16.0)
        .padding(4.0)
        .child(general_panel)
        .child(categories_section(s, p, lang))
        .child(lists_section(s, p, lang));

    col()
        .key("settings-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .child(header)
        .child(body)
}

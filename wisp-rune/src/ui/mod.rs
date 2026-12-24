mod analysis;
mod common;
mod overview;
mod settings;
mod timeline;

use rune::{Cx, Direction, El, col, el, row, text};

use crate::i18n::{t, Lang};
use crate::theme::{palette, Palette};
use crate::{GroupBy, Period, State, View};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let lang = s.lang();
    let dark = match s.theme_setting.as_str() {
        "dark" => true,
        "light" => false,
        _ => cx.system_dark(),
    };
    let p = palette(dark);
    let dir = if lang.is_rtl() { Direction::Rtl } else { Direction::Ltr };

    let body: El = match s.view {
        View::Overview => overview::page(s, p, lang, dark),
        View::Analysis => analysis::page(s, p, lang, dark),
        View::Timeline => timeline::page(s, p, lang, dark),
        View::Settings => settings::page(s, p, lang),
    };

    let mut frame = col()
        .key("frame")
        .w_full()
        .h_full()
        .max_w(1400.0)
        .self_center()
        .px(20.0)
        .pt(12.0)
        .pb(16.0)
        .gap(12.0)
        .child(header(s, p, lang));

    let banners = s.active_banners(lang);
    if !banners.is_empty() {
        frame = frame.child(banner_row(&banners, p, lang));
    }
    frame = frame.child(body);

    col()
        .key("app")
        .w_full()
        .h_full()
        .fill(p.bg)
        .dir(dir)
        .lang(lang.code())
        .child(frame)
}

fn header(s: &State, p: Palette, lang: Lang) -> El {
    let brand = row()
        .key("brand")
        .gap(9.0)
        .center_y()
        .child(
            el().size(28.0, 28.0).center().child(
                el()
                    .size(19.0, 19.0)
                    .radius(9.5)
                    .border(3.0, p.accent)
                    .child(el().size(5.0, 5.0).radius(2.5).fill(p.accent)),
            ),
        )
        .child(
            text(t(lang, "app.brand"))
                .font(common::style(20.0, 900.0))
                .color(p.accent),
        );

    let mut period_group = row()
        .gap(2.0)
        .padding(4.0)
        .radius(999.0)
        .fill(p.surface_soft)
        .center_y();
    for period in [Period::Day, Period::Week, Period::Month] {
        let label = t(lang, &format!("analysis.period.{}", period.key()));
        let active = s.period == period;
        period_group = period_group.child(
            common::pill(format!("period-{}", period.key()), &label, active, p)
                .on_press(move |s: &mut State| s.select_period(period)),
        );
    }

    let mut tabs = row().gap(2.0).center_y();
    for (view, key, title_key) in [
        (View::Overview, "nav-overview", "overview.title"),
        (View::Analysis, "nav-analysis", "analysis.title"),
        (View::Timeline, "nav-timeline", "timeline.title"),
    ] {
        let active = s.view == view;
        let label = t(lang, title_key);
        tabs = tabs.child(
            el()
                .key(key)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .cursor(rune::Cursor::Pointer)
                .px(14.0)
                .py(7.0)
                .radius(999.0)
                .fill(if active { p.ink } else { rune::Color::TRANSPARENT })
                .hover_fill(if active { p.ink } else { p.surface_soft.alpha(0.65) })
                .press_fill(if active { p.ink } else { p.surface_soft })
                .on_press(move |s: &mut State| s.switch_view(view))
                .child(
                    text(label)
                        .font(common::style(13.0, if active { 800.0 } else { 700.0 }))
                        .color(if active { p.bg } else { p.ink_muted }),
                ),
        );
    }

    let settings_active = s.view == View::Settings;
    let gear = el()
        .key("nav-settings")
        .role("button")
        .label(t(lang, "settings.title"))
        .help("Ctrl+,")
        .focusable(true)
        .press_on_return()
        .cursor(rune::Cursor::Pointer)
        .size(36.0, 36.0)
        .center()
        .radius(10.0)
        .fill(if settings_active { p.accent } else { p.surface })
        .border(1.0, if settings_active { p.accent } else { p.border })
        .shadow(1.0, 2.0, p.shadow)
        .hover_fill(if settings_active { p.accent.brightness(1.05) } else { p.surface_soft })
        .press_fill(p.border)
        .on_press(|s: &mut State| s.toggle_settings())
        .child(
            text("⚙")
                .font(common::style(18.0, 500.0))
                .color(if settings_active { p.accent_ink } else { p.ink_muted }),
        );

    let center = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(12.0)
        .center_y()
        .justify_center()
        .child(period_group)
        .child(tabs);
    let trailing = row()
        .w(170.0)
        .shrink()
        .center_y()
        .child(el().grow(1.0))
        .child(gear);

    row()
        .key("header")
        .w_full()
        .h(52.0)
        .center_y()
        .gap(8.0)
        .child(row().w(170.0).shrink().center_y().child(brand))
        .child(center)
        .child(trailing)
}

fn banner_row(
    banners: &[(String, crate::data::BannerItem)],
    p: Palette,
    lang: Lang,
) -> El {
    let mut col_banners = col().w_full().gap(6.0);
    for (_, b) in banners {
        let msg = format!("⚠ {}", b.label);
        let dismiss = common::text_button("dismiss-banner", &t(lang, "app.banner.dismiss"), p, false)
            .on_press(|s: &mut State| s.dismiss_banners());
        col_banners = col_banners.child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .fill(p.danger_soft)
                .border(1.0, p.danger)
                .radius(12.0)
                .px(14.0)
                .py(9.0)
                .shadow(1.0, 2.0, p.shadow)
                .child(
                    text(msg)
                        .font(common::style(13.5, 700.0))
                        .color(p.danger)
                        .grow(1.0)
                        .truncate(),
                )
                .child(dismiss),
        );
    }
    col_banners
}

#[allow(dead_code)]
fn _keep_group_by_used(_: GroupBy) {}

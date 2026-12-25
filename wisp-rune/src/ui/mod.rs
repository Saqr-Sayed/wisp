mod analysis;
mod common;
mod overview;
mod settings;
mod timeline;

use rune::{Color, Cx, Cursor, Direction, El, LineCap, Path, Shape, ShapeGradient, SurfaceFit, canvas, col, el, row, text};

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
        View::Settings => settings::page(s, p, lang, dark),
    };

    let mut main = col()
        .key("frame")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(10.0)
        .child(toolbar(s, p, lang));

    let banners = s.active_banners(lang);
    if !banners.is_empty() {
        main = main.child(banner_row(&banners, p, lang));
    }
    main = main.child(body);

    row()
        .key("app")
        .w_full()
        .h_full()
        .fill(p.bg)
        .dir(dir)
        .lang(lang.code())
        .padding(10.0)
        .gap(12.0)
        .items_stretch()
        .child(sidebar(s, p, lang))
        .child(main)
}

fn circle(shape: Shape, cx: f32, cy: f32, r: f32, color: Color) -> Shape {
    let steps = 64;
    let mut path = Path::new();
    for i in 0..steps {
        let a = i as f32 * std::f32::consts::TAU / steps as f32;
        let (sin, cos) = a.sin_cos();
        let point = [cx + cos * r, cy + sin * r];
        path = if i == 0 { path.move_to(point) } else { path.line_to(point) };
    }
    shape.fill_path(&path.close(), color)
}

/// The Day Stack artwork without the icon tile: SVG rasterized at 3x, with a vector fallback.
fn mark(s: &State) -> El {
    if let Some(image) = &s.logo_image {
        return el()
            .size(crate::LOGO_SIZE, crate::LOGO_SIZE)
            .role("img")
            .label("Wisp")
            .pixels_fit(image.pixels(), SurfaceFit::Fit);
    }
    let dark = Color::srgb(0x141220);
    let cream_top = Color::srgb(0xFFF9F2);
    let cream = Color::srgb(0xFFF3E8);
    let cream_bottom = Color::srgb(0xFFEADB);
    let rose = Color::srgb(0xFF7597);
    let rose_top = Color::srgb(0xFFA7BA);
    let apricot_top = Color::srgb(0xFFD5A8);
    let apricot = Color::srgb(0xFFC48A);
    let mint_top = Color::srgb(0xAEEEDB);
    let mint = Color::srgb(0x8CE0C0);
    let peri_top = Color::srgb(0xC3CEFF);
    let peri = Color::srgb(0xA7B4FF);
    let pivot = [100.0, 172.0];
    // Corner radii and stroke widths are in points, not view_box units, so scale them to the logo box.
    let unit = crate::LOGO_SIZE / 200.0;

    let wing = |top: Color, bottom: Color, angle: f32| {
        Shape::new()
            .rounded_rect([53.5, 17.5, 93.0, 155.0], 24.5 * unit, dark)
            .rounded_rect_gradient([56.0, 20.0, 88.0, 150.0], 22.0 * unit, ShapeGradient::vertical(top, bottom))
            .rotated(angle.to_radians(), pivot)
            .view_box(200.0, 200.0)
    };

    let mut card = Shape::new()
        .rounded_rect([42.0, 46.0, 116.0, 140.0], 25.0 * unit, Color::srgb(0x07060B).alpha(0.45))
        .rounded_rect_gradient(
            [39.75, 37.75, 120.5, 144.5],
            27.25 * unit,
            ShapeGradient::vertical(cream_top, cream_bottom),
        )
        .rounded_rect_gradient(
            [44.25, 42.25, 111.5, 135.5],
            22.75 * unit,
            ShapeGradient::vertical(Color::srgb(0x2B2242), Color::srgb(0x15121F)),
        );
    card = circle(card, 100.0, 94.0, 32.1, cream);
    card = circle(card, 100.0, 94.0, 25.9, Color::srgb(0x13111E));
    card = card
        .line([100.0, 94.0], [100.0, 77.0], 6.0 * unit, LineCap::Round, cream)
        .line([100.0, 94.0], [115.0, 105.0], 4.8 * unit, LineCap::Round, rose);
    card = circle(card, 100.0, 94.0, 5.8, cream);
    card = circle(card, 100.0, 94.0, 2.3, rose);
    card = card
        .rounded_rect_gradient([67.0, 146.0, 22.0, 8.0], 4.0 * unit, ShapeGradient::vertical(rose_top, rose))
        .rounded_rect_gradient([93.0, 146.0, 16.0, 8.0], 4.0 * unit, ShapeGradient::vertical(apricot_top, apricot))
        .rounded_rect_gradient([113.0, 146.0, 20.0, 8.0], 4.0 * unit, ShapeGradient::vertical(mint_top, mint))
        .view_box(200.0, 200.0);

    let size = crate::LOGO_SIZE;
    let layer = |shape: Shape| canvas(shape).size(size, size).absolute(0.0, 0.0);
    el()
        .size(size, size)
        .role("img")
        .label("Wisp")
        .child(layer(wing(peri_top, peri, -20.0)))
        .child(layer(wing(rose_top, rose, 20.0)))
        .child(layer(card))
}

fn icon(kind: &str, color: rune::Color) -> El {
    let shape = match kind {
        "overview" => Shape::new().stroke_svg(
            "M 3.5 3.5 H 8 V 8 H 3.5 Z M 10 3.5 H 14.5 V 8 H 10 Z M 3.5 10 H 8 V 14.5 H 3.5 Z M 10 10 H 14.5 V 14.5 H 10 Z",
            1.7,
            LineCap::Round,
            color,
        ),
        "analysis" => Shape::new()
            .line([4.0, 14.5], [4.0, 9.0], 2.2, LineCap::Round, color)
            .line([9.0, 14.5], [9.0, 4.5], 2.2, LineCap::Round, color)
            .line([14.0, 14.5], [14.0, 7.0], 2.2, LineCap::Round, color),
        "timeline" => Shape::new()
            .stroke_svg("M 9 2.4 A 6.6 6.6 0 1 1 8.9 2.4", 1.7, LineCap::Round, color)
            .stroke_svg("M 9 5.4 V 9.2 L 11.7 10.7", 1.7, LineCap::Round, color),
        _ => Shape::new()
            .stroke_svg("M 3 5 H 8.5 M 12 5 H 15 M 3 9 H 5 M 8.5 9 H 15 M 3 13 H 10.5 M 14 13 H 15", 1.7, LineCap::Round, color)
            .fill_svg("M 10.25 3.2 A 1.9 1.9 0 1 0 10.25 6.8 A 1.9 1.9 0 1 0 10.25 3.2 Z", color)
            .fill_svg("M 6.75 7.2 A 1.9 1.9 0 1 0 6.75 10.8 A 1.9 1.9 0 1 0 6.75 7.2 Z", color)
            .fill_svg("M 12.25 11.2 A 1.9 1.9 0 1 0 12.25 14.8 A 1.9 1.9 0 1 0 12.25 11.2 Z", color),
    }
    .view_box(18.0, 18.0);
    canvas(shape).size(18.0, 18.0)
}

fn rail_button(
    key: &'static str,
    icon_kind: &'static str,
    label: String,
    active: bool,
    p: Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(42.0, 42.0)
        .center()
        .radius(12.0)
        .fill(if active { p.accent.alpha(0.14) } else { rune::Color::TRANSPARENT })
        .border(1.0, if active { p.accent.alpha(0.32) } else { rune::Color::TRANSPARENT })
        .hover_fill(if active { p.accent.alpha(0.18) } else { p.surface_soft })
        .press_fill(p.border)
        .on_press(on_press)
        .child(icon(icon_kind, if active { p.accent } else { p.ink_muted }))
}

fn sidebar(s: &State, p: Palette, lang: Lang) -> El {
    let mut rail = col()
        .key("sidebar")
        .w(64.0)
        .shrink()
        .fill(p.rail)
        .border(1.0, p.border)
        .radius(18.0)
        .padding(8.0)
        .gap(6.0)
        .items_center()
        .shadow(2.0, 4.0, p.shadow)
        .child(mark(s))
        .child(el().size(6.0, 6.0));

    for (view, key, title_key) in [
        (View::Overview, "nav-overview", "overview.title"),
        (View::Analysis, "nav-analysis", "analysis.title"),
        (View::Timeline, "nav-timeline", "timeline.title"),
    ] {
        let label = t(lang, title_key);
        rail = rail.child(rail_button(
            key,
            match view {
                View::Overview => "overview",
                View::Analysis => "analysis",
                _ => "timeline",
            },
            label,
            s.view == view,
            p,
            move |s: &mut State| s.switch_view(view),
        ));
    }
    rail = rail.child(el().grow(1.0)).child(rail_button(
        "nav-settings",
        "settings",
        t(lang, "settings.title"),
        s.view == View::Settings,
        p,
        |s: &mut State| s.toggle_settings(),
    ));
    rail
}

fn toolbar(s: &State, p: Palette, lang: Lang) -> El {
    let bar = row()
        .key("header")
        .w_full()
        .h(50.0)
        .shrink()
        .center_y()
        .gap(12.0)
        .px(4.0);

    if s.view == View::Settings {
        let back = el()
            .key("settings-back")
            .role("button")
            .label("Back")
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .size(34.0, 34.0)
            .center()
            .radius(10.0)
            .fill(p.surface)
            .border(1.0, p.border)
            .hover_fill(p.surface_soft)
            .press_fill(p.border)
            .shadow(1.0, 2.0, p.shadow)
            .on_press(|s: &mut State| s.switch_view(View::Overview))
            .child(
                text(if lang.is_rtl() { "→" } else { "←" })
                    .font(common::style(17.0, 700.0))
                    .color(p.ink),
            );
        return bar
            .child(back)
            .child(
                text(t(lang, "settings.title"))
                    .font(common::style(20.0, 900.0))
                    .color(p.ink),
            );
    }

    let (title_key, tag_key) = match s.view {
        View::Overview => ("overview.title", "app.tagline.overview"),
        View::Analysis => ("analysis.title", "app.tagline.analysis"),
        _ => ("timeline.title", "app.tagline.timeline"),
    };
    let mut period_group = row()
        .gap(2.0)
        .padding(4.0)
        .radius(999.0)
        .fill(p.surface_soft)
        .border(1.0, p.border)
        .center_y();
    for period in [Period::Day, Period::Week, Period::Month] {
        let label = t(lang, &format!("analysis.period.{}", period.key()));
        period_group = period_group.child(
            common::pill(format!("period-{}", period.key()), &label, s.period == period, p)
                .on_press(move |s: &mut State| s.select_period(period)),
        );
    }

    bar.child(
        col()
            .gap(1.0)
            .child(
                text(t(lang, title_key))
                    .font(common::style(20.0, 900.0))
                    .color(p.ink),
            )
            .child(
                text(t(lang, tag_key))
                    .font(common::style(11.5, 600.0))
                    .color(p.ink_muted),
            ),
    )
    .child(el().grow(1.0))
    .child(period_group)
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

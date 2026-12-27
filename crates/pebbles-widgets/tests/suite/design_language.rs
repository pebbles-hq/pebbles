//! Design languages (§2 blocker): `DesignLanguage::{Default,Material,Tailwind}` is
//! applied across the whole catalog via `set_design`, yet nothing tested that the
//! switch actually reshapes the tokens. A token regression would silently restyle
//! every catalog widget. One test per language pins the seeded radius / spacing /
//! control padding + height / density (and the density-scaled `pad_all`), then
//! mounts a widget under that language to prove the catalog re-skins without panic.

use pebbles_foundation::EdgeInsets;
use pebbles_testing::Harness;
use pebbles_widgets::button;
use pebbles_widgets::theme::{DesignLanguage, Theme, set_design, set_theme, theme};

/// Mounting a real control under `lang` must lay out + paint (the "applied
/// catalog-wide" smoke).
fn skinned_button() -> impl pebbles_core::IntoWidget {
    button("Go").on_pressed(|| {})
}

fn draw_a_widget() {
    let mut h = Harness::new();
    h.mount(skinned_button);
    h.draw();
}

#[test]
fn default_seeds_sharp_dense_tokens() {
    set_design(DesignLanguage::Default);
    let t = theme();
    assert_eq!(t.design, DesignLanguage::Default);
    assert_eq!(t.radius, 0.0, "Default is truly square");
    assert_eq!(t.spacing, 6.0);
    assert_eq!(t.control_pad_x, 10.0);
    assert_eq!(t.control_pad_y, 4.0);
    assert_eq!(t.control_height, 28.0);
    assert_eq!(t.density, 0.82);
    assert_eq!(t.pill(), t.radius, "Default tags are square, not pills");
    assert_eq!(t.pad_all(8.0), EdgeInsets::all(8.0 * 0.82), "padding scales by density");
    draw_a_widget();
    set_theme(Theme::light());
}

#[test]
fn tailwind_seeds_the_original_rounded_tokens() {
    set_design(DesignLanguage::Tailwind);
    let t = theme();
    assert_eq!(t.design, DesignLanguage::Tailwind);
    assert_eq!(t.radius, 8.0);
    assert_eq!(t.spacing, 8.0);
    assert_eq!(t.control_pad_x, 16.0);
    assert_eq!(t.control_pad_y, 9.0);
    assert_eq!(t.control_height, 36.0);
    assert_eq!(t.density, 1.0);
    assert_eq!(t.pill(), 999.0, "Tailwind tags are fully rounded");
    assert_eq!(t.pad_all(8.0), EdgeInsets::all(8.0), "density 1.0 = unscaled padding");
    draw_a_widget();
    set_theme(Theme::light());
}

#[test]
fn material_seeds_roomy_elevated_tokens() {
    set_design(DesignLanguage::Material);
    let t = theme();
    assert_eq!(t.design, DesignLanguage::Material);
    assert_eq!(t.radius, 18.0);
    assert_eq!(t.spacing, 8.0);
    assert_eq!(t.control_pad_x, 24.0);
    assert_eq!(t.control_pad_y, 10.0);
    assert_eq!(t.control_height, 40.0);
    assert_eq!(t.density, 1.2);
    assert_eq!(t.pill(), 999.0, "Material tags are fully rounded");
    assert_eq!(t.pad_all(10.0), EdgeInsets::all(10.0 * 1.2), "padding scales by density");
    draw_a_widget();
    set_theme(Theme::light());
}

/// A checkbox stays square enough to tell from a radio button, in every look.
#[test]
fn a_checkbox_is_never_round() {
    for look in [DesignLanguage::Default, DesignLanguage::Tailwind, DesignLanguage::Material] {
        set_design(look);
        let mut h = Harness::new();
        h.mount(|| {
            pebbles_widgets::align(pebbles_foundation::Alignment::TOP_LEFT, pebbles_widgets::checkbox(true))
        });
        h.draw();
        let id = h.find::<pebbles_render::RenderDecoratedBox>().expect("the box");
        let r = h.object::<pebbles_render::RenderDecoratedBox>(id).decoration.radius.max();
        assert!(r <= h.size_of(id).width / 3.0, "{look:?}: {r} on {:?}", h.size_of(id));
    }
    set_design(DesignLanguage::Default);
}

/// A chip is as wide as its content, in every look.
#[test]
fn a_chip_hugs_its_label_in_a_wrap() {
    for look in [DesignLanguage::Default, DesignLanguage::Tailwind, DesignLanguage::Material] {
        set_design(look);
        let mut h = Harness::new().window(600.0, 200.0);
        h.mount(|| {
            pebbles_widgets::wrap(vec![pebbles_core::IntoWidget::into_widget(pebbles_widgets::chip("Chip"))])
        });
        h.draw();
        let id = h.find::<pebbles_render::RenderDecoratedBox>().expect("the chip");
        assert!(h.size_of(id).width < 120.0, "{look:?}: {:?}", h.size_of(id));
    }
    set_design(DesignLanguage::Default);
}

/// `w` in the window's corner, at its own size.
fn corner(w: impl pebbles_core::IntoWidget) -> pebbles_core::widget::AnyWidget {
    pebbles_core::IntoWidget::into_widget(pebbles_widgets::align(pebbles_foundation::Alignment::TOP_LEFT, w))
}

/// The first box drawn for `build` in `look`: its corners, whether it has a line, whether it is lifted, its height.
fn first_box(look: DesignLanguage, build: fn() -> pebbles_core::widget::AnyWidget) -> (f64, bool, bool, f64) {
    set_design(look);
    let mut h = Harness::new().window(600.0, 400.0);
    h.mount(build);
    h.draw();
    let id = h.find::<pebbles_render::RenderDecoratedBox>().expect("a box");
    let d = h.object::<pebbles_render::RenderDecoratedBox>(id).decoration.clone();
    let line = d.border.is_some_and(|b| b.top.width > 0.0 && b.top.color.components[3] > 0.0);
    let out = (d.radius.max(), line, !d.shadows.is_empty(), h.size_of(id).height);
    set_design(DesignLanguage::Default);
    out
}

/// The same widget keeps its structure and takes the look's corners, line and lift.
#[test]
fn a_look_decides_corners_line_and_lift() {
    use pebbles_widgets::{ButtonVariant, card, chip, text};
    let [compact, modern, material] =
        [DesignLanguage::Default, DesignLanguage::Tailwind, DesignLanguage::Material];

    let a_card = || corner(card().child(text("x")));
    let (r, line, lifted, _) = first_box(compact, a_card);
    assert_eq!((r, line, lifted), (0.0, true, false), "compact: square, a hairline, flat");
    let (r, line, _, _) = first_box(modern, a_card);
    assert_eq!((r, line), (8.0, true), "modern: the theme's corners and a hairline");
    let (r, line, lifted, _) = first_box(material, a_card);
    assert_eq!((r, line, lifted), (12.0, false, true), "material: corner 12, elevation 1, no line");

    let a_button = || corner(button("Go").variant(ButtonVariant::Primary).on_pressed(|| {}));
    assert_eq!(first_box(compact, a_button).0, 0.0);
    assert_eq!(first_box(modern, a_button).0, 8.0);
    let (r, _, lifted, h) = first_box(material, a_button);
    assert!(r >= h / 2.0, "material: a stadium, {r} on {h}");
    assert!(!lifted, "material: a filled button lies flat at rest");
    assert_eq!(h, 40.0);

    let (r, line, _, h) = first_box(material, || corner(chip("Chip")));
    assert_eq!((r, line, h), (8.0, true, 32.0), "material: 32 high, corner 8, outlined");
}

/// A theme with corners of the developer's own keeps them, in Material too.
#[test]
fn own_corners_win_over_materials() {
    set_design(DesignLanguage::Material);
    let mut own = theme();
    own.radius = 3.0;
    set_theme(own);
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount(|| corner(pebbles_widgets::card().child(pebbles_widgets::text("x"))));
    h.draw();
    let id = h.find::<pebbles_render::RenderDecoratedBox>().expect("the card");
    assert_eq!(h.object::<pebbles_render::RenderDecoratedBox>(id).decoration.radius.max(), 3.0);
    set_theme(Theme::light());
}

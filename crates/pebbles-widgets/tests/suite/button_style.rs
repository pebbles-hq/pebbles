//! PF4: Flutter's `ButtonStyle` on a button, an icon button and a floating button, per state.

use pebbles_core::{AnyWidget, IntoWidget};
use pebbles_foundation::{Color, EdgeInsets, Offset, Rect, Size};
use pebbles_render::{
    BorderSide, BoxDecoration, BoxShape, FontWeight, RenderDecoratedBox, RenderOpacity, RenderParagraph,
    TextStyle, tabler,
};
use pebbles_testing::Harness;
use pebbles_widgets::{
    ButtonStyle, ButtonVariant, OutlinedBorder, WidgetState as S, WidgetStateProperty as P, button, center,
    fab, icon_button,
};

const BLUE: Color = Color::from_rgb8(37, 99, 235);
const NAVY: Color = Color::from_rgb8(30, 58, 138);
const GREY: Color = Color::from_rgb8(148, 163, 184);
const WHITE: Color = Color::WHITE;

/// Every setting, some of them per state.
fn full() -> ButtonStyle {
    ButtonStyle::new()
        .background_color(P::all(BLUE).when(S::Hovered, NAVY).when(S::Disabled, GREY))
        .foreground_color(WHITE)
        .elevation(P::all(2.0).when(S::Hovered, 8.0))
        .shadow_color(BLUE)
        .padding(EdgeInsets::symmetric(30.0, 10.0))
        .minimum_size(Size::new(200.0, 60.0))
        .side(BorderSide::new(GREY, 3.0))
        .shape(OutlinedBorder::rounded(12.0))
        .text_style(TextStyle::new().font_size(19.0).font_weight(FontWeight::BOLD))
}

fn harness(root: fn() -> AnyWidget) -> Harness {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount(root);
    h.settle();
    h
}

/// The button's box: its decoration and where it is.
fn look(h: &Harness) -> (BoxDecoration, Rect) {
    let id = h.find::<RenderDecoratedBox>().expect("a decorated box");
    (h.object::<RenderDecoratedBox>(id).decoration.clone(), h.rect_of(id))
}

fn same(a: Option<Color>, b: Color) -> bool {
    a.is_some_and(|a| a.components.iter().zip(b.components).all(|(x, y)| (x - y).abs() < 0.004))
}

#[test]
fn a_button_takes_every_setting() {
    let h = harness(|| center(button("Save").style(full()).on_pressed(|| {})).into_widget());
    let (d, r) = look(&h);
    assert!(same(d.color, BLUE), "{:?}", d.color);
    assert_eq!((r.width(), r.height()), (200.0, 60.0));
    assert_eq!((d.radius.max(), d.border.unwrap().top.width), (12.0, 3.0));
    assert_eq!(d.shadows.len(), 3);
    assert_eq!(d.shadows[1].offset.y, 2.0);
    assert!(d.shadows[1].color.components[2] > 0.9, "the shadow has the style's colour");
    let p = h.object::<RenderParagraph>(h.find::<RenderParagraph>().unwrap());
    assert_eq!((p.style.font_size, p.style.weight, p.style.color), (19.0, 700.0, WHITE));
}

#[test]
fn hovering_moves_to_the_hovered_values_and_back() {
    let mut h = harness(|| center(button("Save").style(full()).on_pressed(|| {})).into_widget());
    h.hover(Offset::new(200.0, 100.0));
    h.tick(0.02);
    h.tick(0.04);
    let half = look(&h).0;
    assert!(!same(half.color, BLUE) && !same(half.color, NAVY), "on its way: {:?}", half.color);
    h.settle();
    let (d, _) = look(&h);
    assert!(same(d.color, NAVY), "{:?}", d.color);
    assert_eq!(d.shadows[1].offset.y, 8.0, "lifted to 8");
    h.hover(Offset::new(2.0, 2.0));
    h.settle();
    assert!(same(look(&h).0.color, BLUE));
}

#[test]
fn a_disabled_look_replaces_the_dimming() {
    let own = harness(|| center(button("Save").style(full()).disabled(true)).into_widget());
    assert!(same(look(&own).0.color, GREY));
    assert!(own.find::<RenderOpacity>().is_none(), "not dimmed on top of its own look");
    let plain = harness(|| {
        center(button("Save").style(ButtonStyle::new().background_color(BLUE)).disabled(true)).into_widget()
    });
    assert!(plain.find::<RenderOpacity>().is_some(), "without one it is dimmed as before");
}

#[test]
fn an_overlay_lies_over_the_background() {
    let mut h = harness(|| {
        let s = ButtonStyle::new()
            .background_color(WHITE)
            .overlay_color(P::new().when(S::Hovered, Color::BLACK.with_alpha(0.5)));
        center(button("Save").style(s).on_pressed(|| {})).into_widget()
    });
    assert!(same(look(&h).0.color, WHITE));
    h.hover(Offset::new(200.0, 100.0));
    h.settle();
    assert!(same(look(&h).0.color, Color::new([0.5, 0.5, 0.5, 1.0])), "{:?}", look(&h).0.color);
}

#[test]
fn a_style_without_states_keeps_the_buttons_own_hover() {
    let mut h = harness(|| {
        center(button("Save").style(ButtonStyle::new().background_color(BLUE)).on_pressed(|| {}))
            .into_widget()
    });
    h.hover(Offset::new(200.0, 100.0));
    h.settle();
    let c = look(&h).0.color;
    assert!(c.is_some() && !same(c, BLUE), "still shows it is hovered: {c:?}");
}

#[test]
fn sizes_hold_as_in_flutter() {
    let size = |s: ButtonStyle| {
        thread_local!(static STYLE: std::cell::RefCell<ButtonStyle> = std::cell::RefCell::new(ButtonStyle::new()));
        STYLE.with(|c| *c.borrow_mut() = s);
        let h = harness(|| center(button("Go").style(STYLE.with(|c| c.borrow().clone()))).into_widget());
        let r = look(&h).1;
        (r.width(), r.height())
    };
    assert_eq!(size(ButtonStyle::new().fixed_size(Size::new(150.0, 44.0))), (150.0, 44.0));
    assert_eq!(size(ButtonStyle::new().fixed_size(Size::new(150.0, f64::INFINITY))).0, 150.0);
    let both = ButtonStyle::new().fixed_size(Size::new(150.0, 44.0)).maximum_size(Size::new(120.0, 99.0));
    assert_eq!(size(both), (120.0, 44.0), "the greatest size holds over the fixed one");
}

#[test]
fn shapes_and_merge() {
    let h = harness(|| {
        let s = ButtonStyle::new().shape(OutlinedBorder::Circle).merge(&full());
        center(button("Save").style(s)).into_widget()
    });
    let d = look(&h).0;
    assert_eq!(d.shape, BoxShape::Circle, "its own shape wins");
    assert!(same(d.color, BLUE), "the rest comes from the other");
}

#[test]
fn icon_and_floating_buttons_take_the_same_style() {
    let h = harness(|| {
        center(icon_button(tabler::CHECK).variant(ButtonVariant::Primary).style(full())).into_widget()
    });
    let (d, r) = look(&h);
    assert!(same(d.color, BLUE) && d.border.is_some() && d.shadows.len() == 3);
    assert_eq!((r.width(), r.height()), (200.0, 60.0));
    let h = harness(|| center(fab(tabler::CHECK).style(full())).into_widget());
    let (d, r) = look(&h);
    assert!(same(d.color, BLUE) && d.radius.max() == 12.0);
    assert_eq!((r.width(), r.height()), (200.0, 60.0));
}

#[test]
fn an_unstyled_button_looks_as_it_did() {
    let a = harness(|| center(button("Save")).into_widget());
    let b = harness(|| center(button("Save").style(ButtonStyle::new())).into_widget());
    let ((x, rx), (y, ry)) = (look(&a), look(&b));
    assert_eq!((x.color, x.radius, rx), (y.color, y.radius, ry));
}

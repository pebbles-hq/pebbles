//! Gravel D.16 fixes, generic in Pebbles: popups stay inside the window, tooltips yield to a
//! press and to the title bar, the tab-strip style overlay scrollbar, and `Select`'s trigger.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Axis, Offset, Size};
use pebbles_render::RenderScroll;
use pebbles_testing::Harness;
use pebbles_widgets::overlay;
use pebbles_widgets::window_chrome::window_drag_area;
use pebbles_widgets::{
    Side, button, column, container, gap_h, row, scroll_view, select, show_passive_flip, text, tooltip,
};

fn at(h: &Harness, t: &str) -> (Offset, Size) {
    let id = *h.find_all_text(t).last().unwrap_or_else(|| panic!("no text {t}"));
    (h.ui.render_tree().absolute_offset(id), h.size_of(id))
}

fn blank() -> impl IntoWidget {
    container().width(10.0).height(10.0)
}

#[test]
fn a_wide_passive_popup_shifts_left_and_flips_above_its_anchor() {
    let mut h = Harness::new().window(400.0, 320.0);
    h.mount(blank);
    h.frames(2);
    h.ui.make_current();
    // A 340x100 list opened below a line at y=250 (the line's top is 230), 100 px from the
    // right edge: it neither fits right nor below.
    show_passive_flip(
        container().width(340.0).height(100.0).child(text("WIDELIST")).into_widget(),
        300.0,
        252.0,
        230.0,
    );
    h.frames(3);
    let (o, _) = at(&h, "WIDELIST");
    assert_eq!(o.x, 52.0, "pulled back inside the window (400 - 340 - 8)");
    assert_eq!(o.y, 130.0, "flipped so its bottom sits on the anchor's top");
}

#[test]
fn a_tip_hides_when_its_target_is_pressed_and_stays_hidden() {
    let mut h = Harness::new().window(400.0, 320.0);
    fn root() -> impl IntoWidget {
        column(pebbles_core::children![tooltip("Run it", button("Go").on_pressed(|| {})).delay(0.2)])
    }
    h.mount(root);
    h.frames(2);
    let (o, s) = at(&h, "Go");
    let c = Offset::new(o.x + s.width / 2.0, o.y + s.height / 2.0);
    h.hover(c);
    h.advance(0.4);
    h.frames(2);
    assert!(overlay::passive_is_open(), "the tip shows after the delay");
    h.click(c);
    h.frames(3);
    assert!(!overlay::passive_is_open(), "pressing the target hides the tip, focus must not bring it back");
    h.advance(1.0);
    h.frames(3);
    assert!(!overlay::passive_is_open(), "and nothing brings it back later");
    // A press while the delay is still running cancels the tip.
    h.hover(Offset::new(390.0, 300.0));
    h.hover(c);
    h.advance(0.05);
    h.click(c);
    h.advance(0.5);
    h.frames(2);
    assert!(!overlay::passive_is_open(), "a press during the delay cancels the tip");
    // Keyboard focus still explains the control.
    h.hover(Offset::new(390.0, 300.0));
    h.ui.make_current();
    pebbles_core::focus::set_focus(None);
    h.frames(2);
    h.press_tab();
    h.frames(2);
    assert!(overlay::passive_is_open(), "Tab onto the target shows its tip");
}

#[test]
fn a_tip_keeps_below_a_title_bar() {
    let mut h = Harness::new().window(400.0, 320.0);
    fn root() -> impl IntoWidget {
        column(pebbles_core::children![
            container().height(40.0).child(window_drag_area(0, container())),
            tooltip("Tip", container().width(60.0).height(24.0).child(text("Target")))
                .side(Side::Top)
                .delay(0.1),
        ])
        .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
    }
    h.mount(root);
    h.frames(3);
    h.ui.make_current();
    assert!((overlay::chrome_bottom() - 40.0).abs() < 0.5, "title bar bottom: {}", overlay::chrome_bottom());
    let (o, s) = at(&h, "Target");
    h.hover(Offset::new(o.x + s.width / 2.0, o.y + s.height / 2.0));
    h.advance(0.3);
    h.frames(3);
    let (tip, _) = at(&h, "Tip");
    assert!(tip.y >= 40.0, "the tip sits over the title bar at y={}", tip.y);
}

#[test]
fn an_overlay_scrollbar_shows_only_while_the_pointer_is_over_the_viewport() {
    let mut h = Harness::new().window(400.0, 300.0);
    fn root() -> impl IntoWidget {
        row(pebbles_core::children![
            container().width(250.0).height(200.0).child(
                scroll_view(column((0..40).map(|_| gap_h(30.0).into_widget()).collect::<Vec<_>>()))
                    .overlay_scrollbar()
            ),
            container().width(100.0).height(200.0),
        ])
        .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
    }
    h.mount(root);
    h.frames(3);
    let shown = |h: &Harness| {
        let id = h
            .find_all::<RenderScroll>()
            .into_iter()
            .find(|&i| h.object::<RenderScroll>(i).axis == Axis::Vertical)
            .unwrap();
        h.object::<RenderScroll>(id).scrollable()
    };
    assert!(!shown(&h), "no bar at rest");
    h.hover(Offset::new(100.0, 100.0));
    assert!(shown(&h), "bar while the pointer is over the viewport");
    h.hover(Offset::new(330.0, 100.0));
    assert!(!shown(&h), "bar gone when the pointer leaves");
}

#[test]
fn a_select_trigger_ellipsizes_so_the_chevron_stays_inside() {
    let mut h = Harness::new().window(400.0, 200.0);
    fn root() -> impl IntoWidget {
        container()
            .width(128.0)
            .height(36.0)
            .child(select(["Choose the entity to query from"]).width(128.0).value(0))
    }
    h.mount(root);
    h.frames(3);
    let combo = h
        .semantics_tree()
        .into_iter()
        .find(|n| n.props.role == pebbles_render::SemanticsRole::ComboBox)
        .unwrap();
    let (o, s) = at(&h, "Choose the entity to query from");
    assert!(
        o.x + s.width <= combo.bounds.x1 - 30.0,
        "label ends at {} in a field ending at {}",
        o.x + s.width,
        combo.bounds.x1
    );
}

#[test]
fn an_autofocus_select_takes_the_keyboard_on_mount() {
    let mut h = Harness::new().window(400.0, 200.0);
    fn root() -> impl IntoWidget {
        select(["One", "Two"]).autofocus()
    }
    h.mount(root);
    h.frames(3);
    h.press("Enter");
    h.frames(2);
    assert!(overlay::is_open(), "Enter opened the menu, so the select had focus");
}

/// Gravel's side panel: header + `expanded(scroll_view(fields…))` beside an editor. The wheel
/// scrolls it over plain rows, a text field and a select alike (needs a `settle`: the offset
/// moves by spring animation).
#[test]
fn the_wheel_scrolls_a_side_panel_scroll_view_over_fields_and_selects() {
    use pebbles_widgets::{expanded, text_field};
    fn root() -> impl IntoWidget {
        row(pebbles_core::children![
            expanded(container()),
            container().width(260.0).child(column(pebbles_core::children![
                text("PROPERTIES"),
                expanded(scroll_view(
                    column(
                        (0..30)
                            .map(|i| match i {
                                1 => container().height(28.0).child(text_field().value("x")).into_widget(),
                                3 => container()
                                    .height(28.0)
                                    .child(select(["Yes", "No"]).width(200.0))
                                    .into_widget(),
                                _ => gap_h(30.0).into_widget(),
                            })
                            .collect::<Vec<_>>()
                    )
                    .main_axis_size(pebbles_foundation::MainAxisSize::Min)
                )),
            ])),
        ])
    }
    let mut h = Harness::new().window(500.0, 300.0);
    h.mount(root);
    h.frames(3);
    let id = h.find_all::<RenderScroll>().into_iter().next().unwrap();
    for y in [150.0, 60.0 + 30.0 + 14.0, 60.0 + 3.0 * 30.0 + 14.0] {
        let before = h.object::<RenderScroll>(id).offset;
        h.scroll(Offset::new(380.0, y), 60.0);
        h.settle();
        let after = h.object::<RenderScroll>(id).offset;
        assert!(after > before + 10.0, "wheel at y={y} didn't scroll: {before} -> {after}");
    }
}

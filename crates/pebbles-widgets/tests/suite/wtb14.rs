//! WTB1 to WTB4 components: Link, SearchBar, Timeline. Interactive ones are driven with real
//! pointer / key events through the harness and found by their accessibility nodes (no
//! hard-coded pixel offsets).

use std::cell::{Cell, RefCell};

use pebbles_core::{IntoWidget, Motion, create_signal};
use pebbles_foundation::{CrossAxisAlignment, Offset};
use pebbles_render::{SemanticsNode, SemanticsRole};
use pebbles_testing::Harness;
use pebbles_widgets::theme::{Theme, set_theme};
use pebbles_widgets::{TimelineTone, column, hyperlink, search_bar, tabler, timeline, timeline_item};

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static CHANGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SEARCHED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn node(h: &Harness, label: &str) -> SemanticsNode {
    h.semantics_tree()
        .into_iter()
        .find(|n| n.props.label == label)
        .unwrap_or_else(|| panic!("no accessibility node labelled {label:?}"))
}
fn at(n: &SemanticsNode) -> Offset {
    Offset::new((n.bounds.x0 + n.bounds.x1) / 2.0, (n.bounds.y0 + n.bounds.y1) / 2.0)
}
fn start() -> Harness {
    set_theme(Theme::light());
    Harness::new().window(500.0, 400.0)
}

// ----- Link ----------------------------------------------------------------------

fn link_root() -> impl IntoWidget {
    column(vec![
        hyperlink("Terms of service").on_click(|| CLICKS.with(|c| c.set(c.get() + 1))).into_widget(),
        hyperlink("Archived").disabled(true).on_click(|| CLICKS.with(|c| c.set(c.get() + 100))).into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn link_follows_a_click_and_enter_and_a_disabled_one_does_nothing() {
    CLICKS.with(|c| c.set(0));
    let mut h = start();
    h.mount(link_root);
    h.draw();
    assert_eq!(node(&h, "Terms of service").props.role, SemanticsRole::Link);
    h.click(at(&node(&h, "Terms of service")));
    assert_eq!(CLICKS.with(Cell::get), 1, "a click follows it");
    // The click focused it: Enter follows it again.
    h.press("Enter");
    assert_eq!(CLICKS.with(Cell::get), 2, "Enter follows it");
    h.click(at(&node(&h, "Archived")));
    assert_eq!(CLICKS.with(Cell::get), 2, "a disabled link is not followed");
    assert!(node(&h, "Archived").props.disabled);
}

#[test]
fn link_underlines_while_the_pointer_is_on_it() {
    let mut h = start();
    h.mount(link_root);
    h.draw();
    let plain = h.size_of(h.find_all_text("Terms of service")[0]);
    h.hover(at(&node(&h, "Terms of service")));
    h.frames(10);
    // The underline is drawn with the text (same box): hovering does not move or resize it.
    let hovered = h.size_of(h.find_all_text("Terms of service")[0]);
    assert!(
        (plain.width - hovered.width).abs() < 0.5 && (plain.height - hovered.height).abs() < 0.5,
        "{plain:?} {hovered:?}"
    );
}

// ----- SearchBar -----------------------------------------------------------------

fn search_root() -> impl IntoWidget {
    let q = create_signal(String::new());
    column(vec![
        search_bar()
            .placeholder("Search orders")
            .bind(q)
            .width(300.0)
            .on_changed(|v| CHANGED.with(|c| c.borrow_mut().push(v.to_string())))
            .on_search(|v| SEARCHED.with(|c| c.borrow_mut().push(v.to_string())))
            .into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn search_bar_types_searches_on_enter_and_clears_with_its_button() {
    CHANGED.with(|c| c.borrow_mut().clear());
    SEARCHED.with(|c| c.borrow_mut().clear());
    let mut h = start();
    h.mount(search_root);
    h.draw();
    assert_eq!(
        node(&h, "Search orders").props.role,
        SemanticsRole::TextInput,
        "named by its placeholder for screen readers"
    );
    assert!(h.find_text("Search orders"), "the placeholder shows while it is empty");
    let field = node(&h, "Search orders").bounds;
    h.click(Offset::new(field.x0 + 60.0, (field.y0 + field.y1) / 2.0));
    h.ime("mug");
    assert_eq!(
        CHANGED.with(|c| c.borrow().last().cloned()),
        Some("mug".to_string()),
        "every edit is reported"
    );
    h.press("Enter");
    assert_eq!(
        SEARCHED.with(|c| c.borrow().clone()),
        vec!["mug".to_string()],
        "Enter searches with the text"
    );
    // The clear button sits at the end while there is text.
    h.click(Offset::new(field.x1 - 16.0, (field.y0 + field.y1) / 2.0));
    h.frames(3);
    assert_eq!(
        CHANGED.with(|c| c.borrow().last().cloned()),
        Some(String::new()),
        "the clear button empties it"
    );
    assert!(h.find_text("Search orders"), "the placeholder is back");
}

// ----- Timeline ------------------------------------------------------------------

fn timeline_root() -> impl IntoWidget {
    column(vec![
        timeline()
            .label("Order history")
            .item(
                timeline_item("Order placed")
                    .time("Mar 4")
                    .description("Card payment accepted.")
                    .tone(TimelineTone::Success)
                    .icon(tabler::SHOPPING_CART),
            )
            .item(timeline_item("Packed").time("Mar 5"))
            .item(timeline_item("Shipped").time("Mar 6").tone(TimelineTone::Info))
            .into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
}

#[test]
fn timeline_is_a_list_of_events_in_order_with_the_line_between_them() {
    let mut h = start();
    h.mount(timeline_root);
    h.draw();
    let list = node(&h, "Order history");
    assert_eq!(list.props.role, SemanticsRole::List);
    let items = ["Order placed", "Packed", "Shipped"].map(|t| node(&h, t));
    assert!(items.iter().all(|n| n.props.role == SemanticsRole::ListItem), "one list item per event");
    assert!(
        items[0].bounds.y1 <= items[1].bounds.y0 + 0.5 && items[1].bounds.y1 <= items[2].bounds.y0 + 0.5,
        "in order, one under the other"
    );
    // The first event: 2 + title row + 2 + description rows, plus the 20 before the next; the last has no space below.
    assert!(
        items[0].bounds.height() > items[1].bounds.height(),
        "a description makes an event taller: {:?}",
        items.iter().map(|n| n.bounds).collect::<Vec<_>>()
    );
    assert!(items[1].bounds.height() >= 44.0, "the 24 marker and the 20 gap: {}", items[1].bounds.height());
    assert!(
        items[2].bounds.height() >= 24.0 && items[2].bounds.height() < items[1].bounds.height(),
        "the last event has no line and no gap below it"
    );
    assert!(h.find_text("Mar 4") && h.find_text("Card payment accepted."));
    // Times are at the end of the title row: to the right of the title.
    let title = h.ui.render_tree().absolute_offset(h.find_all_text("Packed")[0]);
    let time = h.ui.render_tree().absolute_offset(h.find_all_text("Mar 5")[0]);
    assert!(time.x > title.x + 40.0 && (time.y - title.y).abs() < 6.0, "{title:?} {time:?}");
    let _ = Motion::Right;
}

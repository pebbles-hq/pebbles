//! Scrolling a list or a grid builds only the items that come into view: an item keeps its element while it stays in the
//! window (Flutter keeps a sliver's children by index), also without [`ListView::item_key`].

use std::cell::Cell;

use pebbles_core::{IntoWidget, component_memo};
use pebbles_foundation::Offset;
use pebbles_render::ScrollUnit;
use pebbles_testing::Harness;
use pebbles_widgets::{GridView, ListView, SizedBox, text};

thread_local!(static BUILT: Cell<usize> = const { Cell::new(0) });

#[derive(Clone, PartialEq)]
struct Item(usize);

fn item(p: &Item) -> impl IntoWidget + use<> {
    BUILT.with(|b| b.set(b.get() + 1));
    text(format!("item {}", p.0))
}

/// The items built by 40 wheel steps of one row (20 px) in a window of ten rows.
fn built_by_scrolling(w: impl IntoWidget) -> usize {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(SizedBox::exact(300.0, 200.0, w));
    h.frames(2);
    h.wheel(Offset::new(100.0, 100.0), Offset::new(0.0, 400.0), ScrollUnit::Pixels);
    h.settle();
    BUILT.with(|b| b.set(0));
    for _ in 0..40 {
        h.wheel(Offset::new(100.0, 100.0), Offset::new(0.0, 20.0), ScrollUnit::Pixels);
        h.settle();
    }
    assert!(h.find_text("item 200") || h.find_text("item 65"), "it did scroll");
    BUILT.with(|b| b.get())
}

#[test]
fn a_list_builds_only_the_rows_that_come_into_view() {
    assert!(built_by_scrolling(ListView::builder(500, 20.0, |i| component_memo(item, Item(i)))) <= 42);
    assert!(built_by_scrolling(ListView::variable(500, |_| 20.0, |i| component_memo(item, Item(i)))) <= 42);
    assert!(built_by_scrolling(ListView::separated(500, 19.0, 1.0, |i| component_memo(item, Item(i)), |_| text("-"))) <= 42);
}

#[test]
fn a_grid_builds_only_the_cells_that_come_into_view() {
    assert!(built_by_scrolling(GridView::builder(900, 3, 20.0, |i| component_memo(item, Item(i)))) <= 3 * 42);
    assert!(built_by_scrolling(GridView::builder(900, 3, 20.0, |i| component_memo(item, Item(i))).spans(|_| (1, 1))) <= 3 * 42);
}

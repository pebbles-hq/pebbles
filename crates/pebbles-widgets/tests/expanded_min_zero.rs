//! `Expanded::min_zero` is CSS `min-width: 0` on a flex item: the item takes exactly its share of the row even when
//! its content's min-content (here one unbreakable word, far wider than the row) is wider; without it the share stops
//! at the min-content (CSS `min-width: auto`) and the item pushes what follows past the row.

use pebbles_core::{AnyWidget, IntoWidget, children};
use pebbles_testing::Harness;
use pebbles_widgets::*;

fn page(item: Expanded) -> AnyWidget {
    row(children![
        sized_box(spacer()).width(40.0).height(30.0),
        item,
        sized_box(text("after")).width(10.0).height(20.0)
    ])
    .into_widget()
}

fn wide() -> Column {
    column(children![text("Supercalifragilisticexpialidocious-and-then-some-more-letters-without-a-break")])
}

/// The x of the box that follows the flex item in a 300 px row: 40 px lead, the item, then a 10 px box.
fn after_x(mount: fn() -> AnyWidget) -> f64 {
    let mut h = Harness::new().window(300.0, 100.0);
    h.mount(mount);
    h.draw();
    let t = *h.find_all_text("after").first().expect("the box after the item");
    h.ui.render_tree().absolute_offset(t).x
}

#[test]
fn min_zero_item_takes_its_share() {
    let x = after_x(|| page(expanded(wide()).min_zero()));
    assert!(
        (x - 290.0).abs() < 0.5,
        "a min-width: 0 item takes the 250 px left, so the last box starts at 290: {x}"
    );
}

#[test]
fn default_item_keeps_its_min_content() {
    let x = after_x(|| page(expanded(wide())));
    assert!(x > 300.0, "a min-width: auto item keeps its word's min-content, past the row: {x}");
}

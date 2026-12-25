//! A column of ellipsis text under an Expanded in a row takes the room left, not its longest line's width
//! (CSS `min-width: 0` / Flutter's Expanded): the long subtitle is cut with an ellipsis inside the row.

use pebbles_core::{IntoWidget, children};
use pebbles_foundation::{CrossAxisAlignment, MainAxisSize};
use pebbles_testing::Harness;
use pebbles_widgets::*;

#[test]
fn expanded_column_of_ellipsis_text_shrinks_to_its_slot() {
    let mut h = Harness::new().window(300.0, 100.0);
    h.mount(|| {
        row(children![
            sized_box(spacer()).width(40.0).height(30.0),
            expanded(
                column(children![
                    text("Title").max_lines(1),
                    text(
                        "A very long subtitle that cannot possibly fit in the room that is left of this row"
                    )
                    .max_lines(1)
                    .ellipsis(),
                ])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min)
            ),
        ])
        .into_widget()
    });
    h.draw();
    let sub = *h
        .find_all_text("A very long subtitle that cannot possibly fit in the room that is left of this row")
        .first()
        .expect("subtitle");
    let o = h.ui.render_tree().absolute_offset(sub);
    let s = h.size_of(sub);
    assert!(o.x + s.width <= 300.5, "subtitle ends inside the 300 px row: x={} w={}", o.x, s.width);
}

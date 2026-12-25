//! CSS `display:flex` inside `display:flex`: a content-sized row that holds a flexible text, beside a flexible sibling, takes
//! its content's natural width (Chrome: the text is as wide as its words), and the sibling gets what is left.

use pebbles_core::{AnyWidget, IntoWidget, children};
use pebbles_foundation::MainAxisSize;
use pebbles_testing::Harness;
use pebbles_widgets::*;

fn line() -> AnyWidget {
    let done = row(children![
        sized_box(spacer()).width(36.0).height(36.0),
        expanded(text("Send revised proposal to Quarrybank").size(14.0)).min_zero()
    ])
    .main_axis_size(MainAxisSize::Min);
    row(children![done, expanded(text("Quarrybank").size(14.0)).min_zero(), text("9:30").size(14.0)])
        .into_widget()
}

#[test]
fn a_flexible_text_in_a_content_sized_row_keeps_its_words() {
    let mut h = Harness::new().window(420.0, 100.0);
    h.mount(line);
    h.draw();
    let w = |t: &str| h.ui.render_tree().size_of(*h.find_all_text(t).first().unwrap()).width;
    let (title, time) = (w("Send revised proposal to Quarrybank"), w("9:30"));
    assert!(title > 200.0, "the title is as wide as its words: {title}");
    assert!(time > 20.0, "{time}");
}

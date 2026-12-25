//! A file explorer row with a name longer than the panel is cut with an ellipsis inside the row (VS Code), not painted past it.

use pebbles_core::{IntoWidget, create_signal};
use pebbles_testing::Harness;
use pebbles_widgets::*;

#[test]
fn a_long_row_label_ends_inside_the_panel() {
    let mut h = Harness::new().window(260.0, 200.0);
    h.mount(|| {
        let mut t = FileTree::new();
        t.insert(
            None,
            FsKind::File,
            "AccountsReceivableAgingReportByCustomerSegmentWithAVeryLongTail.view.gravel",
        );
        let ex = file_explorer(create_signal(t));
        container().width(260.0).height(200.0).child(ex.tree()).into_widget()
    });
    h.frames(3);
    let id = *h
        .find_all_text("AccountsReceivableAgingReportByCustomerSegmentWithAVeryLongTail.view.gravel")
        .first()
        .expect("the row label");
    let (o, s) = (h.ui.render_tree().absolute_offset(id), h.size_of(id));
    assert!(o.x + s.width <= 260.5, "the label ends inside the 260 px panel: x={} w={}", o.x, s.width);
}

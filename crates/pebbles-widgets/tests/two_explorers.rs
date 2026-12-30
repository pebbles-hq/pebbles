//! Two file trees in one component each keep their keys: Delete acts on the tree with the selection, whichever was made last.

use pebbles_core::{IntoWidget, children, create_signal};
use pebbles_testing::Harness;
use pebbles_widgets::*;

#[test]
fn delete_goes_to_the_tree_with_the_selection() {
    let mut h = Harness::new().window(300.0, 400.0);
    h.mount(|| {
        let tree = |name: &str| {
            let mut t = FileTree::new();
            t.insert(None, FsKind::File, name);
            container().width(280.0).height(180.0).child(file_explorer(create_signal(t)).tree())
        };
        column(children![tree("first.md"), tree("second.md")]).into_widget()
    });
    h.frames(3);
    for (gone, left) in [("first.md", Some("second.md")), ("second.md", None)] {
        let id = *h.find_all_text(gone).first().expect("the row");
        let (o, s) = (h.ui.render_tree().absolute_offset(id), h.size_of(id));
        h.click(pebbles_foundation::Offset::new(o.x + s.width / 2.0, o.y + s.height / 2.0));
        h.frames(2);
        h.press("Delete");
        h.frames(3);
        assert!(!h.find_text(gone), "{gone} is deleted");
        assert!(left.is_none_or(|l| h.find_text(l)), "the other tree is as it was");
    }
}

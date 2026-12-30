//! A tip the pointer brought goes at the next key: the person has moved on, and it covers what the keyboard moves through.

use pebbles_core::{IntoWidget, children};
use pebbles_foundation::Offset;
use pebbles_testing::Harness;
use pebbles_widgets::*;

fn at(h: &Harness, t: &str) -> Offset {
    let id = *h.find_all_text(t).first().expect("the button");
    let (o, s) = (h.ui.render_tree().absolute_offset(id), h.size_of(id));
    Offset::new(o.x + s.width / 2.0, o.y + s.height / 2.0)
}

#[test]
fn the_keyboard_takes_a_hovered_tip_away() {
    let mut h = Harness::new().window(600.0, 400.0);
    h.mount(|| {
        OverlayHost::wrap(column(children![
            gap_h(80.0),
            tooltip("About one", button("One")),
            gap_h(80.0),
            button("Two"),
            gap_h(80.0),
            button("Three"),
        ]))
        .into_widget()
    });
    h.frames(3);
    let one = at(&h, "One");
    h.hover(one);
    h.advance(1.0);
    h.frames(3);
    assert!(h.find_text("About one"), "the tip shows");
    // Still there while nothing happens.
    h.advance(1.0);
    assert!(h.find_text("About one"));
    h.press("ArrowDown");
    h.frames(3);
    assert!(!h.find_text("About one"), "a key takes it away");
    // A key while it waits to show keeps it from showing.
    h.hover(Offset::new(590.0, 390.0));
    h.hover(one);
    h.press("ArrowDown");
    h.advance(1.0);
    h.frames(3);
    assert!(!h.find_text("About one"));
}

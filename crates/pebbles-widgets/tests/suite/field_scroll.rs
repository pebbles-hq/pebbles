//! A one-line field whose value is longer than the field: nothing of it is drawn outside the field, and while it is typed in the text
//! scrolls so that the caret stays in view (Flutter, every browser).

use pebbles_core::{AnyWidget, IntoWidget};
use pebbles_foundation::{Alignment, Offset};
use pebbles_render::{RenderTextField, text_edit};
use pebbles_testing::Harness;
use pebbles_widgets::{align, container, text_field};

const LONG: &str = "postgresql://ana:another-long-one@127.0.0.1:6543/shop_mine?sslmode=disable";

fn field() -> AnyWidget {
    align(Alignment::TOP_LEFT, container().width(160.0).child(text_field().value(LONG))).into_widget()
}

fn harness() -> Harness {
    let mut h = Harness::new().window(400.0, 100.0);
    h.mount(field);
    h.settle();
    h.draw();
    h
}

/// The caret's place against the field's left edge, and the width of the field.
fn caret(h: &Harness) -> (f64, f64) {
    let id = h.find::<RenderTextField>().unwrap();
    let f = h.object::<RenderTextField>(id);
    (text_edit::caret_rect(f.field_id, f.focus).expect("published").x0, h.size_of(id).width)
}

#[test]
fn the_caret_of_a_long_value_stays_in_the_field() {
    let mut h = harness();
    let r = h.rect_of(h.find::<RenderTextField>().unwrap());
    h.click(Offset::new(r.x0 + 4.0, r.y0 + 8.0));
    h.settle();
    let (x, w) = caret(&h);
    assert!((0.0..=w).contains(&x), "at the press: {x} of {w}");
    h.press("End");
    h.settle();
    let (x, w) = caret(&h);
    assert!(x <= w && x > w - 4.0, "at the end: {x} of {w}");
    // A press lands on the letter that is drawn there, not on the one that was there before the text scrolled.
    h.click(Offset::new(r.x0 + 40.0, r.y0 + 8.0));
    h.settle();
    let f = h.object::<RenderTextField>(h.find::<RenderTextField>().unwrap()).focus;
    assert!(f > 30 && f < LONG.len(), "letter {f}");
    let (x, _) = caret(&h);
    assert!((x - 40.0).abs() < 8.0, "the caret is where it was pressed: {x}");
    h.press("Home");
    h.settle();
    assert_eq!(caret(&h).0, 0.0, "back at the start");
}

#[test]
fn a_short_value_never_scrolls() {
    let mut h = Harness::new().window(400.0, 100.0);
    h.mount(|| {
        align(Alignment::TOP_LEFT, container().width(160.0).child(text_field().value("abc"))).into_widget()
    });
    h.settle();
    let r = h.rect_of(h.find::<RenderTextField>().unwrap());
    h.click(Offset::new(r.x0 + 100.0, r.y0 + 8.0));
    h.press("End");
    h.settle();
    let (x, _) = caret(&h);
    assert!(x > 10.0 && x < 40.0, "{x}");
}

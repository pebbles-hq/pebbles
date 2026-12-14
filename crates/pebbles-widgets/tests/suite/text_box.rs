//! PB1: a paragraph's box is CSS `fit-content` (the widest line, or the available width once it
//! wrapped) and centred / right-aligned glyphs paint inside that box.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Alignment, TextAlign};
use pebbles_render::RenderParagraph;
use pebbles_testing::{Harness, scene_op_bounds};
use pebbles_widgets::{align, column, container, text};

#[test]
fn centred_text_in_a_column_paints_inside_its_own_box() {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        column(vec![text("Centred").align(TextAlign::Center).into_widget()]),
    ));
    let scene = h.draw();
    let id = h.find::<RenderParagraph>().expect("the paragraph");
    let rect = h.rect_of(id);
    assert!(rect.width() < 100.0, "the box hugs the text, not the 300 px window: {rect:?}");
    let glyphs: Vec<_> = scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "glyphs").collect();
    assert!(!glyphs.is_empty());
    for g in glyphs {
        assert!(
            g.rect.x0 >= rect.x0 - 0.01 && g.rect.x1 <= rect.x1 + 0.01,
            "glyph origins {:?} inside {rect:?}",
            g.rect
        );
    }
}

#[test]
fn wrapped_text_takes_the_available_width() {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(text("alpha beta gamma delta epsilon")),
    ));
    h.draw();
    let id = h.find::<RenderParagraph>().expect("the paragraph");
    let rect = h.rect_of(id);
    assert!(rect.height() > 20.0 && (rect.width() - 100.0).abs() < 0.01, "wrapped: {rect:?}");
}

#[test]
fn fit_content_text_in_an_rtl_column_starts_at_the_right() {
    use pebbles_foundation::{CrossAxisAlignment, TextDirection};
    pebbles_widgets::set_text_direction(TextDirection::Rtl);
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(column(vec![text("Start").into_widget()]).cross_axis_alignment(CrossAxisAlignment::Start));
    h.draw();
    let id = h.find::<RenderParagraph>().expect("the paragraph");
    let rect = h.rect_of(id);
    pebbles_widgets::set_text_direction(TextDirection::Ltr);
    assert!((rect.x1 - 300.0).abs() < 0.01, "RTL Start is the right edge: {rect:?}");
}

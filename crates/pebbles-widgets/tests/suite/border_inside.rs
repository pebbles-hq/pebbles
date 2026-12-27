//! PB2: a border paints inside the box and takes layout space (CSS border-box, Flutter's
//! `Container._paddingIncludingDecoration`); a focus ring never moves content; a caret click
//! lands on the clicked character.

use pebbles_core::{IntoWidget, KeyInput};
use pebbles_foundation::{Alignment, EdgeInsets, Offset, Rect, TextAlign, palette};
use pebbles_render::{Border, BorderRadius, BorderSide, BorderStyle, BoxDecoration, RenderDecoratedBox};
use pebbles_testing::{Harness, scene_op_bounds};
use pebbles_widgets::{ButtonVariant, align, button, container, text_field};

/// An `outer` box of 120 x 48 at the top-left, its child a childless decorated box that fills what it is given.
fn boxed(padding: Option<EdgeInsets>, border_w: f64, radius: f64) -> (Harness, pebbles_render::Scene) {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, {
        let mut c = container()
            .width(120.0)
            .height(48.0)
            .decoration(
                BoxDecoration::new()
                    .radius(BorderRadius::all(radius))
                    .border(Border::new(palette::RED, border_w)),
            )
            .child(container().decoration(BoxDecoration::new().color(palette::BLUE)));
        if let Some(p) = padding {
            c = c.padding(p);
        }
        c
    }));
    let scene = h.draw();
    (h, scene)
}

fn child_rect(h: &Harness) -> Rect {
    let ids = h.find_all::<RenderDecoratedBox>();
    assert_eq!(ids.len(), 2, "outer and inner box");
    h.rect_of(ids[1])
}

#[test]
fn border_takes_space_inside_the_box() {
    let (h, _) = boxed(None, 4.0, 0.0);
    assert_eq!(
        child_rect(&h),
        Rect::new(4.0, 4.0, 116.0, 44.0),
        "a 4 px border on 120 x 48 leaves 112 x 40 at (4, 4)"
    );
}

#[test]
fn padding_and_border_add_up() {
    let (h, _) = boxed(Some(EdgeInsets::all(8.0)), 2.0, 0.0);
    let r = child_rect(&h);
    assert_eq!((r.x0, r.y0), (10.0, 10.0));
}

#[test]
fn every_stroke_stays_inside_the_box() {
    for (w, radius) in [(1.0, 0.0), (4.0, 0.0), (2.0, 8.0), (4.0, 3.0)] {
        let (_, scene) = boxed(None, w, radius);
        let strokes: Vec<_> = scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "stroke").collect();
        assert!(!strokes.is_empty(), "the border strokes");
        for s in strokes {
            let b = Rect::new(0.0, 0.0, 120.0, 48.0);
            assert!(
                s.rect.x0 >= b.x0 - 1e-6
                    && s.rect.y0 >= b.y0 - 1e-6
                    && s.rect.x1 <= b.x1 + 1e-6
                    && s.rect.y1 <= b.y1 + 1e-6,
                "w {w} r {radius}: {:?}",
                s.rect
            );
        }
    }
}

#[test]
fn focusing_a_button_leaves_its_label_where_it_was() {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, button("Go").variant(ButtonVariant::Outline)));
    h.draw();
    let label = |h: &Harness| h.rect_of(h.find_all_text("Go")[0]);
    let before = label(&h);
    h.press_tab();
    h.draw();
    assert_eq!(label(&h), before, "the focus ring is a foreground ring");
    let scene = h.draw();
    assert!(scene_op_bounds(&scene).iter().any(|o| o.kind == "stroke"), "and it is drawn");
}

#[test]
fn a_caret_click_lands_on_the_clicked_character() {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, text_field().value("mm").width(200.0).into_widget()));
    let scene = h.draw();
    let g = scene_op_bounds(&scene).into_iter().find(|o| o.kind == "glyphs").expect("the value's glyphs");
    let adv = g.rect.width(); // origin of the second `m` minus the first
    // Just left of the middle of the second character: the caret goes between the two.
    h.click(Offset::new(g.rect.x0 + 1.5 * adv - 0.5, 18.0));
    h.draw();
    h.key(KeyInput::Insert("X".to_string()));
    h.draw();
    let value = h.semantics_tree().into_iter().find_map(|n| n.props.value);
    assert_eq!(value.as_deref(), Some("mXm"), "the click landed after the first character");
}

/// `text_align` (Flutter's `textAlign`): the text stands in the middle or at the end, and a press still finds its letter.
#[test]
fn a_fields_text_stands_where_text_align_says() {
    for (to, bare) in [
        (TextAlign::Start, false),
        (TextAlign::Center, false),
        (TextAlign::End, false),
        (TextAlign::Center, true),
        (TextAlign::Right, true),
    ] {
        let mut h = Harness::new().window(300.0, 200.0);
        let field = text_field().value("mm").text_align(to).bare(bare).width(200.0);
        h.mount_widget(align(Alignment::TOP_LEFT, field.into_widget()));
        let scene = h.draw();
        let g = scene_op_bounds(&scene).into_iter().find(|o| o.kind == "glyphs").expect("the value's glyphs");
        let adv = g.rect.width();
        let (from, end) = (g.rect.x0, g.rect.x0 + 2.0 * adv);
        let room = if bare { 0.0 } else { 11.0 };
        match to {
            TextAlign::Start => assert!((from - room).abs() < 1.5, "{to:?} {bare}: {from}"),
            TextAlign::Center => {
                assert!(((from + end) / 2.0 - 100.0).abs() < 1.5, "{to:?} {bare}: {from}..{end}")
            }
            _ => assert!((end - (200.0 - room)).abs() < 2.5, "{to:?} {bare}: {end}"),
        }
        h.click(Offset::new(from + 1.5 * adv - 0.5, if bare { 8.0 } else { 18.0 }));
        h.draw();
        h.key(KeyInput::Insert("X".to_string()));
        h.draw();
        let value = h.semantics_tree().into_iter().find_map(|n| n.props.value);
        assert_eq!(
            value.as_deref(),
            Some("mXm"),
            "{to:?} {bare}: the click landed after the first character"
        );
        // Right of the text is still the field: the caret goes to the end.
        h.click(Offset::new(196.0, if bare { 8.0 } else { 18.0 }));
        h.key(KeyInput::Insert("Y".to_string()));
        h.draw();
        let value = h.semantics_tree().into_iter().find_map(|n| n.props.value);
        assert_eq!(value.as_deref(), Some("mXmY"), "{to:?} {bare}");
    }
}

/// A dashed or dotted border stays inside the box and takes the room a solid one takes.
#[test]
fn a_dashed_border_stays_inside_and_moves_nothing() {
    for style in [BorderStyle::Dashed, BorderStyle::Dotted] {
        for (w, radius) in [(1.0, 0.0), (4.0, 0.0), (2.0, 8.0), (6.0, 12.0)] {
            let mut h = Harness::new().window(300.0, 200.0);
            h.mount_widget(align(
                Alignment::TOP_LEFT,
                container()
                    .width(120.0)
                    .height(48.0)
                    .decoration(
                        BoxDecoration::new()
                            .radius(BorderRadius::all(radius))
                            .border(Border::all(BorderSide::new(palette::RED, w).style(style))),
                    )
                    .child(container().decoration(BoxDecoration::new().color(palette::BLUE))),
            ));
            let scene = h.draw();
            assert_eq!(child_rect(&h), Rect::new(w, w, 120.0 - w, 48.0 - w), "{style:?} {w}");
            let strokes: Vec<_> =
                scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "stroke").collect();
            // Straight sides are drawn one by one, a round border in one go.
            assert_eq!(strokes.len(), if radius == 0.0 { 4 } else { 1 }, "{style:?} {w} r {radius}");
            // A side ends in a butt cap at the box's edge, half a width before these bounds.
            let o = if radius == 0.0 { w / 2.0 } else { 0.0 } + 0.02;
            for s in strokes {
                let r = s.rect;
                assert!(
                    r.x0 >= -o && r.y0 >= -o && r.x1 <= 120.0 + o && r.y1 <= 48.0 + o,
                    "{style:?} {w} r {radius}: {r:?}"
                );
            }
        }
    }
}

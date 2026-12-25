//! PB2 (every focus ring is a foreground ring), PB4 (opacity never clips ink), PB6 (baseline row
//! height), PB7 (flex shrink), PB8 (wrap epsilon). Boxes and ink are asserted without the GPU.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Alignment, CrossAxisAlignment, Offset, Rect, palette};
use pebbles_render::{BoxDecoration, BoxShadow, IconKind, RenderDecoratedBox, RenderFlex, RenderParagraph};
use pebbles_testing::{Harness, scene_op_bounds};
use pebbles_widgets::{
    GestureDetector, align, checkbox, chip, column, container, draggable, expanded, fab, opacity, pressable,
    radio, row, semantics, shrinkable, text, tooltip, wrap,
};

fn red() -> pebbles_foundation::Color {
    palette::RED
}

fn boxes(h: &Harness) -> Vec<Rect> {
    // The union of every box (a foreground ring may add a wrapper box of the same size) plus each text.
    let union =
        h.find_all::<RenderDecoratedBox>().into_iter().map(|id| h.rect_of(id)).reduce(|a, b| a.union(b));
    let mut v: Vec<Rect> = union.into_iter().collect();
    v.extend(h.find_all::<RenderParagraph>().into_iter().map(|id| h.rect_of(id)));
    v
}

#[test]
fn focusing_never_moves_toggles_chips_fabs_or_pressables() {
    let cases: Vec<(&str, pebbles_core::AnyWidget)> = vec![
        ("checkbox", checkbox(false).into_widget()),
        ("radio", radio(true).into_widget()),
        ("chip", chip("Tag").on_pressed(|| {}).into_widget()),
        ("fab", fab(IconKind::Check).on_pressed(|| {}).into_widget()),
        ("pressable", pressable(text("Press me")).on_tap(|| {}).into_widget()),
    ];
    for (name, w) in cases {
        let mut h = Harness::new().window(300.0, 200.0);
        h.mount_widget(align(Alignment::TOP_LEFT, w));
        h.draw();
        let before = boxes(&h);
        h.press_tab();
        h.draw();
        let scene = h.draw();
        assert_eq!(boxes(&h), before, "{name}: focus moved a box");
        let strokes = scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "stroke").count();
        assert!(strokes > 0, "{name}: the ring is drawn");
    }
}

#[test]
fn opacity_layer_covers_the_shadow_it_fades() {
    let mut h = Harness::new().window(300.0, 200.0);
    let sh = BoxShadow::css(red(), Offset::new(0.0, 4.0), 10.0, 0.0);
    h.mount_widget(align(
        Alignment::CENTER,
        opacity(
            0.5,
            container().width(100.0).height(50.0).decoration(BoxDecoration::new().color(red()).shadow(sh)),
        ),
    ));
    let scene = h.draw();
    let id = h.find_all::<RenderDecoratedBox>()[0];
    let b = h.rect_of(id);
    let layer =
        scene_op_bounds(&scene).into_iter().find(|o| o.kind == "layer").expect("the opacity layer").rect;
    // sigma 5: the ink reaches 15 px past the box, moved down by the offset.
    let reach = Rect::new(b.x0 - 15.0, b.y0 + 4.0 - 15.0, b.x1 + 15.0, b.y1 + 4.0 + 15.0);
    assert!(
        layer.x0 <= reach.x0 && layer.y0 <= reach.y0 && layer.x1 >= reach.x1 && layer.y1 >= reach.y1,
        "layer {layer:?} must cover the shadow reach {reach:?}"
    );
}

#[test]
fn baseline_row_is_tall_enough_for_both_texts() {
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        row(vec![text("Big").size(32.0).into_widget(), text("small").size(12.0).into_widget()])
            .cross_axis_alignment(CrossAxisAlignment::Baseline),
    ));
    let scene = h.draw();
    let flex = h.rect_of(h.find::<RenderFlex>().unwrap());
    for id in h.find_all::<RenderParagraph>() {
        assert!(h.rect_of(id).y1 <= flex.y1 + 0.01, "{:?} hangs out of the row {flex:?}", h.rect_of(id));
    }
    let ys: Vec<f64> =
        scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "glyphs").map(|o| o.rect.y0).collect();
    assert_eq!(ys.len(), 2);
    assert!((ys[0] - ys[1]).abs() < 0.01, "one shared baseline: {ys:?}");
}

/// Glyph tops of a baseline row holding a 32 px and a 12 px text, each wrapped by `wrap`.
fn baseline_tops(wrap: impl Fn(pebbles_widgets::Text) -> pebbles_core::AnyWidget) -> Vec<f64> {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        row(vec![wrap(text("Big").size(32.0)), wrap(text("small").size(12.0))])
            .cross_axis_alignment(CrossAxisAlignment::Baseline),
    ));
    let scene = h.draw();
    scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "glyphs").map(|o| o.rect.y0).collect()
}

type Wrap = Box<dyn Fn(pebbles_widgets::Text) -> pebbles_core::AnyWidget>;

#[test]
fn baseline_passes_through_gesture_drag_tooltip_semantics_and_opacity() {
    let cases: Vec<(&str, Wrap)> = vec![
        ("gesture", Box::new(|t| GestureDetector::new(t).into_widget())),
        ("draggable", Box::new(|t| draggable(1u8, t).into_widget())),
        ("tooltip", Box::new(|t| tooltip("tip", t).into_widget())),
        ("semantics", Box::new(|t| semantics(pebbles_render::SemanticsRole::Group, "g", t).into_widget())),
        ("opacity", Box::new(|t| opacity(0.9, t).into_widget())),
        // A flex reports its children's baseline (a row's highest, a column's first), as Flutter's RenderFlex and CSS do.
        ("nested row", Box::new(|t| row(vec![t.into_widget()]).into_widget())),
        (
            "nested column",
            Box::new(|t| column(vec![t.into_widget(), container().height(6.0).into_widget()]).into_widget()),
        ),
    ];
    for (name, wrap) in cases {
        let ys = baseline_tops(wrap);
        assert_eq!(ys.len(), 2, "{name}");
        assert!((ys[0] - ys[1]).abs() < 0.01, "{name}: one shared baseline: {ys:?}");
    }
}

fn widths(h: &Harness) -> Vec<f64> {
    h.find_all::<RenderDecoratedBox>().into_iter().map(|id| h.rect_of(id).width()).collect()
}

fn bar(w: f64) -> pebbles_widgets::Container {
    container().width(w).height(10.0).decoration(BoxDecoration::new().color(red()))
}

#[test]
fn shrink_is_proportional_to_the_natural_size() {
    let mut h = Harness::new().window(400.0, 100.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container()
            .width(300.0)
            .child(row(vec![shrinkable(bar(600.0)).into_widget(), shrinkable(bar(300.0)).into_widget()])),
    ));
    h.draw();
    let w = widths(&h);
    assert!(
        (w[0] - 200.0).abs() < 0.01 && (w[1] - 100.0).abs() < 0.01,
        "600/300 in 300 -> 200/100, got {w:?}"
    );
}

#[test]
fn flex_zero_is_inflexible_and_fractions_are_ratios() {
    let mut h = Harness::new().window(400.0, 100.0);
    let run = |h: &mut Harness, a: f64, b: f64| {
        h.mount_widget(align(
            Alignment::TOP_LEFT,
            container().width(300.0).child(row(vec![
                expanded(bar(100.0)).flex(a).into_widget(),
                expanded(bar(10.0)).flex(b).into_widget(),
            ])),
        ));
        h.draw();
        widths(h)
    };
    let w = run(&mut h, 0.0, 1.0);
    assert!((w[0] - 100.0).abs() < 0.01 && (w[1] - 200.0).abs() < 0.01, "flex 0 keeps 100, got {w:?}");
    let w = run(&mut h, 0.5, 1.0);
    assert!((w[0] - 100.0).abs() < 0.01 && (w[1] - 200.0).abs() < 0.01, "0.5:1 -> 1:2, got {w:?}");
}

#[test]
fn without_a_shrink_factor_the_row_overflows_as_before() {
    let mut h = Harness::new().window(400.0, 100.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(300.0).child(row(vec![bar(600.0).into_widget(), bar(300.0).into_widget()])),
    ));
    h.draw();
    assert_eq!(widths(&h), vec![600.0, 300.0]);
}

#[test]
fn long_text_wraps_in_what_the_button_leaves() {
    let mut h = Harness::new().window(400.0, 200.0);
    let long = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron";
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container()
            .width(360.0)
            .child(row(vec![shrinkable(text(long)).into_widget(), bar(63.0).into_widget()]).spacing(8.0)),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    assert!(t.width() <= 360.0 - 63.0 - 8.0 + 0.01, "the text wraps in 289: {t:?}");
    assert!(t.height() > 30.0, "and it took more than one line: {t:?}");
}

#[test]
fn wrap_keeps_an_exact_fit_on_one_line() {
    let mut h = Harness::new().window(300.0, 100.0);
    // Three 33.3334 boxes sum to 100.0002: an exact fit within float noise stays on one line.
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(
            wrap(vec![bar(33.3334).into_widget(), bar(33.3334).into_widget(), bar(33.3334).into_widget()])
                .spacing(0.0),
        ),
    ));
    h.draw();
    let ys: Vec<f64> = h.find_all::<RenderDecoratedBox>().into_iter().map(|id| h.rect_of(id).y0).collect();
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 0.01), "one run: {ys:?}");
}

#[test]
fn a_shrinkable_text_never_goes_below_its_longest_word() {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(
            row(vec![shrinkable(text("overview of everything")).into_widget(), bar(80.0).into_widget()])
                .spacing(8.0),
        ),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    let word = {
        let mut h2 = Harness::new().window(400.0, 50.0);
        h2.mount_widget(align(Alignment::TOP_LEFT, text("everything")));
        h2.draw();
        h2.rect_of(h2.find::<RenderParagraph>().unwrap()).width()
    };
    assert!(t.width() >= word - 0.01, "the column keeps room for 'everything' ({word}), got {t:?}");
    assert!(t.height() > 30.0, "and the other words wrap instead: {t:?}");
}

#[test]
fn a_shrinkable_ellipsis_text_still_truncates_to_what_is_left() {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(
            row(vec![
                shrinkable(text("extraordinarily long single label").max_lines(1).ellipsis()).into_widget(),
                bar(80.0).into_widget(),
            ])
            .spacing(8.0),
        ),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    assert!(t.width() <= 100.0 - 80.0 - 8.0 + 0.01, "ellipsis text takes only the 12 px left: {t:?}");
}

#[test]
fn an_expanded_text_keeps_its_longest_word_and_the_shrinkable_gives_way() {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(120.0).child(
            row(vec![shrinkable(bar(100.0)).into_widget(), expanded(text("Quarrybank")).into_widget()])
                .spacing(0.0),
        ),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    assert!(t.width() > 40.0 && t.height() < 25.0, "'Quarrybank' stays whole on one line: {t:?}");
    let w = widths(&h);
    assert!(
        w[0] < 100.0 && (w[0] + t.width() - 120.0).abs() < 0.5,
        "the bar shrank to make room: {w:?} {t:?}"
    );
}

#[test]
fn a_shrinkable_wrap_keeps_room_for_its_widest_item() {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(
            row(vec![
                shrinkable(wrap(vec![text("In stock").into_widget()])).into_widget(),
                bar(90.0).into_widget(),
            ])
            .spacing(0.0),
        ),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    assert!(t.width() > 20.0, "the widest word 'stock' keeps its width: {t:?}");
}

#[test]
fn ellipsis_text_inside_a_shrinkable_container_keeps_its_line() {
    let mut h = Harness::new().window(400.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        container().width(100.0).child(
            row(vec![
                shrinkable(wrap(vec![text("In stock").max_lines(1).ellipsis().into_widget()])).into_widget(),
                bar(90.0).into_widget(),
            ])
            .spacing(0.0),
        ),
    ));
    h.draw();
    let t = h.rect_of(h.find::<RenderParagraph>().unwrap());
    assert!(t.width() > 40.0 && t.height() < 25.0, "a container floors at the nowrap line: {t:?}");
}

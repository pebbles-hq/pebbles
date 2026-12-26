//! `LayoutCx::child_max_content` is CSS max-content (Flutter's `getMaxIntrinsicWidth`): how wide a child is when nothing makes it
//! smaller, and how tall it really is at a width. The ordinary `child_intrinsic` of a text is its widest word.

use std::cell::RefCell;

use pebbles_core::widget::{AnyWidget, RenderWidget};
use pebbles_core::{IntoWidget, children};
use pebbles_foundation::{Axis, Size};
use pebbles_render::{BoxConstraints, LayoutCx, PaintCx, RenderObject};
use pebbles_testing::Harness;
use pebbles_widgets::*;

thread_local! {
    /// (max-content width, ordinary intrinsic width, height at `AT`)
    static SEEN: RefCell<(Option<f64>, Option<f64>, Option<f64>)> = const { RefCell::new((None, None, None)) };
}
const AT: f64 = 100.0;

/// Measures its child and lays it out at `AT`.
#[derive(Clone)]
struct Probe(Vec<AnyWidget>);

pebbles_core::render_widget!(Probe);

impl RenderWidget for Probe {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderProbe)
    }
    fn update_render_object(&self, _: &mut dyn RenderObject) {}
    fn take_children(&mut self) -> Vec<AnyWidget> {
        std::mem::take(&mut self.0)
    }
}

struct RenderProbe;

impl RenderObject for RenderProbe {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, c: BoxConstraints) -> Size {
        let k = cx.children()[0];
        let seen = (
            cx.child_max_content(k, Axis::Horizontal, f64::INFINITY),
            cx.child_intrinsic(k, Axis::Horizontal, f64::INFINITY),
            cx.child_max_content(k, Axis::Vertical, AT),
        );
        SEEN.with(|s| *s.borrow_mut() = seen);
        cx.layout_child(
            k,
            BoxConstraints { min_width: AT, max_width: AT, min_height: 0.0, max_height: f64::INFINITY },
        );
        c.biggest()
    }
    fn paint(&self, _: &mut PaintCx<'_>, _: pebbles_foundation::Offset) {}
    fn debug_name(&self) -> &'static str {
        "RenderProbe"
    }
}

fn measured(mount: fn() -> AnyWidget) -> (Option<f64>, Option<f64>, Option<f64>) {
    let mut h = Harness::new().window(600.0, 400.0);
    h.mount(mount);
    h.draw();
    SEEN.with(|s| *s.borrow())
}

#[test]
fn a_texts_max_content_is_its_whole_line() {
    let (one, ..) = measured(|| Probe(vec![text("Beta").into_widget()]).into_widget());
    let (max, plain, _) = measured(|| Probe(vec![text("Beta item").into_widget()]).into_widget());
    assert!(
        (plain.unwrap() - one.unwrap()).abs() < 0.5,
        "the ordinary one is the widest word: {plain:?} {one:?}"
    );
    assert!(max.unwrap() > one.unwrap() + 15.0, "the whole line: {max:?} {one:?}");
}

#[test]
fn a_texts_max_content_height_counts_its_max_lines() {
    let (_, _, line) = measured(|| Probe(vec![text("one").into_widget()]).into_widget());
    let (_, _, all) = measured(|| {
        Probe(vec![
            text("The quick brown fox jumps over the lazy dog while the busy cat watches").into_widget(),
        ])
        .into_widget()
    });
    let (_, _, two) = measured(|| {
        Probe(vec![
            text("The quick brown fox jumps over the lazy dog while the busy cat watches")
                .max_lines(2)
                .into_widget(),
        ])
        .into_widget()
    });
    assert!(all.unwrap() > line.unwrap() * 3.0, "{all:?} {line:?}");
    assert!((two.unwrap() - line.unwrap() * 2.0).abs() < 1.0, "{two:?} {line:?}");
}

#[test]
fn a_wraps_max_content_is_one_line_and_its_height_counts_the_runs() {
    let (max, plain, tall) = measured(|| {
        let b = || sized_box(gap_h(0.0)).width(40.0).height(20.0);
        Probe(vec![wrap(children![b(), b(), b()]).spacing(10.0).run_spacing(4.0).into_widget()]).into_widget()
    });
    assert_eq!((max, plain), (Some(140.0), None));
    // 40 + 10 + 40 fit in 100, the third box starts a second run.
    assert_eq!(tall, Some(44.0));
}

#[test]
fn a_row_sums_its_childrens_max_content() {
    let (a, ..) = measured(|| Probe(vec![text("Beta item").into_widget()]).into_widget());
    let (row_w, ..) = measured(|| {
        Probe(vec![row(children![text("Beta item"), sized_box(gap_h(0.0)).width(30.0)]).into_widget()])
            .into_widget()
    });
    assert!((row_w.unwrap() - a.unwrap() - 30.0).abs() < 0.5, "{row_w:?} {a:?}");
}

/// A text laid out at exactly its max-content width stays on its lines: no rounding hair makes it wrap.
#[test]
fn a_text_at_its_own_max_content_width_does_not_wrap() {
    for size in [11.0, 12.0, 13.0, 14.0, 15.5, 16.0, 20.0, 28.0] {
        for spacing in [0.0, 0.3, 1.2] {
            for t in [
                "Reference",
                "req_01HZX4K7 8QWE",
                "Something went wrong on our side",
                "The quick brown fox, jumps over: the lazy dog",
            ] {
                let mut h = Harness::new().window(900.0, 400.0);
                CASE.with(|c| c.set((t, size, spacing)));
                h.mount(|| {
                    let (t, size, spacing) = CASE.with(|c| c.get());
                    AtOwn(vec![text(t).size(size).letter_spacing(spacing).into_widget()]).into_widget()
                });
                h.draw();
                let (_, one, own) = SEEN.with(|s| *s.borrow());
                assert_eq!(one, own, "{t:?} at {size} px, spacing {spacing}: one line and at its own width");
            }
        }
    }
}

thread_local! {
    static CASE: std::cell::Cell<(&'static str, f32, f32)> = const { std::cell::Cell::new(("", 0.0, 0.0)) };
}

/// Seen: (width, height unwrapped, height at the width).
#[derive(Clone)]
struct AtOwn(Vec<AnyWidget>);

pebbles_core::render_widget!(AtOwn);

impl RenderWidget for AtOwn {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderAtOwn)
    }
    fn update_render_object(&self, _: &mut dyn RenderObject) {}
    fn take_children(&mut self) -> Vec<AnyWidget> {
        std::mem::take(&mut self.0)
    }
}

struct RenderAtOwn;

impl RenderObject for RenderAtOwn {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, c: BoxConstraints) -> Size {
        let k = cx.children()[0];
        let w = cx.child_max_content(k, Axis::Horizontal, f64::INFINITY).unwrap();
        let one = cx.child_max_content(k, Axis::Vertical, f64::INFINITY);
        let laid = cx.layout_child(
            k,
            BoxConstraints { min_width: w, max_width: w, min_height: 0.0, max_height: f64::INFINITY },
        );
        SEEN.with(|s| *s.borrow_mut() = (Some(w), one, Some(laid.height)));
        c.biggest()
    }
    fn paint(&self, _: &mut PaintCx<'_>, _: pebbles_foundation::Offset) {}
    fn debug_name(&self) -> &'static str {
        "RenderAtOwn"
    }
}

/// A box with a maximum width wraps its text there, so that is the width its height is asked at.
#[test]
fn the_height_of_a_capped_box_is_measured_at_its_cap() {
    let (.., at) = measured(|| {
        Probe(vec![text("The quick brown fox jumps over the lazy dog").into_widget()]).into_widget()
    });
    let (.., capped) = measured(|| {
        let b =
            BoxConstraints { min_width: 0.0, max_width: 50.0, min_height: 0.0, max_height: f64::INFINITY };
        Probe(vec![constrained_box(b, text("The quick brown fox jumps over the lazy dog")).into_widget()])
            .into_widget()
    });
    assert!(
        capped.unwrap() > at.unwrap() * 1.4,
        "at 50 px it takes more lines than at 100: {capped:?} {at:?}"
    );
}

/// A box that keeps a ratio is as tall as its width makes it, whatever its child says.
#[test]
fn a_ratio_box_is_measured_by_its_ratio() {
    let (.., tall) = measured(|| {
        Probe(vec![aspect_ratio(2.0, sized_box(gap_h(0.0)).height(3.0)).into_widget()]).into_widget()
    });
    assert_eq!(tall, Some(AT / 2.0));
}

/// Flutter's `SingleChildScrollView` answers with its child's size; along its own axis the child has all the room, so a sideways list is
/// one line tall however narrow it is.
#[test]
fn a_scroll_view_is_as_large_as_its_content() {
    let (whole, _, _) = measured(|| Probe(vec![text("One label").into_widget()]).into_widget());
    let tall = measured(|| Probe(vec![text("One").into_widget()]).into_widget()).2.unwrap();
    let (w, _, h) = measured(|| {
        Probe(vec![
            SingleChildScrollView::horizontal(
                row(children![text("One label"), text("Another label")])
                    .main_axis_size(pebbles_foundation::MainAxisSize::Min),
            )
            .into_widget(),
        ])
        .into_widget()
    });
    assert!(w.unwrap() > whole.unwrap() * 1.8, "the width is the content's: {w:?}");
    assert!((h.unwrap() - tall).abs() < 0.5, "one line tall: {h:?}, a line is {tall}");
    let (_, _, up) = measured(|| {
        Probe(vec![
            SingleChildScrollView::vertical(column(children![text("One"), text("Two")])).into_widget(),
        ])
        .into_widget()
    });
    assert!((up.unwrap() - 2.0 * tall).abs() < 1.0, "a vertical one is as tall as its content: {up:?}");
}

/// An empty box is as small as its limits let it: a gap between two labels doesn't leave the row without a height.
#[test]
fn an_empty_box_between_two_labels_is_0_tall() {
    let (one, _, tall) = measured(|| Probe(vec![text("One").into_widget()]).into_widget());
    let (w, _, h) = measured(|| {
        Probe(vec![
            row(children![text("One"), SizedBox::new(Some(8.0), None, None), text("One")])
                .main_axis_size(pebbles_foundation::MainAxisSize::Min)
                .into_widget(),
        ])
        .into_widget()
    });
    assert!((w.unwrap() - 2.0 * one.unwrap() - 8.0).abs() < 0.5, "{w:?}");
    assert!((h.unwrap() - tall.unwrap()).abs() < 0.5, "{h:?}");
}

/// A box wider than the room there is gets the room, so its text is measured at that width: 100, not the 400 it asks for.
#[test]
fn a_box_wider_than_its_room_is_measured_at_the_room() {
    const LONG: &str = "Several words that need a few lines at one hundred pixels";
    let (_, _, plain) = measured(|| Probe(vec![text(LONG).into_widget()]).into_widget());
    let (_, _, boxed) = measured(|| {
        Probe(vec![SizedBox::new(Some(400.0), None, Some(text(LONG).into_widget())).into_widget()])
            .into_widget()
    });
    assert!((plain.unwrap() - boxed.unwrap()).abs() < 0.5, "{plain:?} {boxed:?}");
}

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
    static SEEN: RefCell<(Option<f64>, Option<f64>, Option<f64>)> = RefCell::new((None, None, None));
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

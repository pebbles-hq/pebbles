//! `CompositedTransformTarget` / `CompositedTransformFollower`: the follower stands beside its target in the same frame, is hit there, goes
//! with a scroll and a zoom, and (`keep_inside`) turns to the other side at an edge.

use std::cell::Cell;
use std::rc::Rc;

use pebbles_core::widget::AnyWidget;
use pebbles_core::{IntoWidget, Signal, Ui, action, component, create_signal};
use pebbles_foundation::{Alignment, Offset, Rect, Size, palette};
use pebbles_render::{Affine, LayerLink, RenderLinkFollower, RenderLinkTarget, TextEnv};
use pebbles_widgets::{
    CompositedTransformFollower, Positioned, SingleChildScrollView, SizedBox, View, column,
    composited_transform_follower, composited_transform_target, gesture_detector, stack, transform,
};

const WINDOW: Size = Size::new(400.0, 300.0);

fn sized(w: f64, h: f64) -> SizedBox {
    SizedBox::new(Some(w), Some(h), None)
}

/// A 60 x 20 target at `at`, on a page scaled by `zoom` about its corner, under a layer with `follower`.
fn page(link: &LayerLink, at: (f64, f64), zoom: f64, follower: CompositedTransformFollower) -> AnyWidget {
    let target = Positioned::new(composited_transform_target(link, sized(60.0, 20.0))).left(at.0).top(at.1);
    let page =
        transform(Affine::scale(zoom), stack(vec![target.into_widget()])).alignment(Alignment::TOP_LEFT);
    let layer = Positioned::fill(stack(vec![follower.into_widget()]));
    stack(vec![Positioned::fill(page).into_widget(), layer.into_widget()]).into_widget()
}

fn below(link: &LayerLink, child: impl IntoWidget) -> CompositedTransformFollower {
    composited_transform_follower(link, child)
        .target_anchor(Alignment::BOTTOM_LEFT)
        .follower_anchor(Alignment::TOP_LEFT)
        .offset(Offset::new(0.0, 4.0))
}

fn mounted(root: AnyWidget) -> (Ui, TextEnv) {
    let (mut ui, mut text) = (Ui::new(), TextEnv::new());
    ui.mount_root(View::new(palette::WHITE, root).into_widget());
    ui.layout(&mut text, WINDOW);
    (ui, text)
}

fn follower_at(ui: &Ui) -> Rect {
    let tree = ui.render_tree();
    let id = tree.find::<RenderLinkFollower>().expect("a follower");
    let r = tree.absolute_rect(id);
    // Read together with others, a node is where it is by itself.
    let mut frames = pebbles_render::Frames::default();
    for n in [tree.find::<RenderLinkTarget>(), Some(id), Some(id)].into_iter().flatten() {
        let (a, b) = (tree.absolute_rect(n), tree.absolute_rect_with(n, &mut frames));
        assert!(
            [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].iter().all(|d| d.abs() < 1e-6),
            "{a:?} {b:?}"
        );
    }
    Rect::new(r.x0.round(), r.y0.round(), r.x1.round(), r.y1.round())
}

#[test]
fn a_follower_stands_beside_its_target_in_the_first_frame_scaled_with_it_and_is_hit_there() {
    let (link, taps) = (LayerLink::new(), Rc::new(Cell::new(0)));
    let t = taps.clone();
    let menu = gesture_detector(sized(80.0, 40.0)).on_tap(action(move || t.set(t.get() + 1)));
    let (mut ui, _) = mounted(page(&link, (50.0, 30.0), 2.0, below(&link, menu)));
    // The target is drawn at 100, 60 to 220, 100; 4 of its pixels lower begins the menu, twice its size.
    assert_eq!(follower_at(&ui), Rect::new(100.0, 108.0, 260.0, 188.0));
    ui.dispatch_tap(Offset::new(10.0, 10.0));
    assert_eq!(taps.get(), 0, "nothing is left where the layout put it");
    assert!(ui.dispatch_tap(Offset::new(250.0, 180.0)));
    assert_eq!(taps.get(), 1);
}

#[test]
fn both_anchors_and_the_offset_say_where() {
    let at = |to, from, by| {
        let link = LayerLink::new();
        let f = composited_transform_follower(&link, sized(80.0, 40.0));
        let f = f.target_anchor(to).follower_anchor(from).offset(by);
        follower_at(&mounted(page(&link, (100.0, 100.0), 1.0, f)).0).origin()
    };
    assert_eq!(at(Alignment::TOP_LEFT, Alignment::TOP_LEFT, Offset::ZERO), (100.0, 100.0).into());
    assert_eq!(at(Alignment::BOTTOM_RIGHT, Alignment::TOP_RIGHT, Offset::ZERO), (80.0, 120.0).into());
    assert_eq!(at(Alignment::CENTER, Alignment::CENTER, Offset::new(5.0, -5.0)), (95.0, 85.0).into());
}

#[test]
fn it_goes_with_a_scroll() {
    let link = LayerLink::new();
    let list = column(vec![
        sized(100.0, 200.0).into_widget(),
        composited_transform_target(&link, sized(60.0, 20.0)).into_widget(),
        sized(100.0, 900.0).into_widget(),
    ]);
    let layer = Positioned::fill(stack(vec![below(&link, sized(80.0, 40.0)).into_widget()]));
    let root = stack(vec![
        Positioned::fill(SingleChildScrollView::vertical(list)).into_widget(),
        layer.into_widget(),
    ]);
    let (mut ui, mut text) = mounted(root.into_widget());
    assert_eq!(follower_at(&ui).y0, 224.0);
    // A scroll moves the content without a layout of it; the follower is there in every frame of it.
    let moved = ui.dispatch_scroll(Offset::new(50.0, 250.0), 150.0)
        || ui.dispatch_scroll(Offset::new(50.0, 250.0), -150.0);
    assert!(moved);
    for _ in 0..200 {
        let more = ui.tick_scrolls(1.0 / 60.0);
        ui.layout(&mut text, WINDOW);
        let tree = ui.render_tree();
        let target = tree.absolute_rect(tree.find::<RenderLinkTarget>().unwrap());
        assert!((follower_at(&ui).y0 - target.y1 - 4.0).abs() <= 0.5, "beside its target while it moves");
        if !more {
            break;
        }
    }
    assert!(follower_at(&ui).y0 < 200.0, "it scrolled: {:?}", follower_at(&ui));
}

#[test]
fn without_a_target_it_is_where_the_layout_put_it_or_hidden() {
    let taps = Rc::new(Cell::new(0));
    let (link, t) = (LayerLink::new(), taps.clone());
    let menu = || {
        let t = t.clone();
        gesture_detector(sized(80.0, 40.0)).on_tap(action(move || t.set(t.get() + 1)))
    };
    let alone = |f: CompositedTransformFollower| mounted(stack(vec![f.into_widget()]).into_widget()).0;
    let mut ui = alone(below(&link, menu()));
    assert_eq!(follower_at(&ui).origin(), (0.0, 0.0).into());
    assert!(ui.dispatch_tap(Offset::new(10.0, 10.0)));
    let mut ui = alone(below(&link, menu()).show_when_unlinked(false));
    ui.dispatch_tap(Offset::new(10.0, 10.0));
    assert_eq!(taps.get(), 1, "hidden: not hit");
}

thread_local! {
    static SHOWN: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
    static LINK: LayerLink = LayerLink::new();
}

fn a_target_that_goes() -> impl IntoWidget {
    let shown = create_signal(true);
    SHOWN.with(|s| s.set(Some(shown)));
    let link = LINK.with(LayerLink::clone);
    let mut kids: Vec<AnyWidget> =
        vec![below(&link, sized(80.0, 40.0)).show_when_unlinked(false).into_widget()];
    if shown.get() {
        kids.push(
            Positioned::new(composited_transform_target(&link, sized(60.0, 20.0)))
                .left(90.0)
                .top(10.0)
                .into_widget(),
        );
    }
    stack(kids)
}

#[test]
fn a_target_that_goes_takes_its_follower_with_it() {
    let (mut ui, mut text) = mounted(component(a_target_that_goes).into_widget());
    assert_eq!(follower_at(&ui).origin(), (90.0, 34.0).into());
    let shown = SHOWN.with(Cell::get).unwrap();
    for (on, x) in [(false, 0.0), (true, 90.0)] {
        shown.set(on);
        ui.rebuild_if_dirty();
        ui.layout(&mut text, WINDOW);
        assert_eq!(follower_at(&ui).x0, x, "shown {on}");
    }
}

#[test]
fn a_follower_can_be_the_place_of_another_target() {
    let (first, second) = (LayerLink::new(), LayerLink::new());
    let sub = composited_transform_target(&second, sized(80.0, 40.0));
    let layer = stack(vec![
        composited_transform_follower(&second, sized(50.0, 50.0))
            .target_anchor(Alignment::TOP_RIGHT)
            .into_widget(),
        below(&first, sub).into_widget(),
    ]);
    let target = Positioned::new(composited_transform_target(&first, sized(60.0, 20.0))).left(10.0).top(10.0);
    let (ui, _) =
        mounted(stack(vec![target.into_widget(), Positioned::fill(layer).into_widget()]).into_widget());
    assert_eq!(follower_at(&ui).origin(), (90.0, 34.0).into(), "beside the menu that is beside the button");
    // A target inside its own follower has nothing to stand beside.
    let link = LayerLink::new();
    let own = composited_transform_follower(&link, composited_transform_target(&link, sized(9.0, 9.0)));
    assert_eq!(
        follower_at(&mounted(stack(vec![own.into_widget()]).into_widget()).0).origin(),
        (0.0, 0.0).into()
    );
}

#[test]
fn kept_inside_it_turns_to_the_other_side_and_is_pushed_from_the_edges() {
    let at = |x: f64, y: f64, h: f64| {
        let link = LayerLink::new();
        let menu = below(&link, sized(80.0, h)).keep_inside(8.0);
        follower_at(&mounted(page(&link, (x, y), 1.0, menu)).0)
    };
    assert_eq!(at(50.0, 30.0, 40.0).origin(), (50.0, 54.0).into(), "room below");
    assert_eq!(at(50.0, 270.0, 40.0).origin(), (50.0, 226.0).into(), "above, 4 px away again");
    assert_eq!(at(330.0, 30.0, 40.0).origin(), (312.0, 54.0).into(), "8 px from the right edge");
    assert_eq!(
        at(50.0, 140.0, 200.0).origin(),
        (50.0, 92.0).into(),
        "no room on either side: below, pushed up"
    );
    assert_eq!(at(50.0, 140.0, 400.0).y0, 8.0, "larger than the room: from its start");
    // To the side: right of the target, or left of it.
    let link = LayerLink::new();
    let side = composited_transform_follower(&link, sized(80.0, 40.0))
        .target_anchor(Alignment::TOP_RIGHT)
        .offset(Offset::new(4.0, 0.0))
        .keep_inside(8.0);
    assert_eq!(follower_at(&mounted(page(&link, (330.0, 30.0), 1.0, side)).0).origin(), (246.0, 30.0).into());
}

#[test]
fn a_box_that_only_wraps_the_follower_is_not_the_room_it_stays_in() {
    let link = LayerLink::new();
    let menu = below(&link, sized(80.0, 40.0)).keep_inside(8.0);
    let target =
        Positioned::new(composited_transform_target(&link, sized(60.0, 20.0))).left(330.0).top(270.0);
    let wrapped = pebbles_widgets::keyed("menu", pebbles_widgets::container().child(menu));
    let layer = Positioned::fill(stack(vec![wrapped.into_widget()]));
    let (ui, _) = mounted(stack(vec![target.into_widget(), layer.into_widget()]).into_widget());
    assert_eq!(follower_at(&ui).origin(), (312.0, 226.0).into());
}

#[test]
fn a_follower_at_rest_repaints_nothing() {
    let link = LayerLink::new();
    let (mut ui, mut text) = mounted(page(&link, (50.0, 30.0), 1.5, below(&link, sized(80.0, 40.0))));
    let mut scene = pebbles_render::paint::scene();
    ui.paint(&mut text, &mut scene);
    let dirty = |ui: &Ui| {
        let tree = ui.render_tree();
        tree.find_all::<RenderLinkTarget>().into_iter().chain(tree.find_all::<RenderLinkFollower>()).count()
    };
    assert_eq!(dirty(&ui), 2);
    let before = follower_at(&ui);
    let root = ui.render_tree().root.unwrap();
    let layer = ui.render_tree().has_valid_layer(root);
    ui.layout(&mut text, WINDOW);
    assert_eq!((follower_at(&ui), ui.render_tree().has_valid_layer(root)), (before, layer));
}

//! Draggable / DragTarget: a press only becomes a drag past the slop (Flutter's
//! Draggable waits for its recognizer to win), so a click inside a draggable — a tab's
//! close button, say — never starts a drag or drops the payload.

use std::cell::Cell;

use pebbles_core::IntoWidget;
use pebbles_foundation::Offset;
use pebbles_testing::Harness;
use pebbles_widgets::{container, drag_target, draggable, row, text};

thread_local! {
    static DROPS: Cell<usize> = const { Cell::new(0) };
}

fn dnd_root() -> impl IntoWidget {
    row(vec![
        draggable(7u32, container().width(100.0).height(40.0).child(text("Chip"))).into_widget(),
        drag_target(|_| container().width(100.0).height(40.0).into_widget())
            .on_accept::<u32>(|_| DROPS.with(|d| d.set(d.get() + 1)))
            .into_widget(),
    ])
}

#[test]
fn a_press_without_movement_is_not_a_drag_and_a_drag_past_the_slop_drops() {
    let mut h = Harness::new().window(300.0, 100.0);
    h.mount(dnd_root);
    h.frames(3);
    let on_chip = Offset::new(50.0, 50.0);
    let on_target = Offset::new(150.0, 50.0);
    assert!(h.ui.pan_target_at(on_chip).is_some(), "the draggable claims the pan");

    // Press, jitter under the gesture layer's pan slop, release: a click — the
    // draggable never sees a pan start, so no feedback and no drop.
    h.drag(on_chip, Offset::new(53.0, 52.0));
    assert_eq!(h.find_all_text("Chip").len(), 1, "no drag feedback on a press");
    assert_eq!(DROPS.with(Cell::get), 0, "no drag under the slop");

    // A real drag onto the target drops once.
    h.drag(on_chip, on_target);
    assert_eq!(DROPS.with(Cell::get), 1, "a drag past the slop drops on the target");
}

thread_local! {
    static TICK: std::cell::RefCell<Option<pebbles_core::Signal<(bool, u32)>>> = const { std::cell::RefCell::new(None) };
}

fn tick() -> pebbles_core::Signal<(bool, u32)> {
    TICK.with(|c| *c.borrow_mut().get_or_insert_with(|| pebbles_core::create_signal((true, 0))))
}

fn churn_root() -> impl IntoWidget {
    let s = tick();
    let show = s.get().0;
    if !show {
        return container().width(10.0).height(10.0).into_widget();
    }
    drag_target(move |_| text(format!("t{}", s.get().1)).into_widget()).on_accept::<u32>(|_| {}).into_widget()
}

/// A target that re-renders before it unmounts must still drop its registration
/// (cleanups are re-registered per render; a first-render-only cleanup leaked it).
#[test]
fn a_re_rendered_target_unregisters_on_unmount() {
    let mut h = Harness::new().window(200.0, 100.0);
    h.mount(|| pebbles_core::component(churn_root));
    h.frames(2);
    let base = pebbles_widgets::census_drag_targets();
    assert!(base >= 1);
    for i in 1..20 {
        tick().update(|v| v.1 = i);
        h.frames(1);
    }
    assert_eq!(pebbles_widgets::census_drag_targets(), base, "re-renders keep one registration");
    tick().update(|v| v.0 = false);
    h.frames(2);
    assert_eq!(pebbles_widgets::census_drag_targets(), base - 1, "unmount drops the registration");
}

thread_local! {
    static POP_DROPS: Cell<usize> = const { Cell::new(0) };
}

fn popover_dnd_root() -> impl IntoWidget {
    pebbles_widgets::popover(
        row(vec![
            draggable(7u32, container().width(100.0).height(40.0).child(text("Chip"))).into_widget(),
            drag_target(|_| container().width(100.0).height(40.0).into_widget())
                .on_accept::<u32>(|_| POP_DROPS.with(|d| d.set(d.get() + 1)))
                .into_widget(),
        ]),
        container().width(120.0).height(40.0).child(text("Open")),
    )
    .width(300.0)
    .height(60.0)
}

#[test]
fn a_drag_inside_a_popover_drops_on_a_target_in_it_and_the_popover_stays_open() {
    let mut h = Harness::new().window(500.0, 400.0);
    pebbles_widgets::overlay::set_window_size(500.0, 400.0);
    h.mount(popover_dnd_root);
    h.frames(3);
    h.click(Offset::new(40.0, 20.0));
    h.frames(3);
    assert!(pebbles_widgets::overlay::is_open(), "the trigger opened the popover");
    // Panel at (8, 46), padded 8: the chip is at x 16..116, the target at 116..216, y 54..94.
    h.drag(Offset::new(60.0, 70.0), Offset::new(160.0, 70.0));
    h.frames(2);
    assert_eq!(POP_DROPS.with(Cell::get), 1, "dropped on the target in the same popover");
    assert!(pebbles_widgets::overlay::is_open(), "the drag did not close the popover");
}

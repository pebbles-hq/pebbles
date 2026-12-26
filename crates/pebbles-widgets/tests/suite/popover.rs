//! Public Popover (3.9): clicking the trigger opens arbitrary content in the overlay
//! layer; outside-click dismisses via the scrim. Driven through a real Ui headlessly.

use pebbles_core::{IntoWidget, Ui, component};
use pebbles_foundation::{Offset, Size, palette};
use pebbles_render::TextEnv;
use pebbles_widgets::{OverlayHost, View, container, context_menu, menu_item, overlay, popover, text};

fn root() -> impl IntoWidget {
    // A fixed-size trigger at the top-left so we know where to tap.
    OverlayHost::wrap(
        popover(text("panel body"), container().width(120.0).height(40.0).child(text("Open")))
            .width(200.0)
            .height(120.0),
    )
}

#[test]
fn popover_opens_on_trigger_click_and_dismisses_outside() {
    overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let window = Size::new(500.0, 400.0);
    ui.mount_root(View::new(palette::WHITE, component(root)).into_widget());
    ui.layout(&mut env, window);
    let mut frame = |ui: &mut Ui| {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, window);
        let mut scene = pebbles_render::Scene::new();
        ui.paint(&mut env, &mut scene);
    };
    frame(&mut ui);
    // Publish the window size so anchoring/flip math has real bounds.
    overlay::set_window_size(500.0, 400.0);

    assert!(!overlay::is_open(), "closed initially");

    // Tap inside the trigger rect (top-left, ~120x40).
    let hit = Offset::new(40.0, 20.0);
    ui.dispatch_pointer_down(hit);
    ui.dispatch_tap(hit);
    ui.dispatch_pointer_up(hit);
    frame(&mut ui);

    assert!(overlay::is_open(), "clicking the trigger opens the popover");
    // The panel is anchored just below the trigger (top ≈ 0 + 40 + 6 = 46), 200 wide.
    assert!(overlay::over_panel(60.0, 70.0), "a point inside the opened panel");

    // Outside-click dismisses (the overlay scrim handles this; drive it directly).
    overlay::hide_overlay();
    frame(&mut ui);
    assert!(!overlay::is_open(), "dismissed");
}

fn ctx_root() -> impl IntoWidget {
    OverlayHost::wrap(
        context_menu(container().width(160.0).height(90.0).child(text("right-click")))
            .item(menu_item("Copy"))
            .item(menu_item("Paste"))
            .separator()
            .item(menu_item("Delete").destructive()),
    )
}

#[test]
fn context_menu_opens_on_secondary_click_at_the_cursor() {
    overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let window = Size::new(500.0, 400.0);
    ui.mount_root(View::new(palette::WHITE, component(ctx_root)).into_widget());
    ui.layout(&mut env, window);
    let mut frame = |ui: &mut Ui| {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, window);
        let mut scene = pebbles_render::Scene::new();
        ui.paint(&mut env, &mut scene);
    };
    frame(&mut ui);
    overlay::set_window_size(500.0, 400.0);

    assert!(!overlay::is_open(), "closed initially");
    // Right-press inside the target.
    assert!(ui.dispatch_secondary_tap_down(Offset::new(40.0, 30.0)), "secondary-tap handled");
    frame(&mut ui);
    assert!(overlay::is_open(), "context menu opened at the cursor");

    overlay::hide_overlay();
    frame(&mut ui);
    assert!(!overlay::is_open(), "dismissed");
}

thread_local! {
    static CTX_CLOSES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[test]
fn context_menu_on_close_fires_once_per_close() {
    overlay::init();
    pebbles_core::focus::init();
    CTX_CLOSES.with(|c| c.set(0));
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let window = Size::new(500.0, 400.0);
    ui.mount_root(
        View::new(
            palette::WHITE,
            component(|| {
                OverlayHost::wrap(
                    context_menu(container().width(160.0).height(90.0).child(text("right-click")))
                        .item(menu_item("Copy"))
                        .on_close(|| CTX_CLOSES.with(|c| c.set(c.get() + 1))),
                )
            }),
        )
        .into_widget(),
    );
    ui.layout(&mut env, window);
    overlay::set_window_size(500.0, 400.0);
    for round in 1..=2 {
        assert!(ui.dispatch_secondary_tap_down(Offset::new(40.0, 30.0)));
        ui.rebuild_if_dirty();
        assert!(overlay::is_open());
        assert_eq!(CTX_CLOSES.with(|c| c.get()), round - 1, "not closed yet");
        overlay::hide_overlay(); // what a pick, Escape and an outside click all call
        overlay::hide_overlay();
        assert_eq!(CTX_CLOSES.with(|c| c.get()), round, "fires once on close");
    }
}

// ---------------------------------------------------------------------------
// Regression (Gravel IDE): opening/closing an overlay re-renders `OverlayHost`,
// which hands back its stored `child` (the SAME component instance). That used to
// re-run the whole app root every time, so `create_root_signal` state created in the
// root body was recreated (lost) on every tooltip/menu/toast/dialog open or close.
// ---------------------------------------------------------------------------

thread_local! {
    static APP_RUNS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static APP_STATE: std::cell::RefCell<Option<pebbles_core::Signal<i32>>> =
        const { std::cell::RefCell::new(None) };
}

fn stateful_app() -> impl IntoWidget {
    APP_RUNS.with(|c| c.set(c.get() + 1));
    let count = pebbles_core::create_root_signal(0);
    APP_STATE.with(|s| *s.borrow_mut() = Some(count));
    text("app")
}

#[test]
fn overlay_open_close_does_not_rerun_root_or_lose_root_signal_state() {
    overlay::init();
    pebbles_core::focus::init();

    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let window = Size::new(500.0, 400.0);
    ui.mount_root(View::new(palette::WHITE, OverlayHost::wrap(component(stateful_app))).into_widget());
    ui.layout(&mut env, window);
    let mut frame = |ui: &mut Ui| {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, window);
        let mut scene = pebbles_render::Scene::new();
        ui.paint(&mut env, &mut scene);
    };
    frame(&mut ui);
    let state = APP_STATE.with(|s| s.borrow().expect("root rendered"));
    state.set(42);
    frame(&mut ui);
    let runs = APP_RUNS.with(std::cell::Cell::get);

    for _ in 0..2 {
        overlay::show_overlay(text("tip").into_widget(), 10.0, 10.0, 80.0, 30.0);
        frame(&mut ui);
        assert!(overlay::is_open(), "overlay opened");
        overlay::hide_overlay();
        frame(&mut ui);
        assert!(!overlay::is_open(), "overlay closed");
    }

    assert_eq!(APP_RUNS.with(std::cell::Cell::get), runs, "overlay open/close must not re-run the app root");
    let now = APP_STATE.with(|s| s.borrow().expect("root rendered"));
    assert_eq!(now.get(), 42, "root-signal state survives overlay open/close");
}

#[test]
fn a_tap_on_the_popover_surface_keeps_it_open_and_a_tap_outside_closes_it() {
    let mut h = pebbles_testing::Harness::new().window(500.0, 400.0);
    overlay::set_window_size(500.0, 400.0);
    h.mount(|| {
        popover(text("panel body"), container().width(120.0).height(40.0).child(text("Open")))
            .width(200.0)
            .height(120.0)
    });
    h.frames(3);
    h.click(Offset::new(40.0, 20.0));
    h.frames(3);
    assert!(overlay::is_open());
    // Blank space on the right of the short text inside the panel (x 8..208, y 46..).
    h.click(Offset::new(190.0, 60.0));
    assert!(overlay::is_open(), "a tap on the surface keeps the popover open");
    h.click(Offset::new(400.0, 300.0));
    assert!(!overlay::is_open(), "a tap outside closes it");
}

/// A tooltip that comes or goes while a popover is open leaves the popover as it is: what was typed or scrolled in it stays, and the
/// tooltip of something inside it is drawn over it.
#[test]
fn a_tooltip_does_not_rebuild_the_open_popover() {
    use std::cell::Cell;
    thread_local!(static BUILT: Cell<u32> = const { Cell::new(0) });
    fn body() -> impl IntoWidget {
        // Its own state: made once for as long as the popover is up.
        let _state = pebbles_core::reactive::create_signal_with(|| BUILT.with(|b| b.set(b.get() + 1)));
        text("panel body")
    }
    overlay::init();
    pebbles_core::focus::init();
    let (mut ui, mut env, window) = (Ui::new(), TextEnv::new(), Size::new(500.0, 400.0));
    ui.mount_root(View::new(palette::WHITE, OverlayHost::wrap(text("page"))).into_widget());
    ui.layout(&mut env, window);
    let mut frame = |ui: &mut Ui| {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, window);
    };
    overlay::set_window_size(500.0, 400.0);
    frame(&mut ui);

    overlay::show_passive(text("tip of the trigger").into_widget(), 10.0, 10.0);
    frame(&mut ui);
    overlay::show_overlay(component(body).into_widget(), 20.0, 60.0, 200.0, 120.0);
    assert!(!overlay::passive_is_open(), "opening a popover takes the trigger's tooltip away");
    frame(&mut ui);
    assert_eq!(BUILT.with(Cell::get), 1);

    overlay::show_passive(text("tip").into_widget(), 30.0, 70.0);
    frame(&mut ui);
    overlay::hide_passive();
    frame(&mut ui);
    assert_eq!(BUILT.with(Cell::get), 1, "the popover lost its state to a tooltip");
    overlay::hide_overlay();
}

/// What lies under an open popover is not hovered through it (its tooltip and its hand cursor showed over the panel); beside the panel
/// hovering goes on, as a menu bar needs to switch menus.
#[test]
fn what_lies_under_a_popover_is_not_hovered_through_it() {
    use pebbles_widgets::GestureDetector;
    use std::cell::Cell;
    thread_local!(static IN: Cell<i32> = const { Cell::new(0) });
    overlay::init();
    pebbles_core::focus::init();
    let (mut ui, mut env, window) = (Ui::new(), TextEnv::new(), Size::new(500.0, 400.0));
    let page = GestureDetector::new(container().width(500.0).height(400.0).color(palette::WHITE))
        .cursor(pebbles_render::Cursor::Pointer)
        .on_hover_enter(|| IN.with(|i| i.set(i.get() + 1)))
        .on_hover_exit(|| IN.with(|i| i.set(i.get() - 1)));
    ui.mount_root(View::new(palette::WHITE, OverlayHost::wrap(page)).into_widget());
    ui.layout(&mut env, window);
    let mut frame = |ui: &mut Ui| {
        ui.rebuild_if_dirty();
        ui.layout(&mut env, window);
    };
    overlay::set_window_size(500.0, 400.0);
    ui.dispatch_hover(Offset::new(60.0, 100.0));
    assert_eq!(IN.with(Cell::get), 1);
    overlay::show_overlay(
        container().width(200.0).height(120.0).child(text("panel")).into_widget(),
        20.0,
        60.0,
        200.0,
        120.0,
    );
    frame(&mut ui);

    ui.dispatch_hover(Offset::new(61.0, 100.0));
    assert_eq!(IN.with(Cell::get), 0, "hovered through the panel");
    assert!(ui.cursor_at(Offset::new(61.0, 100.0)).is_none(), "the cursor of what lies under it");
    ui.dispatch_hover(Offset::new(400.0, 300.0));
    assert_eq!(IN.with(Cell::get), 1, "beside the panel it is hovered as before");
    overlay::hide_overlay();
}

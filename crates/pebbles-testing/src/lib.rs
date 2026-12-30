//! # pebbles-testing
//!
//! The headless test harness for Pebbles widgets and apps. It owns the three
//! things every test needs — a [`Ui`], a [`TextEnv`], and a window size — and
//! exposes the frame lifecycle as methods, so a test says what it *means*
//! instead of re-deriving the pipeline:
//!
//! ```ignore
//! use pebbles_testing::Harness;
//!
//! fn counter() -> impl IntoWidget { /* … */ }
//!
//! #[test]
//! fn it_counts() {
//!     let mut h = Harness::new();
//!     h.mount(counter);
//!     h.draw();                          // rebuild → layout → paint (settled)
//!     h.tap(Offset::new(20.0, 20.0));
//!     h.draw();
//!     assert!(h.element_count() > 0);
//! }
//! ```
//!
//! **Why a crate.** Every test used to hand-roll `Ui::new()` + `TextEnv::new()` +
//! the service `init()` calls + a private `fn frame(..)`, so a change to the
//! frame pipeline meant editing every test file. The lifecycle lives here once:
//! [`Harness::draw`] also runs the **corrective-relayout settle loop** (a lazy
//! paint-time measurement can invalidate the geometry layout just computed), so
//! tests can't silently assert against unsettled geometry.
//!
//! The harness is deliberately transparent: [`ui`](Harness::ui) and
//! [`env`](Harness::env) are public, so anything not wrapped here is still
//! reachable.

use pebbles_core::{IntoWidget, Ui, component};
use pebbles_foundation::{Color, Offset, Size, palette};
use pebbles_render::{Scene, TextEnv};

/// The default headless window size. Big enough for a real layout, small enough
/// that viewport-culling behavior is exercised.
pub const DEFAULT_WINDOW: Size = Size { width: 800.0, height: 600.0 };

/// A frame's nominal duration (~60 Hz) — the step [`Harness::tick`] advances by.
pub const FRAME: f64 = 1.0 / 60.0;

/// Initialize every global service a mounted tree expects, idempotently. Called
/// by [`Harness::new`]; exposed for tests that build a `Ui` by hand.
pub fn init_services() {
    pebbles_widgets::theme::init();
    pebbles_widgets::overlay::init();
    pebbles_widgets::dialog::init();
    pebbles_widgets::sheet::init();
    pebbles_widgets::text_direction::init();
    pebbles_core::focus::init();
    pebbles_core::animation::reset();
    pebbles_core::keyboard::set_modifiers(false, false, false, false);
}

// ---------------------------------------------------------------------------
// Free-function lifecycle — for tests that own their own `Ui`/`TextEnv`
// (multi-window cases, or anything the `Harness` shape doesn't fit). These are
// the single definition of "a frame": the pipeline lives here, not copied into
// each test file.
// ---------------------------------------------------------------------------

/// Reconcile + lay out, without painting. The cheap frame.
pub fn frame(ui: &mut Ui, env: &mut TextEnv, window: Size) {
    ui.make_current();
    ui.rebuild_if_dirty();
    ui.layout(env, window);
    let _ = ui.publish_bounds();
}

/// Reconcile + lay out + paint, looping the corrective-relayout settle (see
/// [`Harness::draw`]) and discarding the scene.
///
/// # Panics
/// Panics if layout/paint does not settle within 8 passes — geometry is oscillating (a
/// bug in a widget that never reaches a stable size). Fails loudly rather than hanging.
pub fn draw_frame(ui: &mut Ui, env: &mut TextEnv, window: Size) {
    for _ in 0..8 {
        ui.make_current();
        ui.rebuild_if_dirty();
        ui.layout(env, window);
        // New bounds (use_bounds, layout_builder) rebuild their readers: run another pass.
        let moved = ui.publish_bounds();
        let mut scene = Scene::new();
        let corrective = ui.paint(env, &mut scene);
        env.finish_frame();
        if !corrective && !moved {
            return;
        }
    }
    panic!("layout/paint did not settle in 8 passes — geometry is oscillating");
}

/// One painted op's window-space ink bounds, from [`scene_op_bounds`].
#[derive(Clone, Debug)]
pub struct OpBounds {
    /// `"fill"`, `"stroke"`, `"glyphs"`, `"shadow"` (blurred rect or fill) or `"layer"` (a `PushLayer` clip).
    pub kind: &'static str,
    pub rect: pebbles_foundation::Rect,
}

/// The ink bounds of the ops in `scene` (nested fragments flattened, in paint order), so a test
/// asserts where pixels land without the GPU. A stroke's bounds include half its width, a shadow's
/// the blur reach (3 sigma). A glyph run's bounds span its glyph *origins* only (no advance), which
/// is enough to say which box the text sits in. Ops without a local bound (images, custom) are skipped.
pub fn scene_op_bounds(scene: &Scene) -> Vec<OpBounds> {
    use pebbles_foundation::Rect;
    use pebbles_render::paint::{Affine, display_list::Op};
    fn walk(ops: &[Op], m: Affine, out: &mut Vec<OpBounds>) {
        for op in ops {
            let (kind, rect): (&'static str, Rect) = match op {
                Op::Fill { transform, shape, .. } => {
                    ("fill", (m * *transform).transform_rect_bbox(shape.bounding_box()))
                }
                Op::Stroke { style, transform, shape, .. } => {
                    let r = (m * *transform).transform_rect_bbox(shape.bounding_box());
                    ("stroke", r.inflate(style.width / 2.0, style.width / 2.0))
                }
                Op::BlurredRect { transform, rect, radius, std_dev, .. } => {
                    let g = radius.abs() + 3.0 * std_dev.abs();
                    ("shadow", (m * *transform).transform_rect_bbox(rect.inflate(g, g)))
                }
                Op::BlurredFill { transform, shape, sigma, .. } => {
                    let g = 3.0 * f64::from(sigma.abs());
                    ("shadow", (m * *transform).transform_rect_bbox(shape.bounding_box().inflate(g, g)))
                }
                Op::PushLayer { transform, clip, .. } => {
                    ("layer", (m * *transform).transform_rect_bbox(clip.bounding_box()))
                }
                Op::Glyphs { transform, glyphs, .. } => {
                    let Some((first, rest)) = glyphs.split_first() else { continue };
                    let p = |g: &pebbles_render::paint::Glyph| (f64::from(g.x), f64::from(g.y));
                    let local =
                        rest.iter().fold(Rect::from_points(p(first), p(first)), |r, g| r.union_pt(p(g)));
                    ("glyphs", (m * *transform).transform_rect_bbox(local))
                }
                Op::Fragment { transform, ops, .. } => {
                    walk(ops, m * transform.unwrap_or(Affine::IDENTITY), out);
                    continue;
                }
                _ => continue,
            };
            out.push(OpBounds { kind, rect });
        }
    }
    let mut out = Vec::new();
    walk(scene.ops(), Affine::IDENTITY, &mut out);
    out
}

/// A mounted, headless Pebbles tree plus its frame lifecycle.
pub struct Harness {
    /// The element/render tree. Public: use it directly for anything the
    /// harness doesn't wrap.
    pub ui: Ui,
    /// Font + shaped-layout environment (the window's text cache).
    pub env: TextEnv,
    /// The window the tree lays out into.
    pub window: Size,
    /// Background the mounted root paints over.
    background: Color,
    /// The animation clock, advanced by [`tick`](Self::tick) / [`settle`](Self::settle).
    now: f64,
    /// Held pointer buttons ([`button_down`](Self::button_down) / [`button_up`](Self::button_up)).
    buttons: u8,
    /// The captured `on_pointer_move` listener while a button is held.
    move_target: Option<u64>,
    /// The last pointer position fed by the button/move helpers.
    pointer_at: Offset,
    /// The primary press's pan candidate across [`button_down`](Self::button_down) /
    /// [`pointer_move`](Self::pointer_move) / [`button_up`](Self::button_up), as the shell
    /// keeps it: once past the slop the pan holds the pointer until release.
    pan: pebbles_core::pan::PanGesture,
}

/// Tear the tree down like the shell does when a window closes: component cleanups run,
/// focus/scroll registrations are released. Without this a dropped harness left its
/// focused node as the global focus, so the next harness's `autofocus` (which only grabs
/// when nothing holds focus) never fired and no focus ring rendered.
impl Drop for Harness {
    fn drop(&mut self) {
        self.ui.dispose();
    }
}

impl Default for Harness {
    fn default() -> Self {
        Self::new()
    }
}

impl Harness {
    /// A harness with every service initialized and a [`DEFAULT_WINDOW`] viewport.
    /// `TextEnv::new()` = bundled + App::font fonts only (deterministic on every OS).
    pub fn new() -> Self {
        init_services();
        Self::without_init()
    }

    /// A harness for ANOTHER window of the same app: a fresh `Ui` (its own window id)
    /// sharing the already-initialised services — the theme, focus manager and overlay
    /// state are app-wide and must not be reset (what [`new`](Self::new) does).
    pub fn for_window() -> Self {
        Self::without_init()
    }

    fn without_init() -> Self {
        let ui = Ui::new();
        ui_make_current(&ui);
        Harness {
            ui,
            env: TextEnv::new(),
            window: DEFAULT_WINDOW,
            background: palette::WHITE,
            now: 0.0,
            buttons: 0,
            move_target: None,
            pointer_at: Offset::ZERO,
            pan: pebbles_core::pan::PanGesture::default(),
        }
    }

    /// Set the window size (builder form).
    pub fn window(mut self, width: f64, height: f64) -> Self {
        self.window = Size::new(width, height);
        self
    }

    /// Set the root background (builder form; default white).
    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    // ----- mounting --------------------------------------------------------

    /// Mount a no-props component as the root, wrapped in the `View` +
    /// `OverlayHost` the shell would give it (so overlays, dialogs, tooltips and
    /// popovers work exactly as in a real app).
    pub fn mount<W: IntoWidget + 'static>(&mut self, root: fn() -> W) {
        let wrapped = pebbles_widgets::OverlayHost::wrap(component(root).into_widget());
        self.mount_widget(pebbles_widgets::View::new(self.background, wrapped));
    }

    /// Mount an already-built widget as the root (no `View`/overlay wrapper is
    /// added — you own the tree).
    pub fn mount_widget(&mut self, root: impl IntoWidget) {
        self.ui.make_current();
        self.ui.mount_root(root.into_widget());
    }

    // ----- the frame lifecycle --------------------------------------------

    /// Reconcile + lay out (no paint) — the cheap frame, for tests that only
    /// assert geometry or state.
    pub fn frame(&mut self) {
        self.ui.make_current();
        // Like the shell's frame: deliver finished background tasks (spawn / resources).
        pebbles_core::task::pump();
        self.publish_window();
        self.ui.rebuild_if_dirty();
        self.ui.layout(&mut self.env, self.window);
        // Like the shell: publish `use_bounds` rects after layout (layout_builder, …).
        let _ = self.ui.publish_bounds();
    }

    /// Publish the window size to the reactive window/media-query signals, exactly as
    /// the shell does each render frame. Without this, `window_size()` /
    /// `media_query().size` / `breakpoint()` / popover on-screen clamping all read
    /// their `(0, 0)` default in tests — so a component that sizes itself from the
    /// window (a fixed-height panel, a responsive breakpoint) collapses under test.
    /// `set_window_size` only writes on an actual change, so calling it every frame is
    /// cheap and matches the shell's per-frame call.
    fn publish_window(&self) {
        pebbles_widgets::overlay::set_window_size(self.window.width, self.window.height);
    }

    /// A full frame: reconcile → layout → paint, looping the
    /// **corrective-relayout settle** until the geometry stops moving, and
    /// returning the encoded scene.
    ///
    /// Paint can invalidate the layout it just ran on (a lazily materialized
    /// text line measuring taller than its estimate). Asserting on the first
    /// pass would read unsettled geometry, so this pumps until paint stops
    /// asking — bounded, so a genuinely oscillating tree fails loudly rather
    /// than hanging.
    ///
    /// # Panics
    /// Panics if the geometry does not settle within 8 layout/paint passes (an
    /// oscillating tree) — by design, so the bug surfaces instead of hanging the test.
    pub fn draw(&mut self) -> Scene {
        self.ui.make_current();
        // Like the shell's frame: deliver finished background tasks (spawn / resources).
        pebbles_core::task::pump();
        // Like the runner's frame: merge fonts registered since the last one (`register_runtime_font`).
        if self.env.poll_fonts() {
            self.ui.invalidate_layout();
        }
        self.publish_window();
        for _ in 0..8 {
            self.ui.make_current();
            self.ui.rebuild_if_dirty();
            self.ui.layout(&mut self.env, self.window);
            // New bounds (use_bounds, layout_builder) rebuild their readers: run another pass.
            let moved = self.ui.publish_bounds();
            let mut scene = Scene::new();
            if !self.ui.paint(&mut self.env, &mut scene) && !moved {
                self.env.finish_frame();
                return scene;
            }
            self.env.finish_frame();
        }
        panic!("layout/paint did not settle in 8 passes — geometry is oscillating");
    }

    /// Run `n` full frames (each settled). Useful for corrective/measurement
    /// passes: a virtualized list feeds real extents back over a frame or two.
    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.draw();
        }
    }

    /// Advance the animation clock by `dt` (and the scroll springs), then run a
    /// frame. Returns whether any scroll spring is still moving.
    pub fn tick(&mut self, dt: f64) -> bool {
        self.now += dt;
        pebbles_core::animation::tick(self.now);
        self.ui.make_current();
        let scrolling = self.ui.tick_scrolls(dt);
        self.frame();
        scrolling
    }

    /// Pump frames until every animation and scroll spring goes idle (bounded,
    /// so a legitimately looping animation — a spinner, a shimmer — can't hang
    /// the test).
    ///
    /// Every frame delivers background tasks (`spawn` / `create_resource`) that have
    /// already finished; to wait for work still running on another thread, use
    /// [`wait_for_tasks`](Self::wait_for_tasks).
    pub fn settle(&mut self) {
        for _ in 0..240 {
            let scrolling = self.tick(FRAME);
            // Pending timers (hover delays) aren't animations any more, but settling
            // still waits for them (bounded) so "hover then settle" shows the tooltip.
            if !scrolling
                && !pebbles_core::animation::active()
                && !pebbles_core::animation::has_pending_timeouts()
            {
                return;
            }
        }
    }

    /// Wait in real time (up to `timeout`) for in-flight background tasks — `spawn` /
    /// `create_resource` work running on another thread — delivering each as it finishes,
    /// then [`settle`](Self::settle). The animation clock does NOT advance while waiting
    /// (Flutter's `runAsync`). Returns whether every task finished in time.
    pub fn wait_for_tasks(&mut self, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        let mut done = false;
        loop {
            self.ui.make_current();
            if !pebbles_core::task::pump() {
                done = true;
                break;
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.frame();
        self.settle();
        done
    }

    /// Advance the clock by `secs` in [`FRAME`] steps (timers — hover delays, toast
    /// dismissals — fire when due), then [`settle`](Self::settle). Flutter's `pump(duration)`.
    pub fn advance(&mut self, secs: f64) {
        let mut left = secs;
        while left > 1e-9 {
            let dt = left.min(FRAME);
            self.tick(dt);
            left -= dt;
        }
        self.settle();
    }

    /// The current animation-clock time.
    pub fn now(&self) -> f64 {
        self.now
    }

    // ----- input -----------------------------------------------------------

    /// A full click at `at`, in the shell's order: the press blurs focus →
    /// pointer-down; the release → pointer-up → tap, then a frame. The pan-hungry
    /// widget under the pointer gets no drag at all — a press only becomes a pan
    /// once the pointer moves past the slop (see [`pebbles_core::pan`]).
    pub fn click(&mut self, at: Offset) {
        self.click_n(at, 1);
    }

    /// The `n`th consecutive click at `at` (1 = single, 2 = double, 3 = triple), as
    /// the shell resolves it: down → up → the multi-tap, falling back to a plain tap
    /// when no widget handles the multi-tap.
    fn click_n(&mut self, at: Offset, n: u32) {
        self.ui.make_current();
        pebbles_core::focus::window_used(self.ui.window_id());
        // A press on a scrollbar belongs to the bar (it captures the pointer), as in the shell.
        if self.ui.begin_scrollbar_drag(at) {
            self.ui.end_scrollbar_drag();
            self.frame();
            return;
        }
        pebbles_core::focus::set_focus(None);
        // The shell dismisses a tooltip / hover card on any press.
        if pebbles_widgets::overlay::passive_is_open() {
            pebbles_widgets::hide_passive();
        }
        let armed = self.ui.tap_target_at(at);
        // The raw Listener events the shell fires around the gesture ones.
        let bit = pebbles_render::PointerEvent::bit(pebbles_render::PointerButton::Primary);
        self.ui.dispatch_button_down(at, pebbles_render::PointerButton::Primary, bit);
        self.ui.dispatch_pointer_down(at);
        self.ui.dispatch_button_up(at, pebbles_render::PointerButton::Primary, 0);
        self.ui.dispatch_pointer_up(at);
        if armed.is_some() && self.ui.tap_target_at(at) == armed {
            let multi = match n {
                3 => self.ui.dispatch_triple_tap(at),
                2 => self.ui.dispatch_double_tap(at),
                _ => false,
            };
            if !multi {
                self.ui.dispatch_tap(at);
            }
        } else if let Some(a) = armed {
            self.ui.dispatch_tap_cancel(a);
        }
        self.frame();
    }

    /// Just the tap (no press/release) — for widgets that arm on tap alone.
    pub fn tap(&mut self, at: Offset) {
        self.ui.make_current();
        self.ui.dispatch_tap(at);
        self.frame();
    }

    /// A double-click at `at` (word selection, expand toggles): two full clicks,
    /// the second resolving as a double tap — exactly what the shell delivers.
    pub fn double_click(&mut self, at: Offset) {
        self.click_n(at, 1);
        self.click_n(at, 2);
    }

    /// A triple-click at `at` (line selection in a text/code editor): three clicks.
    pub fn triple_click(&mut self, at: Offset) {
        self.click_n(at, 1);
        self.click_n(at, 2);
        self.click_n(at, 3);
    }

    /// Move the pointer to `at` (hover states, tooltips).
    pub fn hover(&mut self, at: Offset) {
        self.ui.make_current();
        self.ui.dispatch_hover(at);
        self.frame();
    }

    /// Send a keyboard intent to the focused editor, then run a frame.
    pub fn key(&mut self, input: pebbles_core::KeyInput) {
        self.ui.make_current();
        pebbles_core::focus::window_used(self.ui.window_id());
        self.ui.dispatch_key(input);
        self.frame();
    }

    /// Press and release a key chord on a US layout — `"Ctrl+Shift+P"`, `"PageUp"`,
    /// `"F5"`, `"a"`, `"Mod+S"` — through the shell's full routing (see
    /// [`key_down`](Self::key_down)), then a frame.
    ///
    /// # Panics
    /// Panics on a chord outside the shortcut grammar (a test typo).
    pub fn press(&mut self, chord: &str) {
        let down =
            pebbles_core::shortcuts::chord_event(chord).unwrap_or_else(|e| panic!("press({chord:?}): {e}"));
        let up = pebbles_core::KeyEvent { kind: pebbles_core::KeyEventKind::Up, text: None, ..down.clone() };
        self.key_down(down);
        self.key_up(up);
    }

    /// Deliver a raw key press (its `kind` should be `Down` or `Repeat`) the way the
    /// shell does: an open overlay closes on Escape; then the focused widget's
    /// `on_key_event` handler; if ignored, Shift+Alt+F format, Escape-dismiss of the top
    /// modal, the editing intent to the focused editor, app shortcuts (logical, then
    /// physical), Tab indent / focus traversal and Enter/Space activation. Then a frame.
    /// Returns which stage consumed it (`"unhandled"` if none).
    pub fn key_down(&mut self, event: pebbles_core::KeyEvent) -> &'static str {
        use pebbles_core::keyboard::{LogicalKey, NamedKey};
        use pebbles_core::{KeyEventResult, KeyInput, ShortcutKey};
        self.ui.make_current();
        pebbles_core::focus::window_used(self.ui.window_id());
        let escape = event.logical == LogicalKey::Named(NamedKey::Escape);
        let stage = if escape && pebbles_widgets::overlay::is_open() {
            pebbles_widgets::overlay::hide_overlay();
            "overlay"
        } else if self.ui.dispatch_key_event(&event) == KeyEventResult::Handled {
            "raw"
        } else if event.mods.shift
            && event.mods.alt
            && event.shortcut_key() == Some(ShortcutKey::Char('f'))
            && self.ui.dispatch_key(KeyInput::Format)
        {
            "format"
        } else if escape && pebbles_widgets::overlay::modal_takes_escape() {
            pebbles_widgets::overlay::dismiss_topmost_modal();
            "modal"
        } else if event.intent().is_some_and(|ki| self.ui.dispatch_key(ki)) {
            "editor"
        } else if pebbles_core::shortcuts::dispatch_key_event(self.ui.window_id(), &event) {
            "shortcut"
        } else if event.logical == LogicalKey::Named(NamedKey::Tab) {
            if pebbles_core::focus::focused_wants_tab() {
                let ki = if event.mods.shift { KeyInput::Outdent } else { KeyInput::Indent };
                self.ui.dispatch_key(ki);
                "editor-indent"
            } else {
                self.ui.focus_move(!event.mods.shift);
                "focus-move"
            }
        } else if matches!(event.logical, LogicalKey::Named(NamedKey::Enter | NamedKey::Space))
            && self.ui.dispatch_activate()
        {
            "activate"
        } else {
            "unhandled"
        };
        self.frame();
        stage
    }

    /// Deliver a raw key release: only the focused widget's `on_key_event` handler sees
    /// it (as in the shell). Then a frame.
    pub fn key_up(&mut self, event: pebbles_core::KeyEvent) {
        self.ui.make_current();
        self.ui.dispatch_key_event(&event);
        self.frame();
    }

    /// Wheel-scroll `delta` (logical px, +down) at `at`, then run a frame — like the
    /// shell: the pointer signal goes to `on_pointer_signal` listeners first, and only an
    /// unconsumed scroll moves the scroll view under the pointer. The spring keeps moving
    /// afterwards — follow with [`settle`](Self::settle) to land it.
    pub fn scroll(&mut self, at: Offset, delta: f64) {
        self.wheel(at, Offset::new(0.0, delta), pebbles_render::ScrollUnit::Pixels);
    }

    /// A wheel / trackpad scroll of `delta` (logical px, Flutter `scrollDelta` sign) at
    /// `at`, reported in `unit`, then a frame. Pointer-signal listeners first; an
    /// unconsumed delta scrolls the scroll view under the pointer per axis (Shift turns
    /// a vertical wheel horizontal, as the shell does).
    pub fn wheel(&mut self, at: Offset, delta: Offset, unit: pebbles_render::ScrollUnit) {
        self.ui.make_current();
        let signal = pebbles_render::PointerScrollEvent { position: at, global: at, delta, unit };
        if !self.ui.dispatch_pointer_signal(at, signal) {
            self.ui.dispatch_wheel(at, delta);
        }
        self.frame();
    }

    /// Press `button` at `at` (Listener `on_button_down`; a primary press also fires
    /// `on_pointer_down`), capturing the `on_pointer_move` listener under it, then a frame.
    /// Pair with [`pointer_move`](Self::pointer_move) / [`button_up`](Self::button_up).
    pub fn button_down(&mut self, at: Offset, button: pebbles_render::PointerButton) {
        use pebbles_render::{PointerButton, PointerEvent};
        self.ui.make_current();
        // A primary press on a scrollbar grabs it and captures the pointer (the shell's
        // order: the bar is above the content it scrolls).
        if button == PointerButton::Primary && self.buttons == 0 && self.ui.begin_scrollbar_drag(at) {
            self.buttons |= PointerEvent::bit(button);
            self.pointer_at = at;
            self.frame();
            return;
        }
        if self.buttons == 0 {
            self.move_target = self.ui.pointer_move_target_at(at);
        }
        // The shell blurs on a primary press BEFORE the raw listeners run, so a widget
        // that focuses itself in `on_button_down` keeps that focus.
        if button == PointerButton::Primary {
            pebbles_core::focus::set_focus(None);
        }
        self.buttons |= PointerEvent::bit(button);
        self.pointer_at = at;
        self.ui.dispatch_button_down(at, button, self.buttons);
        if button == PointerButton::Primary {
            let target = self.ui.pan_target_at(at);
            self.pan.press(target, at, pebbles_core::pan::MOUSE_PAN_SLOP);
            self.ui.dispatch_pointer_down(at);
        }
        self.frame();
    }

    /// Move the held pointer to `to`: the captured `on_pointer_move` listener gets it
    /// (local position, delta, held buttons), and hover listeners update. Then a frame.
    pub fn pointer_move(&mut self, to: Offset) {
        self.ui.make_current();
        // A scrollbar drag captures the pointer: the thumb follows, nothing else sees it.
        if self.ui.scrollbar_dragging() {
            self.ui.update_scrollbar_drag(to);
            self.pointer_at = to;
            self.frame();
            return;
        }
        if let Some(t) = self.move_target {
            self.ui.dispatch_pointer_move(t, to, self.pointer_at, self.buttons);
        }
        // The pan (once past the slop) follows the pointer wherever it goes until release.
        self.pan.moved(&mut self.ui, to);
        self.pointer_at = to;
        self.ui.dispatch_hover(to);
        self.frame();
    }

    /// Release `button` at `at` (Listener `on_button_up`; primary also `on_pointer_up`).
    pub fn button_up(&mut self, at: Offset, button: pebbles_render::PointerButton) {
        use pebbles_render::{PointerButton, PointerEvent};
        self.ui.make_current();
        if button == PointerButton::Primary && self.ui.scrollbar_dragging() {
            self.ui.end_scrollbar_drag();
            self.buttons &= !PointerEvent::bit(button);
            self.pointer_at = at;
            self.frame();
            return;
        }
        self.buttons &= !PointerEvent::bit(button);
        if self.buttons == 0 {
            self.move_target = None;
        }
        self.pointer_at = at;
        self.ui.dispatch_button_up(at, button, self.buttons);
        if button == PointerButton::Primary {
            self.pan.release(&mut self.ui, at);
            self.ui.dispatch_pointer_up(at);
        }
        self.frame();
    }

    /// Drag from `from` to `to` (select, pan, reorder), in the shell's order:
    /// press (pointer-down) → move → release (pan end, pointer-up). The pan starts
    /// at `from` only once the move travels past the mouse slop; a shorter "drag"
    /// is a click with a wobble and resolves as a tap.
    pub fn drag(&mut self, from: Offset, to: Offset) {
        self.drag_path(from, &[to]);
    }

    /// Like [`drag`](Self::drag) through every point of `path` (the last is the release).
    pub fn drag_path(&mut self, from: Offset, path: &[Offset]) {
        self.ui.make_current();
        let to = path.last().copied().unwrap_or(from);
        if self.ui.begin_scrollbar_drag(from) {
            for &p in path {
                self.ui.update_scrollbar_drag(p);
            }
            self.ui.end_scrollbar_drag();
            self.frame();
            return;
        }
        pebbles_core::focus::set_focus(None);
        let mut armed = self.ui.tap_target_at(from);
        let claimed = self.ui.begin_content_drag(from);
        let mut pan = pebbles_core::pan::PanGesture::default();
        pan.press(
            if claimed { None } else { self.ui.pan_target_at(from) },
            from,
            pebbles_core::pan::MOUSE_PAN_SLOP,
        );
        self.ui.dispatch_pointer_down(from);
        for &p in path {
            if pan.moved(&mut self.ui, p).crossed_slop
                && let Some(a) = armed.take()
            {
                self.ui.dispatch_tap_cancel(a);
            }
            if claimed {
                self.ui.update_content_drag(p);
            }
        }
        self.ui.end_content_drag(to);
        pan.release(&mut self.ui, to);
        self.ui.dispatch_pointer_up(to);
        if armed.is_some() && self.ui.tap_target_at(to) == armed {
            self.ui.dispatch_tap(to);
        } else if let Some(a) = armed {
            self.ui.dispatch_tap_cancel(a);
        }
        self.frame();
    }

    // ----- queries ---------------------------------------------------------

    /// Live element count (the reconciled widget tree).
    pub fn element_count(&self) -> usize {
        self.ui.element_count()
    }

    /// Live render-node count (the layout/paint tree) — the virtualization
    /// tripwire: it must track the viewport, not the content.
    pub fn render_node_count(&self) -> usize {
        self.ui.render_node_count()
    }

    /// The first render object of type `T`, if the tree has one.
    pub fn find<T: pebbles_render::RenderObject>(&self) -> Option<pebbles_render::RenderId> {
        self.ui.render_tree().find::<T>()
    }

    /// Every render object of type `T`, in insertion order.
    pub fn find_all<T: pebbles_render::RenderObject>(&self) -> Vec<pebbles_render::RenderId> {
        self.ui.render_tree().find_all::<T>()
    }

    /// Read a typed render object out of the tree.
    ///
    /// # Panics
    /// Panics if `id` is not a live node (a stale `RenderId`) or if its render object is
    /// not of type `T` (wrong-type downcast).
    pub fn object<T: pebbles_render::RenderObject>(&self, id: pebbles_render::RenderId) -> &T {
        self.ui
            .render_tree()
            .object_ref(id)
            .downcast_ref::<T>()
            .expect("render object is not of the requested type")
    }

    /// The laid-out size of a render node.
    ///
    /// # Panics
    /// Panics if `id` is not a live node (a stale `RenderId`).
    pub fn size_of(&self, id: pebbles_render::RenderId) -> Size {
        self.ui.render_tree().size_of(id)
    }

    /// The window-space layout rect of a render node (every ancestor's offset and transform applied) —
    /// what a test asserts a box against, without the GPU.
    ///
    /// # Panics
    /// Panics if `id` is not a live node (a stale `RenderId`).
    pub fn rect_of(&self, id: pebbles_render::RenderId) -> pebbles_foundation::Rect {
        self.ui.render_tree().absolute_rect(id)
    }

    // ----- resize / focus / accessibility ----------------------------------

    /// Re-layout the tree at a new window size — a real window resize / device
    /// rotation. Mirrors the [`window`](Self::window) builder followed by a settled
    /// [`draw`](Self::draw), so callers observe geometry at the new size.
    pub fn resize(&mut self, w: f64, h: f64) {
        self.window = Size::new(w, h);
        self.draw();
    }

    /// Move keyboard focus forward one stop — the harness analog of pressing Tab in
    /// the shell where nothing is a code editor (there, Tab traverses focus; a focused
    /// code editor would instead indent, which this deliberately does not model). With
    /// nothing focused yet this lands on the first focusable, matching the shell's
    /// `Ui::focus_move(true)` call for Tab.
    pub fn press_tab(&mut self) {
        self.ui.make_current();
        self.ui.focus_move(true);
        self.frame();
    }

    /// The accessibility (semantics) tree a screen reader sees: every
    /// [`SemanticsNode`](pebbles_render::SemanticsNode) with its role, label, and
    /// window-space bounds. The read side of what [`find_text`](Self::find_text) queries.
    pub fn semantics_tree(&self) -> Vec<pebbles_render::SemanticsNode> {
        self.ui.render_tree().semantics_tree()
    }

    /// Whether `text` is on screen — Flutter's `find.text`: true if any rendered
    /// `Text` / rich text paragraph's full content is exactly `text`, or any semantics
    /// node's accessible label is (a button's text, a labeled field).
    pub fn find_text(&self, text: &str) -> bool {
        self.find_paragraphs(text).next().is_some()
            || self.semantics_tree().iter().any(|n| n.props.label == text)
    }

    /// Every rendered text paragraph (`Text`, rich text) whose full content is exactly
    /// `text` — the render ids, e.g. to read their [`size_of`](Self::size_of).
    pub fn find_all_text(&self, text: &str) -> Vec<pebbles_render::RenderId> {
        self.find_paragraphs(text).collect()
    }

    fn find_paragraphs<'a>(&'a self, text: &'a str) -> impl Iterator<Item = pebbles_render::RenderId> + 'a {
        let tree = self.ui.render_tree();
        tree.find_all::<pebbles_render::RenderParagraph>().into_iter().filter(move |&id| {
            tree.object_ref(id)
                .downcast_ref::<pebbles_render::RenderParagraph>()
                .is_some_and(|p| p.text == text)
        })
    }

    /// Feed a run of text the way an IME commit does — compose it as preedit
    /// (underlined), clear the composition, then commit it as an insert: exactly the
    /// [`Preedit`](pebbles_core::KeyInput::Preedit) → `Preedit("")` →
    /// [`Insert`](pebbles_core::KeyInput::Insert) sequence the shell forwards from
    /// `Ime::Preedit` / `Ime::Commit`. Use this for CJK / dead-key input so the
    /// preedit path is exercised, not just a raw `key(Insert(..))`.
    pub fn ime(&mut self, text: &str) {
        self.key(pebbles_core::KeyInput::Preedit(text.to_string()));
        self.key(pebbles_core::KeyInput::Preedit(String::new()));
        self.key(pebbles_core::KeyInput::Insert(text.to_string()));
    }
}

/// `Ui::make_current` takes `&self`; keep the call in one place so `new` can run
/// it before the struct is assembled.
fn ui_make_current(ui: &Ui) {
    ui.make_current();
}

/// One headless secondary window opened through `pebbles_widgets::window::window(..)`.
pub struct TestWindow {
    pub id: pebbles_widgets::window::WindowId,
    pub title: String,
    /// Requested logical size (what the OS window would open at).
    pub size: (u32, u32),
    pub min_size: Option<(u32, u32)>,
    pub position: Option<(i32, i32)>,
    pub decorations: bool,
    /// The window it belongs to.
    pub owner: Option<pebbles_widgets::window::WindowId>,
    pub kind: pebbles_widgets::window::WindowKind,
    pub in_taskbar: bool,
    /// The window's own `Ui`, mounted exactly as the shell mounts it.
    pub harness: Harness,
    on_close: Option<std::rc::Rc<dyn Fn()>>,
}

/// Headless stand-in for the shell's secondary-window manager: drains the window queues
/// the way the desktop shell does each turn (open → a fresh `Ui` with the shell's root
/// wrapping; close → `on_close`, tree disposal, per-window state dropped; commands
/// recorded, `Focus` tracked) — so multi-window flows are testable without an OS window.
#[derive(Default)]
pub struct TestWindows {
    pub windows: Vec<TestWindow>,
    /// Every runtime command drained so far (title / focus / size / …), in order.
    pub commands: Vec<pebbles_widgets::window::WindowCommand>,
    /// The window last focused through `focus_window` (`MAIN_WINDOW` = 0 by default).
    pub focused: pebbles_widgets::window::WindowId,
}

impl TestWindows {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply queued open / close / command requests. Returns whether anything changed.
    pub fn pump(&mut self) -> bool {
        use pebbles_widgets::window as w;
        let mut changed = false;
        for spec in w::take_open_requests() {
            let most = (f64::from(spec.width), f64::from(spec.height));
            let mut harness = Harness::for_window().window(most.0, most.1);
            w::set_window_ui(spec.id, harness.ui.window_id());
            harness.mount_widget(spec.mount_root());
            let mut size = (spec.width, spec.height);
            if spec.fit_content {
                harness.draw();
                size = w::take_content_size(spec.id).unwrap_or(size);
                harness = harness.window(f64::from(size.0), f64::from(size.1));
            }
            let position = spec.place(size);
            let (x, y) = position.unwrap_or((0, 0));
            w::set_window_bounds(spec.id, w::WindowBounds { x, y, width: size.0, height: size.1 });
            self.focused = spec.id; // a new window takes focus
            self.windows.push(TestWindow {
                id: spec.id,
                title: spec.title,
                size,
                min_size: spec.min_size,
                position,
                decorations: spec.decorations,
                owner: spec.owner,
                kind: spec.kind,
                in_taskbar: spec.in_taskbar,
                harness,
                on_close: spec.on_close,
            });
            changed = true;
        }
        for id in w::take_close_requests() {
            if id == w::MAIN_WINDOW {
                self.quit();
            } else {
                self.close_now(id);
            }
            changed = true;
        }
        for cmd in w::take_window_commands() {
            match &cmd {
                w::WindowCommand::Focus(id) => self.focused = *id,
                w::WindowCommand::SetTitle(id, t) => {
                    if let Some(win) = self.windows.iter_mut().find(|x| x.id == *id) {
                        win.title = t.clone();
                    }
                }
                w::WindowCommand::SetSize(id, width, height) => {
                    if let Some(at) = self.windows.iter().position(|x| x.id == *id) {
                        let mut win = self.windows.remove(at);
                        win.size = (*width, *height);
                        win.harness = win.harness.window(f64::from(*width), f64::from(*height));
                        self.windows.insert(at, win);
                    }
                }
                _ => {}
            }
            self.commands.push(cmd);
            changed = true;
        }
        if self.focused != w::MAIN_WINDOW && !self.windows.iter().any(|x| x.id == self.focused) {
            self.focused = w::MAIN_WINDOW;
        }
        changed
    }

    /// The user clicks into the window `id` (also the main one, whose own harness gets the click from the test): `false` when another
    /// window blocks it, which comes to the front instead.
    pub fn click_into(&mut self, id: pebbles_widgets::window::WindowId, at: Option<Offset>) -> bool {
        if let Some(by) = pebbles_widgets::window::blocked_by(id) {
            self.focused = by;
            return false;
        }
        self.focused = id;
        if let (Some(at), Some(win)) = (at, self.get(id)) {
            win.harness.ui.make_current();
            win.harness.click(at);
        }
        true
    }

    /// The user clicked the window's OS close control: its `on_close_requested` decides. A blocked window stays.
    pub fn request_close(&mut self, id: pebbles_widgets::window::WindowId) {
        if let Some(by) = pebbles_widgets::window::blocked_by(id) {
            self.focused = by;
            return;
        }
        if pebbles_widgets::window::close_requested(id) {
            self.close_now(id);
        }
    }

    /// The app quit: every secondary window closes (as the shell's `exiting`).
    pub fn quit(&mut self) {
        let ids: Vec<_> = self.windows.iter().map(|x| x.id).collect();
        for id in ids {
            self.close_now(id);
        }
    }

    fn close_now(&mut self, id: pebbles_widgets::window::WindowId) {
        use pebbles_widgets::window as w;
        // What belongs to it goes first.
        for owned in w::owned_windows(id) {
            self.close_now(owned);
        }
        if let Some(i) = self.windows.iter().position(|x| x.id == id) {
            let mut win = self.windows.remove(i);
            win.harness.ui.make_current();
            if let Some(f) = win.on_close.take() {
                f();
            }
            let ui_window = win.harness.ui.window_id();
            drop(win); // disposes the tree
            w::drop_window_state(ui_window);
        }
        w::window_closed(id);
    }

    /// The open window `id`.
    pub fn get(&mut self, id: pebbles_widgets::window::WindowId) -> Option<&mut TestWindow> {
        self.windows.iter_mut().find(|x| x.id == id)
    }

    /// The open window titled `title`.
    pub fn by_title(&mut self, title: &str) -> Option<&mut TestWindow> {
        self.windows.iter_mut().find(|x| x.title == title)
    }
}

#[cfg(test)]
mod tests {
    //! The harness asserting things about ITSELF (§3 blocker): a mounted tree draws
    //! and settles, `click` / `key` / `scroll` actually reach the mounted widgets, and
    //! an oscillating tree makes `draw()` panic loudly instead of hanging. Without
    //! this, nothing proved the harness plumbs input or catches non-settling layout —
    //! the reason the suite under-adopted it.

    use std::cell::{Cell, RefCell};

    use pebbles_core::{IntoWidget, KeyInput, RenderWidget, Signal, component, create_signal};
    use pebbles_foundation::{Offset, Size, palette};
    use pebbles_render::{BoxConstraints, LayoutCx, PaintCx, RenderObject};
    use pebbles_widgets::{
        ScrollController, button, column, container, gesture_detector, span, text, text_field, text_rich,
        use_scroll_controller,
    };

    use super::Harness;

    // ----- draw settles ----------------------------------------------------

    fn plain() -> impl IntoWidget {
        container().width(100.0).height(40.0).child(text("hi"))
    }

    #[test]
    fn draw_settles_and_builds_a_tree() {
        let mut h = Harness::new();
        h.mount(plain);
        h.draw(); // must return (settle), not panic
        assert!(h.element_count() > 0, "a mounted tree has live elements");
    }

    #[test]
    fn rect_of_and_scene_op_bounds_report_the_box_and_its_ink() {
        let mut h = Harness::new().window(200.0, 100.0);
        h.mount(|| {
            pebbles_widgets::align(
                pebbles_foundation::Alignment::TOP_LEFT,
                container()
                    .width(100.0)
                    .height(40.0)
                    .decoration(pebbles_render::BoxDecoration::new().color(palette::RED)),
            )
        });
        let scene = h.draw();
        let id = h.find::<pebbles_render::RenderDecoratedBox>().expect("the decorated box");
        let r = h.rect_of(id);
        assert_eq!((r.width(), r.height()), (100.0, 40.0));
        let fills: Vec<_> = super::scene_op_bounds(&scene).into_iter().filter(|o| o.kind == "fill").collect();
        assert!(fills.iter().any(|o| o.rect == r), "the red fill covers the box: {fills:?} vs {r:?}");
    }

    // ----- layout_builder sees its size headless --------------------------

    thread_local! {
        static SEEN: Cell<f64> = const { Cell::new(0.0) };
    }

    fn sized_probe() -> impl IntoWidget {
        pebbles_widgets::layout_builder(|size| {
            SEEN.with(|s| s.set(size.width));
            container().height(20.0)
        })
    }

    /// Regression: the harness never published `use_bounds` rects after layout (only the
    /// shell did), so `layout_builder` built against `Size::ZERO` in every headless render.
    #[test]
    fn layout_builder_sees_its_laid_out_size() {
        SEEN.with(|s| s.set(0.0));
        let mut h = Harness::new();
        h.mount(sized_probe);
        h.draw();
        assert_eq!(SEEN.with(Cell::get), super::DEFAULT_WINDOW.width, "builder got the window width");
    }

    fn scaled_probe() -> impl IntoWidget {
        pebbles_widgets::Transform::scale(
            0.5,
            pebbles_widgets::sized_box(pebbles_widgets::layout_builder(|size| {
                SEEN.with(|s| s.set(size.width));
                container().height(20.0)
            }))
            .width(300.0),
        )
    }

    /// Flutter's `LayoutBuilder` gets the room in its own units: a scaled (zoomed) parent does not change it.
    #[test]
    fn layout_builder_sees_its_own_size_under_a_scale() {
        SEEN.with(|s| s.set(0.0));
        let mut h = Harness::new();
        h.mount_widget(pebbles_widgets::align(
            pebbles_foundation::Alignment::TOP_LEFT,
            component(scaled_probe).into_widget(),
        ));
        h.draw();
        assert_eq!(SEEN.with(Cell::get), 300.0);
    }

    // ----- a hover-delayed tooltip opens headless -------------------------

    fn tooltip_probe() -> impl IntoWidget {
        pebbles_widgets::tooltip("Hint", button("Hover"))
    }

    /// Regression: hover enter/exit went only to the innermost hover listener, so a tooltip
    /// around a (hover-aware) button never armed its delay. Flutter's MouseTracker notifies
    /// every region under the pointer.
    #[test]
    fn hover_then_settle_opens_a_tooltip() {
        let mut h = Harness::new();
        h.mount(tooltip_probe);
        h.draw();
        h.hover(Offset::new(20.0, 15.0));
        h.settle();
        assert!(pebbles_widgets::overlay::passive_is_open(), "tooltip chip shown after its hover delay");
    }

    /// Flutter's `Tooltip` exposes its message as the trigger's semantics tooltip, so a
    /// screen reader announces it without hovering: the button node carries it as its
    /// description (label unchanged).
    #[test]
    fn tooltip_message_is_the_trigger_description() {
        let mut h = Harness::new();
        h.mount(tooltip_probe);
        h.draw();
        let tree = h.semantics_tree();
        let trigger = tree.iter().find(|n| n.props.label == "Hover").expect("the trigger button node");
        assert_eq!(trigger.props.description.as_deref(), Some("Hint"));
        assert!(tree.iter().all(|n| n.props.label != "Hint"), "no extra node for the message");
    }

    fn bare_tooltip_probe() -> impl IntoWidget {
        pebbles_widgets::tooltip("Info", pebbles_widgets::gap_w(24.0))
    }

    /// A trigger with no semantics of its own still exposes the message.
    #[test]
    fn tooltip_on_a_non_semantic_child_gets_its_own_node() {
        let mut h = Harness::new();
        h.mount(bare_tooltip_probe);
        h.draw();
        let tree = h.semantics_tree();
        assert!(tree.iter().any(|n| n.props.description.as_deref() == Some("Info")), "{tree:?}");
    }

    // ----- autofocus is deterministic across harnesses ---------------------

    fn autofocus_probe() -> impl IntoWidget {
        button("First").autofocus()
    }

    #[test]
    fn autofocus_fires_in_a_fresh_harness_after_another_one() {
        for _ in 0..2 {
            let mut h = Harness::new();
            h.mount(autofocus_probe);
            h.settle();
            h.draw();
            let win = h.ui.window_id();
            assert!(
                pebbles_core::focus::focused_element_ffi(win).is_some(),
                "the autofocus button holds focus in every harness"
            );
        }
    }

    // ----- click reaches a widget -----------------------------------------

    thread_local! {
        static TAPS: Cell<u32> = const { Cell::new(0) };
    }

    fn tap_probe() -> impl IntoWidget {
        gesture_detector(container().width(120.0).height(120.0).color(palette::BLUE))
            .on_tap(|| TAPS.with(|t| t.set(t.get() + 1)))
    }

    #[test]
    fn click_reaches_the_mounted_widget() {
        TAPS.with(|t| t.set(0));
        let mut h = Harness::new();
        h.mount(tap_probe);
        h.draw();
        h.click(Offset::new(20.0, 20.0));
        assert_eq!(TAPS.with(Cell::get), 1, "a click dispatched through the harness reaches on_tap");
    }

    // ----- key reaches the focused editor ---------------------------------

    thread_local! {
        static KEY_VAL: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    }

    fn key_bound() -> Signal<String> {
        KEY_VAL.with(|c| {
            let mut c = c.borrow_mut();
            if c.is_none() {
                *c = Some(create_signal(String::new()));
            }
            c.unwrap()
        })
    }

    fn key_probe() -> impl IntoWidget {
        text_field().bind(key_bound()).autofocus().width(200.0)
    }

    #[test]
    fn key_reaches_the_focused_editor() {
        KEY_VAL.with(|c| *c.borrow_mut() = None);
        let mut h = Harness::new();
        h.mount(|| component(key_probe));
        h.draw(); // autofocus lands
        h.key(KeyInput::Insert("x".into()));
        assert_eq!(key_bound().get(), "x", "a key dispatched through the harness reaches the editor");
    }

    // ----- a dialog takes keyboard focus from the page and gives it back -----

    thread_local! {
        static PAGE_VAL: RefCell<Option<(Signal<String>, Signal<String>)>> = const { RefCell::new(None) };
    }

    fn page_and_dialog_vals() -> (Signal<String>, Signal<String>) {
        PAGE_VAL.with(|c| {
            *c.borrow_mut()
                .get_or_insert_with(|| (create_signal(String::new()), create_signal(String::new())))
        })
    }

    fn page_probe() -> impl IntoWidget {
        text_field().bind(page_and_dialog_vals().0).autofocus().width(200.0)
    }

    fn open_field_dialog() {
        pebbles_widgets::dialog(
            text_field().bind(page_and_dialog_vals().1).placeholder("dialog field").autofocus(),
        )
        .open();
    }

    #[test]
    fn a_dialog_autofocus_takes_focus_from_the_page_and_closing_restores_it() {
        PAGE_VAL.with(|c| *c.borrow_mut() = None);
        let (page, dlg) = page_and_dialog_vals();
        let mut h = Harness::new();
        h.mount(|| component(page_probe));
        h.draw();
        h.key(KeyInput::Insert("a".into()));
        assert_eq!(page.get(), "a", "the page field starts focused");
        open_field_dialog();
        h.frames(2);
        h.key(KeyInput::Insert("b".into()));
        assert_eq!((page.get().as_str(), dlg.get().as_str()), ("a", "b"), "the dialog field took focus");
        pebbles_widgets::close_dialog(0);
        h.frames(2);
        h.key(KeyInput::Insert("c".into()));
        assert_eq!(page.get(), "ac", "closing the dialog restores focus to the page field");
    }

    /// A bare key-handling node (like a code editor: `register_code_editor`, no
    /// `register`) that focuses itself on mount and appends keys to the page signal.
    fn editor_only_probe() -> impl IntoWidget {
        let node = pebbles_core::create_focus();
        let page = page_and_dialog_vals().0;
        node.register_code_editor(std::rc::Rc::new(move |k| {
            if let KeyInput::Insert(t) = k {
                page.update(|p| p.push_str(&t));
            }
        }));
        let first = create_signal(true);
        if first.peek() {
            first.set(false);
            node.request_focus();
        }
        container().width(200.0).height(40.0)
    }

    #[test]
    fn closing_a_dialog_restores_focus_to_a_code_editor_node() {
        PAGE_VAL.with(|c| *c.borrow_mut() = None);
        let (page, dlg) = page_and_dialog_vals();
        let mut h = Harness::new();
        h.mount(|| component(editor_only_probe));
        h.draw();
        h.key(KeyInput::Insert("a".into()));
        assert_eq!(page.get(), "a", "the editor starts focused");
        open_field_dialog();
        h.frames(2);
        h.key(KeyInput::Insert("b".into()));
        assert_eq!((page.get().as_str(), dlg.get().as_str()), ("a", "b"), "the dialog field took focus");
        pebbles_widgets::close_dialog(0);
        h.frames(2);
        h.key(KeyInput::Insert("c".into()));
        assert_eq!(page.get(), "ac", "closing the dialog restores focus to the editor");
    }

    #[test]
    fn clicking_a_dialog_field_takes_focus_from_the_page() {
        PAGE_VAL.with(|c| *c.borrow_mut() = None);
        let (page, dlg) = page_and_dialog_vals();
        let mut h = Harness::new();
        h.mount(|| component(page_probe));
        h.draw();
        open_field_dialog();
        h.frames(2);
        // Drop focus (the harness click used to leave it wherever it was), then click
        // into the dialog's field: the press must focus it, as the shell's does.
        pebbles_core::focus::set_focus(None);
        let n =
            h.semantics_tree().into_iter().find(|n| n.props.label == "dialog field").expect("dialog field");
        let at = Offset::new((n.bounds.x0 + n.bounds.x1) / 2.0, (n.bounds.y0 + n.bounds.y1) / 2.0);
        h.click(at);
        h.key(KeyInput::Insert("q".into()));
        assert_eq!(
            (page.get().as_str(), dlg.get().as_str()),
            ("", "q"),
            "the click moved key input into the dialog"
        );
    }

    // ----- scroll reaches a scrollable ------------------------------------

    thread_local! {
        static SCROLL: RefCell<Option<ScrollController>> = const { RefCell::new(None) };
    }

    fn scroll_probe() -> impl IntoWidget {
        let ctrl = use_scroll_controller();
        SCROLL.with(|c| {
            if c.borrow().is_none() {
                *c.borrow_mut() = Some(ctrl);
            }
        });
        container().height(200.0).child(
            pebbles_widgets::ListView::builder(200, 40.0, |i| text(format!("row {i}"))).controller(ctrl),
        )
    }

    #[test]
    fn scroll_reaches_the_scrollable() {
        SCROLL.with(|c| *c.borrow_mut() = None);
        let mut h = Harness::new();
        h.mount(|| component(scroll_probe));
        h.draw();
        h.scroll(Offset::new(100.0, 100.0), 500.0);
        h.settle();
        let offset = SCROLL.with(|c| c.borrow().as_ref().map(ScrollController::offset).unwrap_or(0.0));
        assert!(offset > 0.0, "a scroll dispatched through the harness moves the scrollable, got {offset}");
    }

    // ----- oscillation panics loudly --------------------------------------

    /// A leaf render object that requests a corrective relayout on EVERY paint — it
    /// never settles, so the harness's bounded settle loop must give up and panic.
    struct AlwaysCorrective;

    impl RenderObject for AlwaysCorrective {
        fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
            constraints.constrain(Size::new(20.0, 20.0))
        }
        fn paint(&self, cx: &mut PaintCx<'_>, _offset: Offset) {
            cx.request_relayout();
        }
    }

    #[derive(Clone)]
    struct Oscillator;

    impl RenderWidget for Oscillator {
        fn create_render_object(&self) -> Box<dyn RenderObject> {
            Box::new(AlwaysCorrective)
        }
        fn update_render_object(&self, _object: &mut dyn RenderObject) {}
    }

    pebbles_core::render_widget!(Oscillator);

    #[test]
    #[should_panic(expected = "oscillating")]
    fn oscillating_layout_panics_instead_of_hanging() {
        let mut h = Harness::new();
        h.mount_widget(Oscillator);
        h.draw(); // never settles → bounded loop panics
    }

    // ----- resize re-lays-out at the new size ------------------------------

    #[test]
    fn resize_relays_out_at_the_new_window_size() {
        let mut h = Harness::new();
        h.mount(plain);
        h.draw();
        h.resize(320.0, 240.0);
        assert_eq!(h.window, Size::new(320.0, 240.0), "resize updates the window size");
        assert!(h.element_count() > 0, "the tree survives a resize + re-layout");
    }

    // ----- semantics / find_text -------------------------------------------

    fn labeled_button() -> impl IntoWidget {
        button("Save")
    }

    #[test]
    fn semantics_tree_exposes_labels_and_find_text_matches() {
        let mut h = Harness::new();
        h.mount(|| component(labeled_button));
        h.draw();
        assert!(!h.semantics_tree().is_empty(), "a mounted button produces a semantics node");
        assert!(h.find_text("Save"), "find_text matches the button's accessible label");
        assert!(!h.find_text("Cancel"), "find_text does not match an absent label");
    }

    fn plain_and_rich_text() -> impl IntoWidget {
        column(vec![
            text("Hello world").into_widget(),
            text_rich(vec![span("Rich "), span("text")]).into_widget(),
        ])
    }

    #[test]
    fn find_text_matches_plain_rendered_text_like_flutter() {
        // Regression: find_text only matched accessibility labels, so a plain `text()`
        // was invisible to it.
        let mut h = Harness::new();
        h.mount(|| component(plain_and_rich_text));
        h.draw();
        assert!(h.find_text("Hello world"), "plain Text content");
        assert!(h.find_text("Rich text"), "RichText full content");
        assert!(!h.find_text("Hello"), "exact match, not substring");
        assert_eq!(h.find_all_text("Hello world").len(), 1);
    }

    // ----- press_tab moves focus -------------------------------------------

    thread_local! {
        static TAB_VAL: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    }

    fn tab_bound() -> Signal<String> {
        TAB_VAL.with(|c| {
            let mut c = c.borrow_mut();
            if c.is_none() {
                *c = Some(create_signal(String::new()));
            }
            c.unwrap()
        })
    }

    fn tab_probe() -> impl IntoWidget {
        // No autofocus: focus is empty until press_tab lands it on this field.
        text_field().bind(tab_bound()).width(200.0)
    }

    #[test]
    fn press_tab_moves_focus_onto_the_first_field() {
        TAB_VAL.with(|c| *c.borrow_mut() = None);
        let mut h = Harness::new();
        h.mount(|| component(tab_probe));
        h.draw(); // nothing focused yet
        h.press_tab(); // focus lands on the first focusable
        h.key(KeyInput::Insert("z".into()));
        assert_eq!(tab_bound().get(), "z", "press_tab focused the field, so typing reaches it");
    }

    // ----- ime feeds the preedit → commit path -----------------------------

    thread_local! {
        static IME_VAL: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    }

    fn ime_bound() -> Signal<String> {
        IME_VAL.with(|c| {
            let mut c = c.borrow_mut();
            if c.is_none() {
                *c = Some(create_signal(String::new()));
            }
            c.unwrap()
        })
    }

    fn ime_probe() -> impl IntoWidget {
        text_field().bind(ime_bound()).autofocus().width(200.0)
    }

    #[test]
    fn ime_commits_composed_text_into_the_editor() {
        IME_VAL.with(|c| *c.borrow_mut() = None);
        let mut h = Harness::new();
        h.mount(|| component(ime_probe));
        h.draw(); // autofocus lands
        h.ime("あ");
        assert_eq!(ime_bound().get(), "あ", "ime() composes then commits the text into the field");
    }

    // ----- raw key events (Focus.onKeyEvent) -------------------------------

    thread_local! {
        static RAW_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// A focusable that consumes PageUp/PageDown (down and up) and ignores the rest.
    fn raw_key_probe() -> impl IntoWidget {
        use pebbles_core::keyboard::NamedKey;
        use pebbles_core::{KeyEventResult, LogicalKey};
        let node = pebbles_core::create_focus();
        node.register(std::rc::Rc::new(|| {}), None, true);
        node.on_key_event(std::rc::Rc::new(|e| {
            RAW_LOG.with(|l| l.borrow_mut().push(format!("{:?} {:?}", e.kind, e.logical)));
            match e.logical {
                LogicalKey::Named(NamedKey::PageUp | NamedKey::PageDown) => KeyEventResult::Handled,
                _ => KeyEventResult::Ignored,
            }
        }));
        container().width(50.0).height(50.0)
    }

    /// Regression (Gravel terminal): a focused widget had no way to see raw keys —
    /// PageUp/PageDown/Insert/F-keys never reached it, only the editing-intent subset.
    #[test]
    fn focused_widget_receives_raw_key_events_first() {
        use pebbles_core::keyboard::NamedKey;
        use pebbles_core::{KeyEvent, KeyEventKind, KeyEventResult, LogicalKey, PhysicalKey};
        RAW_LOG.with(|l| l.borrow_mut().clear());
        let mut h = Harness::new();
        h.mount(raw_key_probe);
        h.draw();
        let page_up = KeyEvent::down(LogicalKey::Named(NamedKey::PageUp), PhysicalKey::new("PageUp"));
        assert_eq!(h.ui.dispatch_key_event(&page_up), KeyEventResult::Handled);
        let up = KeyEvent { kind: KeyEventKind::Up, ..page_up };
        assert_eq!(h.ui.dispatch_key_event(&up), KeyEventResult::Handled);
        let f5 = KeyEvent::down(LogicalKey::Named(NamedKey::F(5)), PhysicalKey::new("F5"));
        assert_eq!(h.ui.dispatch_key_event(&f5), KeyEventResult::Ignored, "ignored keys fall through");
        RAW_LOG.with(|l| {
            assert_eq!(
                *l.borrow(),
                ["Down Named(PageUp)", "Up Named(PageUp)", "Down Named(F(5))"].map(String::from).to_vec()
            )
        });
        // Nothing focused → nothing to offer the event to.
        pebbles_core::focus::set_focus(None);
        assert_eq!(h.ui.dispatch_key_event(&f5), KeyEventResult::Ignored);
    }

    // ----- physical shortcuts ---------------------------------------------

    thread_local! {
        static TOGGLES: Cell<u32> = const { Cell::new(0) };
    }

    fn physical_shortcut_probe() -> impl IntoWidget {
        pebbles_core::create_shortcut(pebbles_core::Shortcut::physical("Ctrl+Shift+`"), || {
            TOGGLES.with(|t| t.set(t.get() + 1));
        });
        container().width(10.0).height(10.0)
    }

    /// Regression (Gravel terminal toggle): Ctrl+Shift+` only matched layouts whose
    /// Backquote key produces '`'. A physical binding matches the key position on any
    /// layout; the logical character is irrelevant.
    #[test]
    fn physical_shortcut_matches_on_any_layout() {
        use pebbles_core::{KeyEvent, LogicalKey, Mods, PhysicalKey};
        TOGGLES.with(|t| t.set(0));
        let mut h = Harness::new();
        h.mount(physical_shortcut_probe);
        h.draw();
        let window = h.ui.window_id();
        let cs = Mods { ctrl: true, shift: true, ..Default::default() };
        // US: '~' (shifted backquote); German: dead '^'; French: '²'.
        for logical in [LogicalKey::char("~"), LogicalKey::Dead(Some('^')), LogicalKey::char("²")] {
            let e = KeyEvent { mods: cs, ..KeyEvent::down(logical, PhysicalKey::new("Backquote")) };
            assert!(pebbles_core::shortcuts::dispatch_key_event(window, &e));
        }
        assert_eq!(TOGGLES.with(Cell::get), 3);
        // Wrong modifiers or another key position never match.
        let plain = KeyEvent::down(LogicalKey::char("`"), PhysicalKey::new("Backquote"));
        assert!(!pebbles_core::shortcuts::dispatch_key_event(window, &plain));
        let other =
            KeyEvent { mods: cs, ..KeyEvent::down(LogicalKey::char("`"), PhysicalKey::new("IntlBackslash")) };
        assert!(!pebbles_core::shortcuts::dispatch_key_event(window, &other));
        assert_eq!(TOGGLES.with(Cell::get), 3);
    }

    // ----- Listener-style pointer callbacks -------------------------------

    thread_local! {
        static PTR_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn ptr_log(s: String) {
        PTR_LOG.with(|l| l.borrow_mut().push(s));
    }

    /// A 400-px scroll view whose second child (at y = 300 in content) is a 100×100
    /// listener that consumes wheel scrolls and logs raw pointer events locally.
    fn pointer_probe() -> impl IntoWidget {
        use pebbles_core::action_event;
        let pad = container().height(300.0);
        let target = gesture_detector(container().width(100.0).height(100.0))
            .on_pointer_signal(|e| {
                ptr_log(format!("signal {:?} at {:?}", e.delta, e.position));
                true
            })
            .on_button_down(action_event(|e| {
                ptr_log(format!("down {:?} {} at {:?}", e.button, e.buttons, e.position))
            }))
            .on_button_up(action_event(|e| ptr_log(format!("up {:?} {}", e.button, e.buttons))))
            .on_pointer_move(action_event(|e| {
                ptr_log(format!("move {:?} d{:?} b{}", e.position, e.delta, e.buttons))
            }))
            .on_pointer_hover(action_event(|e| ptr_log(format!("hover {:?}", e.position))));
        let tail = container().height(2000.0);
        container().height(400.0).child(pebbles_widgets::scroll_view(
            column(vec![pad.into_widget(), target.into_widget(), tail.into_widget()])
                .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start),
        ))
    }

    /// Regression (Gravel terminal): no wheel callback — a terminal could not scroll its
    /// own scrollback nor stop the page behind from scrolling; hover moves reported
    /// window coordinates; only the primary button reached on_pointer_down.
    #[test]
    fn pointer_signal_consumes_wheel_and_listener_events_are_local() {
        use pebbles_render::PointerButton;
        PTR_LOG.with(|l| l.borrow_mut().clear());
        let mut h = Harness::new();
        h.mount(pointer_probe);
        h.draw();
        let scroll = h.find::<pebbles_render::RenderScroll>().expect("scroll view");
        let offset = |h: &Harness| h.object::<pebbles_render::RenderScroll>(scroll).offset;

        // Over the listener: consumed — the scroll view stays put.
        h.scroll(Offset::new(10.0, 310.0), 40.0);
        h.settle();
        assert_eq!(offset(&h), 0.0, "a consuming pointer-signal handler stops the scroll");
        // Elsewhere: the scroll view scrolls as before.
        h.scroll(Offset::new(10.0, 100.0), 40.0);
        h.settle();
        assert!(offset(&h) > 0.0, "unclaimed wheel still scrolls");

        PTR_LOG.with(|l| l.borrow_mut().clear());
        let top = 300.0 - offset(&h);
        h.hover(Offset::new(20.0, top + 30.0));
        h.button_down(Offset::new(20.0, top + 30.0), PointerButton::Secondary);
        h.pointer_move(Offset::new(150.0, top + 35.0)); // leaves the box: still captured
        h.button_up(Offset::new(150.0, top + 35.0), PointerButton::Secondary);
        let log = PTR_LOG.with(|l| l.borrow().clone());
        assert_eq!(log[0], "hover Vec2 { x: 20.0, y: 30.0 }", "{log:?}");
        assert_eq!(log[1], "down Secondary 2 at Vec2 { x: 20.0, y: 30.0 }", "{log:?}");
        assert_eq!(log[2], "move Vec2 { x: 150.0, y: 35.0 } dVec2 { x: 130.0, y: 5.0 } b2", "{log:?}");
        assert!(!log.iter().any(|e| e.starts_with("up")), "release off the box isn't its up: {log:?}");
    }

    thread_local! {
        static BEHIND: Cell<u32> = const { Cell::new(0) };
    }

    /// A wheel-consuming listener filling the window (an editor) with, stacked on top,
    /// either a scrollable panel or a plain opaque panel (a dialog).
    fn stacked_wheel_probe(scrollable_top: bool) -> impl IntoWidget {
        use pebbles_widgets::{Positioned, stack};
        let behind = gesture_detector(container().width(400.0).height(400.0)).on_pointer_signal(|_| {
            BEHIND.with(|b| b.set(b.get() + 1));
            true
        });
        let top: pebbles_core::AnyWidget = if scrollable_top {
            container()
                .width(200.0)
                .height(200.0)
                .child(pebbles_widgets::scroll_view(container().height(2000.0)))
                .into_widget()
        } else {
            gesture_detector(container().width(200.0).height(200.0)).on_tap(|| {}).into_widget()
        };
        stack(vec![behind.into_widget(), Positioned::new(top).left(100.0).top(100.0).into_widget()])
    }

    /// Regression (Gravel): a wheel over a dialog scrolled the code editor behind it,
    /// because the pointer-signal pass offered the wheel to every listener under the
    /// pointer, including ones painted BEHIND the topmost content. Like the browser and
    /// Flutter, the wheel goes to the topmost target under the pointer and its ancestors.
    #[test]
    fn wheel_over_a_panel_never_reaches_a_listener_painted_behind_it() {
        // A scrollable panel on top: it scrolls; the listener behind never hears it.
        BEHIND.with(|b| b.set(0));
        let mut h = Harness::new();
        h.mount(|| stacked_wheel_probe(true));
        h.draw();
        let scroll = h.find::<pebbles_render::RenderScroll>().expect("scroll view");
        h.scroll(Offset::new(150.0, 150.0), 40.0);
        h.settle();
        assert!(h.object::<pebbles_render::RenderScroll>(scroll).offset > 0.0, "the panel scrolls");
        assert_eq!(BEHIND.with(Cell::get), 0, "the listener behind the panel got the wheel");

        // An opaque, non-scrollable panel on top: nothing behind it scrolls either.
        BEHIND.with(|b| b.set(0));
        let mut h = Harness::new();
        h.mount(|| stacked_wheel_probe(false));
        h.draw();
        h.scroll(Offset::new(150.0, 150.0), 40.0);
        assert_eq!(BEHIND.with(Cell::get), 0, "the wheel fell through the panel");

        // Outside the panel the listener still gets it.
        h.scroll(Offset::new(20.0, 20.0), 40.0);
        assert_eq!(BEHIND.with(Cell::get), 1, "uncovered area still delivers the wheel");
    }

    // ----- press(): chords through the full key routing --------------------

    thread_local! {
        static PALETTE: Cell<u32> = const { Cell::new(0) };
    }

    fn chord_probe() -> impl IntoWidget {
        pebbles_core::create_shortcut("Ctrl+Shift+K", || PALETTE.with(|p| p.set(p.get() + 1)));
        raw_key_probe()
    }

    /// `press` runs the shell's routing: the focused raw handler first (PageUp handled),
    /// ignored keys continue to app shortcuts, and releases reach the raw handler only.
    #[test]
    fn press_routes_chords_like_the_shell() {
        RAW_LOG.with(|l| l.borrow_mut().clear());
        PALETTE.with(|p| p.set(0));
        let mut h = Harness::new();
        h.mount(chord_probe);
        h.draw();
        h.press("PageUp");
        h.press("Ctrl+Shift+K");
        assert_eq!(PALETTE.with(Cell::get), 1, "ignored by the raw handler → app shortcut");
        RAW_LOG.with(|l| {
            assert_eq!(
                *l.borrow(),
                ["Down Named(PageUp)", "Up Named(PageUp)", "Down Character(\"K\")", "Up Character(\"K\")"]
                    .map(String::from)
                    .to_vec()
            )
        });
        let ev = pebbles_core::shortcuts::chord_event("F5").unwrap();
        assert_eq!(h.key_down(ev), "unhandled");
    }

    // ----- draw()/settle() deliver background tasks ------------------------

    thread_local! {
        static LOADED: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    }

    fn task_probe() -> impl IntoWidget {
        let value = create_signal(String::from("loading"));
        LOADED.with(|l| *l.borrow_mut() = Some(value));
        pebbles_core::on_mount(move || {
            pebbles_core::spawn(
                || {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    String::from("done")
                },
                move |v| value.set(v),
            );
        });
        text(value.get())
    }

    /// Regression: tests had to loop `task::pump()` by hand — no harness frame delivered
    /// finished `spawn` work, so a resource-backed widget stayed "loading" headless.
    #[test]
    fn frames_deliver_finished_background_tasks() {
        let mut h = Harness::new();
        h.mount(task_probe);
        h.draw();
        assert!(h.find_text("loading"));
        // The worker finishes in real time; the next frame delivers it, no manual pump.
        std::thread::sleep(std::time::Duration::from_millis(300));
        h.draw();
        h.draw(); // the delivered signal write re-renders
        assert_eq!(LOADED.with(|l| l.borrow().unwrap().get()), "done");
        assert!(h.find_text("done"), "the delivered value re-rendered");
        // Nothing left in flight.
        assert!(h.wait_for_tasks(std::time::Duration::from_secs(5)));
    }

    // ----- gesture order + pan slop (Flutter's gesture arena) ---------------

    thread_local! {
        static GESTURES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn gesture_log(s: String) {
        GESTURES.with(|l| l.borrow_mut().push(s));
    }

    fn take_gestures() -> Vec<String> {
        GESTURES.with(|l| std::mem::take(&mut *l.borrow_mut()))
    }

    /// A 200×200 box that logs every primary gesture callback (local positions).
    fn gesture_probe() -> impl IntoWidget {
        use pebbles_core::action_event;
        let p = |e: pebbles_render::PointerEvent| format!("{},{}", e.position.x, e.position.y);
        gesture_detector(container().width(200.0).height(200.0))
            .on_pointer_down(action_event(move |e| gesture_log(format!("down {}", p(e)))))
            .on_pointer_up(action_event(move |e| gesture_log(format!("up {}", p(e)))))
            .on_tap(|| gesture_log("tap".into()))
            .on_tap_cancel(|| gesture_log("tap-cancel".into()))
            .on_double_tap(|| gesture_log("double-tap".into()))
            .on_pan_start(action_event(move |e| gesture_log(format!("pan-start {}", p(e)))))
            .on_pan_update(action_event(move |e| gesture_log(format!("pan-update {}", p(e)))))
            .on_pan_end(|| gesture_log("pan-end".into()))
    }

    fn gesture_harness() -> Harness {
        let mut h = Harness::new();
        h.mount(gesture_probe);
        h.draw();
        take_gestures();
        h
    }

    /// Regression (gravel-bugs sweep): `click` fired the tap BEFORE pointer-up and
    /// sent a pan start/end on every click. The shell order is down → up → tap.
    #[test]
    fn click_is_down_up_tap_with_no_pan() {
        let mut h = gesture_harness();
        h.click(Offset::new(50.0, 50.0));
        assert_eq!(take_gestures(), ["down 50,50", "up 50,50", "tap"]);
    }

    /// Regression: `double_click` skipped the first click. The shell delivers two
    /// full clicks, the second resolving as the double tap.
    #[test]
    fn double_click_is_two_clicks_the_second_a_double_tap() {
        let mut h = gesture_harness();
        h.double_click(Offset::new(50.0, 50.0));
        assert_eq!(
            take_gestures(),
            ["down 50,50", "up 50,50", "tap", "down 50,50", "up 50,50", "double-tap"]
        );
    }

    /// A click with an ordinary 2 px hand wobble is a tap — no pan at all.
    #[test]
    fn wobbly_click_is_a_tap_not_a_pan() {
        let mut h = gesture_harness();
        h.drag(Offset::new(50.0, 50.0), Offset::new(52.0, 51.0));
        assert_eq!(take_gestures(), ["down 50,50", "up 52,51", "tap"]);
    }

    /// Past the slop the press becomes a pan that starts at the PRESS point and
    /// carries the accumulated delta; the pending tap is cancelled, so releasing
    /// after a long drag never clicks.
    #[test]
    fn drag_past_slop_pans_from_the_press_point_and_cancels_the_click() {
        let mut h = gesture_harness();
        h.drag_path(
            Offset::new(50.0, 50.0),
            &[Offset::new(53.0, 50.0), Offset::new(70.0, 50.0), Offset::new(150.0, 60.0)],
        );
        assert_eq!(
            take_gestures(),
            [
                "down 50,50",
                "pan-start 50,50",
                "pan-update 70,50",
                "tap-cancel",
                "pan-update 150,60",
                "pan-end",
                "up 150,60",
            ]
        );
    }

    thread_local! {
        static WOBBLE_VAL: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    }

    fn wobble_bound() -> Signal<String> {
        WOBBLE_VAL.with(|c| *c.borrow_mut().get_or_insert_with(|| create_signal("hello world".to_string())))
    }

    /// Regression (gravel-bugs sweep): a TextField press was a pan start, so a 2-5 px
    /// hand wobble on a click extended the selection (and a click inside a selected
    /// word kept it), and the next keystroke replaced text. A wobbly click places a
    /// caret; the selection collapses.
    #[test]
    fn text_field_wobbly_click_places_a_caret_and_collapses_a_selection() {
        WOBBLE_VAL.with(|c| *c.borrow_mut() = None);
        let mut h = Harness::new();
        h.mount(|| component(|| text_field().bind(wobble_bound()).width(200.0)));
        h.draw();
        let at = Offset::new(30.0, 18.0);
        let restored = |v: String| v.replacen('X', "", 1);

        // A wobbly click, then a keystroke: an insertion, nothing replaced.
        h.drag(at, Offset::new(35.0, 19.0));
        h.key(KeyInput::Insert("X".into()));
        let v = wobble_bound().get();
        assert_eq!((v.len(), restored(v.clone())), (12, "hello world".to_string()), "{v:?}");

        // Double-click selects a word; a wobbly click inside it collapses the selection.
        wobble_bound().set("hello world".to_string());
        h.draw();
        h.double_click(at);
        h.drag(at, Offset::new(32.0, 18.0));
        h.key(KeyInput::Insert("X".into()));
        let v = wobble_bound().get();
        assert_eq!((v.len(), restored(v.clone())), (12, "hello world".to_string()), "{v:?}");
    }

    thread_local! {
        static PAN_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn pan_probe() -> impl IntoWidget {
        use pebbles_core::context::{action, action_event};
        use pebbles_render::PointerEvent;
        let log = |s: String| PAN_LOG.with(|l| l.borrow_mut().push(s));
        pebbles_widgets::align(
            pebbles_foundation::Alignment::TOP_LEFT,
            gesture_detector(container().width(4.0).height(100.0))
                .on_pan_start(action_event(move |e: PointerEvent| log(format!("start {}", e.global.x))))
                .on_pan_update(action_event(move |e: PointerEvent| {
                    log(format!("update {} by {}", e.global.x, e.delta.x))
                }))
                .on_pan_end(action(move || log("end".into()))),
        )
    }

    /// `button_down` / `pointer_move` / `button_up` drive the pan like the shell: once past
    /// the slop it follows every move (frames in between), even far off the 4 px widget,
    /// and ends only on release.
    #[test]
    fn stepwise_pan_keeps_the_pointer_until_release() {
        use pebbles_render::PointerButton;
        PAN_LOG.with(|l| l.borrow_mut().clear());
        let mut h = Harness::new();
        h.mount(pan_probe);
        h.draw();
        h.button_down(Offset::new(2.0, 50.0), PointerButton::Primary);
        for x in [5.0, 40.0, 300.0, 700.0, -50.0, 120.0] {
            h.pointer_move(Offset::new(x, 50.0));
        }
        let log = PAN_LOG.with(|l| l.borrow().clone());
        assert_eq!(log.last().map(String::as_str), Some("update 120 by 170"), "{log:?}");
        assert!(!log.contains(&"end".to_string()), "no end before the release: {log:?}");
        h.button_up(Offset::new(120.0, 50.0), PointerButton::Primary);
        let log = PAN_LOG.with(|l| l.borrow().clone());
        assert_eq!(
            log,
            [
                "start 2",
                "update 40 by 38",
                "update 300 by 260",
                "update 700 by 400",
                "update -50 by -750",
                "update 120 by 170",
                "end"
            ]
            .map(String::from)
            .to_vec()
        );
    }

    thread_local! {
        static SHARED: Cell<Option<Signal<i32>>> = const { Cell::new(None) };
    }

    fn shared() -> Signal<i32> {
        SHARED.with(|c| {
            if c.get().is_none() {
                c.set(Some(pebbles_core::create_root_signal(0)));
            }
            c.get().unwrap()
        })
    }

    fn child_root() -> impl IntoWidget {
        text(format!("child {}", shared().get()))
    }

    fn main_root() -> impl IntoWidget {
        text(format!("main {}", shared().get()))
    }

    #[test]
    fn secondary_windows_open_sync_close_and_quit() {
        use pebbles_widgets::window as w;
        let mut main = Harness::new();
        main.mount(main_root);
        main.frames(1);
        let mut wins = super::TestWindows::new();
        let closed = std::rc::Rc::new(Cell::new(0));
        let c = closed.clone();
        let id = w::window(component(child_root))
            .title("Child")
            .size(700, 500)
            .on_close(move || c.set(c.get() + 1))
            .open();
        assert!(wins.pump());
        assert!(w::is_window_open(id));
        assert_eq!(wins.focused, id);
        let child = wins.get(id).unwrap();
        assert_eq!(child.size, (700, 500));
        child.harness.frames(1);
        assert!(child.harness.find_text("child 0"));
        // The window's render tree has a root (a component root would leave it unset:
        // nothing painted, no semantics).
        assert!(!child.harness.ui.render_tree().debug_dump().is_empty(), "no render root");
        // A write in the child window repaints the main window (one reactive runtime).
        shared().set(5);
        wins.get(id).unwrap().harness.frames(1);
        main.frames(1);
        assert!(main.find_text("main 5"));
        assert!(wins.get(id).unwrap().harness.find_text("child 5"));
        // Focus / programmatic close run on_close and forget the window.
        w::focus_window(w::MAIN_WINDOW);
        wins.pump();
        assert_eq!(wins.focused, w::MAIN_WINDOW);
        w::close_window(id);
        wins.pump();
        assert_eq!(closed.get(), 1);
        assert!(!w::is_window_open(id));
        // Quit closes every child.
        let a = w::window(component(child_root)).open();
        let b = w::window(component(child_root)).open();
        wins.pump();
        wins.quit();
        assert!(!w::is_window_open(a) && !w::is_window_open(b));
        assert!(wins.windows.is_empty());
    }

    thread_local! {
        static TRIGGER: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
        static TYPED_B: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn two_fields() -> impl IntoWidget {
        let trigger = TRIGGER.with(|t| {
            if t.get().is_none() {
                t.set(Some(pebbles_core::create_root_signal(false)));
            }
            t.get().unwrap()
        });
        column(vec![
            text_field().autofocus().into_widget(),
            text_field()
                .focus_request(trigger)
                .on_changed(|s| TYPED_B.with(|b| *b.borrow_mut() = s.to_string()))
                .into_widget(),
        ])
    }

    #[test]
    fn focus_request_takes_focus_from_another_field() {
        let mut h = Harness::new();
        h.mount(two_fields);
        h.frames(2);
        h.ime("a");
        assert_eq!(TYPED_B.with(|b| b.borrow().clone()), "", "mount must not steal focus");
        let t = TRIGGER.with(Cell::get).unwrap();
        t.set(true);
        h.frames(2);
        assert!(!t.peek(), "the request is consumed");
        h.ime("b");
        assert_eq!(TYPED_B.with(|b| b.borrow().clone()), "b");
    }
}

//! A per-window **overlay layer** — the substrate for dropdowns, menus, popovers and
//! tooltips. Each window has one transient overlay (a widget + a window-space
//! position) in its own [`Signal`]; [`OverlayHost`] wraps a window's root and paints
//! that window's overlay on top of everything, with a full-window scrim that dismisses
//! on an outside click.
//!
//! Anything can pop content: [`show_overlay`] from a click handler, [`hide_overlay`]
//! to dismiss. Because the entry is a signal, showing/hiding re-renders the host. All
//! of these resolve to the **current window** (the one rendering, or the one the shell
//! is dispatching input to), so an overlay opened in a secondary window stays there.

use std::cell::RefCell;
use std::collections::HashMap;

use pebbles_foundation::Alignment;
use pebbles_render::StackFit;

use crate::widgets::{Container, GestureDetector, Positioned, stack};
use pebbles_core::reactive::current_window;
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, component_props, create_root_signal};

thread_local! {
    /// Each window's logical size as a **reactive** signal, published by the shell each
    /// frame so popovers flip/shift to stay on-screen and layouts respond to resizes.
    /// Keyed by window id.
    static WINDOW: RefCell<HashMap<u32, Signal<(f64, f64)>>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// Per-window bottom inset (logical px) that bottom-anchored overlays such as toasts
    /// keep clear, e.g. an app's status bar. Keyed by window id; default 0.
    static BOTTOM_INSET: RefCell<HashMap<u32, Signal<f64>>> = RefCell::new(HashMap::new());
}

fn bottom_inset_signal() -> Signal<f64> {
    let window = current_window();
    BOTTOM_INSET.with(|m| *m.borrow_mut().entry(window).or_insert_with(|| create_root_signal(0.0)))
}

/// Set the current window's overlay bottom inset (only writes on change).
pub fn set_overlay_bottom_inset(px: f64) {
    let sig = bottom_inset_signal();
    if sig.peek() != px {
        sig.set(px);
    }
}

/// The current window's overlay bottom inset. **Reactive.**
pub fn overlay_bottom_inset() -> f64 {
    bottom_inset_signal().get()
}

/// The current window's size signal, created on first access.
fn window_signal() -> Signal<(f64, f64)> {
    let window = current_window();
    WINDOW.with(|m| *m.borrow_mut().entry(window).or_insert_with(|| create_root_signal((0.0, 0.0))))
}

/// Record the current window's logical size (called by the shell each frame). Only
/// writes on an actual change, so the per-frame call doesn't thrash subscribers —
/// reactive readers ([`window_size`], [`media_query`](crate::media_query)) re-render
/// only when the window really resizes.
pub fn set_window_size(width: f64, height: f64) {
    let sig = window_signal();
    if sig.peek() != (width, height) {
        sig.set((width, height));
    }
}

/// The current window's logical size `(width, height)`, or `(0, 0)` before its first
/// frame. **Reactive** — reading it in a component re-renders on resize.
pub fn window_size() -> (f64, f64) {
    window_signal().get()
}

/// Window `window`'s logical size without subscribing (for event handlers, which may
/// run outside that window's build).
pub fn window_size_of(window: u32) -> (f64, f64) {
    WINDOW.with(|m| m.borrow().get(&window).map(|s| s.peek())).unwrap_or((0.0, 0.0))
}

thread_local! {
    /// Bottom edge of each client-drawn title bar, keyed by `(window, drag-area key)`;
    /// see [`set_chrome_bottom`].
    static CHROME: RefCell<HashMap<(u32, u64), f64>> = RefCell::new(HashMap::new());
}

/// Record that the current window has a title bar (a [`window_drag_area`](crate::window_chrome::window_drag_area))
/// whose bottom edge is at `y` — tooltips keep out of it so they never cover the caption
/// buttons. `key` identifies the reporter; `y <= 0` removes it.
pub(crate) fn set_chrome_bottom(key: u64, y: f64) {
    let w = current_window();
    CHROME.with(|c| {
        let mut c = c.borrow_mut();
        if y > 0.0 {
            c.insert((w, key), y)
        } else {
            c.remove(&(w, key))
        };
    });
}

/// The bottom edge of the current window's client-drawn title bar (0 when it has none).
pub fn chrome_bottom() -> f64 {
    let w = current_window();
    CHROME.with(|c| c.borrow().iter().filter(|((cw, _), _)| *cw == w).map(|(_, y)| *y).fold(0.0, f64::max))
}

/// Whether an overlay is currently open in the current window.
pub fn is_open() -> bool {
    overlay_signal().peek().is_some()
}

/// A live overlay: its content, window-space top-left, and approximate panel size
/// (used to tell a wheel over the panel from a wheel over the page behind it).
#[derive(Clone)]
pub struct OverlayEntry {
    pub content: AnyWidget,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// An optional second panel rendered beside the content (a submenu).
    pub child: Option<OverlayChild>,
    /// Aliveness probe from the opener ([`show_overlay_guarded`]): once it reports
    /// false (the opening component unmounted — e.g. navigation while a dropdown
    /// was up), the shell's per-frame [`gc_dead`] tears the overlay down BEFORE
    /// its content can re-render against the opener's disposed signals.
    pub alive: Option<std::rc::Rc<dyn Fn() -> bool>>,
    /// Runs once when this overlay closes (any way: pick, Escape, outside click, replaced by
    /// another overlay, opener unmounted). Set with [`on_overlay_close`].
    pub on_close: Option<std::rc::Rc<dyn Fn()>>,
}

/// The overlay's optional nested panel (dropdown submenus).
#[derive(Clone)]
pub struct OverlayChild {
    pub content: AnyWidget,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

thread_local! {
    /// One overlay signal per window id (main = 0). Created lazily on first access.
    static OVERLAY: RefCell<HashMap<u32, Signal<Option<OverlayEntry>>>> =
        RefCell::new(HashMap::new());
}

/// Create the main window's overlay signal. Call once at startup (before the tree
/// runs) so the signal is global, not owned by whatever component renders first.
/// Secondary windows create theirs lazily when their [`OverlayHost`] first renders.
pub fn init() {
    let _ = overlay_signal();
}

/// The current window's overlay signal (reactive), created on first access.
pub fn overlay_signal() -> Signal<Option<OverlayEntry>> {
    let window = current_window();
    OVERLAY.with(|cell| *cell.borrow_mut().entry(window).or_insert_with(|| create_root_signal(None)))
}

/// Show `content` at window position `(left, top)`, replacing any current overlay.
/// `width`/`height` are the panel's approximate size — the shell uses them to keep
/// the popover anchored to its trigger while the page scrolls (see [`shift`]).
pub fn show_overlay(content: AnyWidget, left: f64, top: f64, width: f64, height: f64) {
    if pebbles_core::log::dev_mode() {
        pebbles_core::log::debug(
            pebbles_core::log::Cat::Overlay,
            format!("overlay opened {width:.0}×{height:.0} @ {left:.0},{top:.0}"),
        );
    }
    replace_overlay(Some(OverlayEntry {
        content,
        left,
        top,
        width,
        height,
        child: None,
        alive: None,
        on_close: None,
    }));
}

/// [`show_overlay`] with an aliveness probe. Widgets whose overlay content captures
/// component-scoped signals (select, menus, pickers…) MUST use this: pass a probe
/// over a signal created in the opener's render (e.g. `move || token.alive()`), so
/// the panel is garbage-collected the frame its owner unmounts instead of
/// re-rendering against disposed signals.
pub fn show_overlay_guarded(
    content: AnyWidget,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    alive: impl Fn() -> bool + 'static,
) {
    if pebbles_core::log::dev_mode() {
        pebbles_core::log::debug(
            pebbles_core::log::Cat::Overlay,
            format!("overlay opened (guarded) {width:.0}×{height:.0} @ {left:.0},{top:.0}"),
        );
    }
    replace_overlay(Some(OverlayEntry {
        content,
        left,
        top,
        width,
        height,
        child: None,
        alive: Some(std::rc::Rc::new(alive)),
        on_close: None,
    }));
}

/// Swap the current window's overlay, then run the replaced overlay's `on_close`.
fn replace_overlay(next: Option<OverlayEntry>) {
    let sig = overlay_signal();
    let old = sig.peek();
    // The trigger's tooltip goes when its popover comes: the passive layer is drawn over it.
    if next.is_some() && passive_is_open() {
        hide_passive();
    }
    sig.set(next);
    if let Some(f) = old.and_then(|e| e.on_close) {
        f();
    }
}

/// Run `f` once when the open overlay closes, however it closes. A no-op if none is open.
pub fn on_overlay_close(f: impl Fn() + 'static) {
    overlay_signal().update(|e| {
        if let Some(entry) = e {
            entry.on_close = Some(std::rc::Rc::new(f));
        }
    });
}

/// Tear down the current window's overlay if its opener unmounted (probe reports
/// false). The shell calls this every frame BEFORE reconciliation, so a dead
/// overlay's content is never rebuilt against disposed signals.
pub fn gc_dead() {
    let sig = overlay_signal();
    let dead = sig.peek().is_some_and(|e| e.alive.as_ref().is_some_and(|f| !f()));
    if dead {
        replace_overlay(None);
    }
}

/// Attach (or replace) the open overlay's child panel at window position
/// `(left, top)`. A no-op if no overlay is open.
pub fn set_child(content: AnyWidget, left: f64, top: f64, width: f64, height: f64) {
    overlay_signal().update(|e| {
        if let Some(entry) = e {
            entry.child = Some(OverlayChild { content, left, top, width, height });
        }
    });
}

/// Dismiss the open overlay's child panel (the overlay itself stays).
pub fn clear_child() {
    overlay_signal().update(|e| {
        if let Some(entry) = e {
            entry.child = None;
        }
    });
}

/// Whether the open overlay has a child panel (a submenu is showing).
pub fn child_is_open() -> bool {
    overlay_signal().peek().is_some_and(|e| e.child.is_some())
}

/// Dismiss the current overlay, if any.
pub fn hide_overlay() {
    if pebbles_core::log::dev_mode() && overlay_signal().peek().is_some() {
        pebbles_core::log::debug(pebbles_core::log::Cat::Overlay, "overlay closed".to_string());
    }
    replace_overlay(None);
}

/// Dismiss only the **topmost** modal — the dialog or the sheet with the higher
/// open-sequence — if it is dismissible. Escape must close one surface at a time
/// (the previous shell path dismissed both a sheet and a dialog at once). A
/// non-dismissible top modal is a no-op here, and the caller still consumes Escape
/// so it can't reach the page behind the modal.
pub fn dismiss_topmost_modal() {
    let dialog_seq = crate::dialog::open_seq();
    let sheet_seq = crate::sheet::open_seq();
    match (dialog_seq, sheet_seq) {
        (Some(d), Some(s)) => {
            if d >= s {
                crate::dialog::dismiss_top();
            } else {
                crate::sheet::dismiss_top();
            }
        }
        (Some(_), None) => crate::dialog::dismiss_top(),
        (None, Some(_)) => crate::sheet::dismiss_top(),
        (None, None) => crate::dialog_window::escape(),
    }
}

/// Whether Escape belongs to a modal of the current window: a dialog or sheet over its content, or the window is a dialog itself.
pub fn modal_takes_escape() -> bool {
    crate::dialog::is_open() || crate::sheet::is_open() || crate::dialog_window::takes_escape()
}

/// Forget a closed window's overlay state: clear + drop its overlay/passive signals
/// and its recorded size. Window ids are never reused, so skipping this would grow
/// the maps — and pin the dropped panels' widget trees — on every open/close cycle.
pub(crate) fn drop_window(window: u32) {
    if let Some(sig) = OVERLAY.with(|m| m.borrow_mut().remove(&window)) {
        sig.set(None);
        pebbles_core::reactive::dispose_root_signal(sig);
    }
    if let Some(sig) = PASSIVE.with(|m| m.borrow_mut().remove(&window)) {
        sig.set(None);
        pebbles_core::reactive::dispose_root_signal(sig);
    }
    if let Some(sig) = DRAG_LAYER.with(|m| m.borrow_mut().remove(&window)) {
        sig.set(None);
        pebbles_core::reactive::dispose_root_signal(sig);
    }
    if let Some(sig) = WINDOW.with(|m| m.borrow_mut().remove(&window)) {
        sig.set((0.0, 0.0));
        pebbles_core::reactive::dispose_root_signal(sig);
    }
    if let Some(sig) = BOTTOM_INSET.with(|m| m.borrow_mut().remove(&window)) {
        pebbles_core::reactive::dispose_root_signal(sig);
    }
}

/// Nudge the open overlay (and its child panel) by `(dx, dy)` — used to keep it
/// glued to its trigger as the page scrolls underneath. A no-op if nothing is open.
pub fn shift(dx: f64, dy: f64) {
    overlay_signal().update(|e| {
        if let Some(entry) = e {
            entry.left += dx;
            entry.top += dy;
            if let Some(child) = &mut entry.child {
                child.left += dx;
                child.top += dy;
            }
        }
    });
}

/// Whether `(x, y)` (window space) falls within the open overlay's panel rect or
/// its child panel — so the shell scrolls the popover's own content instead of
/// following the page.
pub fn over_panel(x: f64, y: f64) -> bool {
    let in_rect =
        |left: f64, top: f64, w: f64, h: f64| x >= left && x <= left + w && y >= top && y <= top + h;
    match overlay_signal().peek() {
        Some(e) => {
            in_rect(e.left, e.top, e.width, e.height)
                || e.child.as_ref().is_some_and(|c| in_rect(c.left, c.top, c.width, c.height))
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Passive layer — non-blocking overlays (tooltips, hover cards). No scrim, no
// outside-click dismiss, never captures clicks; painted above content.
// ---------------------------------------------------------------------------

/// A passive overlay: a widget at a window-space position, painted above the app but
/// click-through (unlike the menu layer, which has a dismissing scrim).
#[derive(Clone)]
pub struct PassiveEntry {
    pub content: AnyWidget,
    pub left: f64,
    pub top: f64,
    /// Window-space y the content's BOTTOM should sit at if it has to flip above its
    /// anchor (see [`show_passive_flip`]).
    pub above: Option<f64>,
}

thread_local! {
    static PASSIVE: RefCell<HashMap<u32, Signal<Option<PassiveEntry>>>> =
        RefCell::new(HashMap::new());
}

fn passive_signal() -> Signal<Option<PassiveEntry>> {
    let window = current_window();
    PASSIVE.with(|cell| *cell.borrow_mut().entry(window).or_insert_with(|| create_root_signal(None)))
}

/// Show click-through `content` at window position `(left, top)` in the current
/// window's passive layer, replacing any current passive entry.
pub fn show_passive(content: AnyWidget, left: f64, top: f64) {
    passive_signal().set(Some(PassiveEntry { content, left, top, above: None }));
}

/// Like [`show_passive`], for content anchored below something (a completion list under
/// the caret line): if it would run past the window bottom it flips so its bottom edge
/// sits at `above` (the anchor's top). Either way it is shifted to stay inside the window.
pub fn show_passive_flip(content: AnyWidget, left: f64, top: f64, above: f64) {
    passive_signal().set(Some(PassiveEntry { content, left, top, above: Some(above) }));
}

/// Dismiss the current window's passive overlay, if any.
pub fn hide_passive() {
    passive_signal().set(None);
}

/// Whether a passive overlay is currently showing in the current window.
pub fn passive_is_open() -> bool {
    passive_signal().peek().is_some()
}

thread_local! {
    static DRAG_LAYER: RefCell<HashMap<u32, Signal<Option<AnyWidget>>>> = RefCell::new(HashMap::new());
}

fn drag_layer_signal() -> Signal<Option<AnyWidget>> {
    let window = current_window();
    DRAG_LAYER.with(|cell| *cell.borrow_mut().entry(window).or_insert_with(|| create_root_signal(None)))
}

/// Show drag feedback in its own layer, painted above popovers and menus and never
/// replacing them (Flutter gives drag feedback its own OverlayEntry). Click-through.
pub(crate) fn show_drag_layer(content: AnyWidget) {
    drag_layer_signal().set(Some(content));
}

/// Remove the current window's drag feedback layer.
pub(crate) fn hide_drag_layer() {
    drag_layer_signal().set(None);
}

/// Number of windows with an open (menu/popover) overlay (debug-only).
#[cfg(debug_assertions)]
pub fn census_overlays() -> usize {
    OVERLAY.with(|o| o.borrow().values().filter(|s| s.peek().is_some()).count())
}

/// Number of windows with an open passive overlay (debug-only).
#[cfg(debug_assertions)]
pub fn census_passive() -> usize {
    PASSIVE.with(|p| p.borrow().values().filter(|s| s.peek().is_some()).count())
}

const FIT_MARGIN: f64 = 8.0;

/// Where a `w x h` popup requested at `(left, top)` goes inside a `ww x wh` window: it
/// flips so its bottom sits at `above` when it would overflow the bottom and fits there,
/// then is shifted back inside an 8px margin (a coordinate already left of / above the
/// margin is kept). Pure, so the placement rules are unit-tested.
pub(crate) fn fit_rect(
    (left, top): (f64, f64),
    (w, h): (f64, f64),
    (ww, wh): (f64, f64),
    above: Option<f64>,
) -> (f64, f64) {
    let mut y = top;
    if let Some(a) = above
        && y + h > wh - FIT_MARGIN
        && a - h >= FIT_MARGIN
    {
        y = a - h;
    }
    let x = left.min(ww - w - FIT_MARGIN).max(FIT_MARGIN.min(left));
    let y = y.min(wh - h - FIT_MARGIN).max(FIT_MARGIN.min(y));
    (x, y)
}

/// `content` at `(left, top)` in the window, measured and kept inside it ([`fit_rect`]):
/// popups never run past an edge whatever their real size turns out to be.
fn fit_in_window(content: AnyWidget, left: f64, top: f64, above: Option<f64>) -> AnyWidget {
    Positioned::fill(
        crate::widgets::custom_single_child_layout(content).child_constraints(|c| c.loosen()).position(
            move |win, child| {
                let (x, y) =
                    fit_rect((left, top), (child.width, child.height), (win.width, win.height), above);
                pebbles_foundation::Offset::new(x, y)
            },
        ),
    )
    .into_widget()
}

/// Wraps the app root and renders the active overlay above it. The shell installs
/// one of these around every app automatically.
pub struct OverlayHost {
    child: AnyWidget,
}

impl OverlayHost {
    /// Wrap `child` so overlays pop above it.
    pub fn wrap(child: impl IntoWidget) -> Self {
        OverlayHost { child: child.into_widget() }
    }
}

struct Props {
    child: AnyWidget,
}

impl IntoWidget for OverlayHost {
    fn into_widget(self) -> AnyWidget {
        component_props(render_host, Props { child: self.child }).into_widget()
    }
}

struct GuardProps {
    content: AnyWidget,
    alive: Option<std::rc::Rc<dyn Fn() -> bool>>,
}

thread_local! {
    /// A shared, monotonic "modal open sequence" counter. Every modal surface
    /// (dialog, sheet) stamps the next value when it opens; [`render_host`] paints
    /// them in ascending order so the most-recently-opened is on top — regardless of
    /// which layer it belongs to. One counter for all modal kinds, so their open
    /// order is globally comparable.
    static MODAL_SEQ: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// The next modal open-sequence value (monotonic; never reused). Called by
/// `dialog::open` / `sheet::open` at open time; read back via each service's
/// `open_seq()` to order the modal layers in [`render_host`].
pub(crate) fn next_modal_seq() -> u64 {
    MODAL_SEQ.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    })
}

/// Wrap overlay panel content so the aliveness probe is re-checked at the
/// panel's own inflate/render time (see the comment in [`render_host`]).
fn guarded(content: AnyWidget, alive: Option<std::rc::Rc<dyn Fn() -> bool>>) -> AnyWidget {
    match alive {
        None => content,
        Some(_) => component_props(render_panel_guard, GuardProps { content, alive }).into_widget(),
    }
}

fn render_panel_guard(p: &GuardProps) -> AnyWidget {
    if p.alive.as_ref().is_some_and(|f| !f()) {
        return Container::new().into_widget();
    }
    p.content.clone()
}

fn render_host(p: &Props) -> crate::widgets::Stack {
    let mut kids: Vec<AnyWidget> = vec![p.child.clone()];
    // A11y modal barrier: while a dialog or sheet is open, drop the app content's
    // semantics so a screen reader can't walk the page behind the modal. This marker
    // carries a `block_semantics` boundary — the semantics collector truncates every
    // EARLIER sibling in this stack when it reaches a Block child (the modal panels,
    // any popover floating above them, and toasts are added after this marker, so they
    // stay announced). Pairs with the focus trap (Dialog/Sheet `focus_scope`).
    if crate::dialog::is_open() || crate::sheet::is_open() {
        kids.push(crate::widgets::block_semantics(crate::widgets::SizedBox::shrink()).into_widget());
    }
    // Modal surfaces (dialogs + sheets) stack by OPEN ORDER, not by a fixed layer:
    // the most-recently-opened paints last (on top). A confirmation dialog opened
    // from inside a sheet must sit ABOVE the sheet; a sheet opened from inside a
    // dialog must sit above the dialog. Each stamps a shared monotonic sequence at
    // open time (`modal_seq`), and we paint them in ascending order. Sorting is
    // stable, so ties (can't happen — the counter is monotonic) keep insertion order.
    let mut modals: Vec<(u64, Vec<AnyWidget>)> = Vec::new();
    if let Some(seq) = crate::dialog::open_seq() {
        modals.push((seq, crate::dialog::overlay_children()));
    }
    if let Some(seq) = crate::sheet::open_seq() {
        modals.push((seq, crate::sheet::overlay_children()));
    }
    modals.sort_by_key(|(seq, _)| *seq);
    for (_, children) in modals {
        kids.extend(children);
    }
    // Anchored floating layers (popovers/dropdowns/selects + tooltips) paint ABOVE the
    // modal surfaces, not below: a dropdown/select/combobox/date-picker opened FROM
    // inside a sheet or dialog must float over it, else its menu is occluded by the
    // sheet's panel + scrim and can neither be seen nor clicked. (Opening a modal while
    // a popover is up can't strand the popover behind it — the popover's own full-window
    // scrim dismisses it on any outside tap first.)
    //
    // Skip (and let the shell's gc_dead drop) an overlay whose opener unmounted
    // EARLIER IN THIS SAME REBUILD PASS — building its content here would read the
    // opener's just-disposed signals. The frame-start gc_dead can't catch that
    // ordering; this check is the mid-pass half of the same guard.
    if let Some(entry) = overlay_signal().get().filter(|e| e.alive.as_ref().is_none_or(|f| f())) {
        // Full-window scrim: an outside click dismisses.
        // The scrim also swallows the press (pointer-down + raw button-down): hit testing
        // collects everything under the pointer, so a menu row (tap-only) let the press
        // fall through to the widget painted behind it — clicking a menu item over an
        // editor focused that editor before the item ran.
        let scrim = Positioned::fill(
            GestureDetector::new(Container::new())
                .on_tap(hide_overlay)
                .on_pointer_down(|| {})
                .on_button_down(|| {}),
        )
        .into_widget();
        // The probe travels INTO a guard component around the panel content: the
        // host can pass its own check and the opener still unmount later in the
        // SAME rebuild pass, before the panel child inflates — the guard re-checks
        // at that exact moment and inflates nothing instead of reading disposed
        // signals. (The filter above + the shell's frame gc_dead handle the other
        // two orderings.)
        // A row under the panel is not hovered through it (its tooltip showed over the panel).
        let solid = |w| crate::widgets::block_hover(w).into_widget();
        let panel =
            fit_in_window(solid(guarded(entry.content, entry.alive.clone())), entry.left, entry.top, None);
        kids.push(scrim);
        kids.push(panel);
        if let Some(child) = &entry.child {
            kids.push(fit_in_window(
                solid(guarded(child.content.clone(), entry.alive.clone())),
                child.left,
                child.top,
                None,
            ));
        }
    }
    // Passive layer (tooltips / hover cards): click-through, no scrim. After the popover, for two reasons: the tooltip of something in a
    // popover shows over it, and the popover keeps its place among the children when a tooltip comes or goes (before it, the popover
    // moved one place and was built again: what was typed or scrolled in it was lost).
    if let Some(entry) = passive_signal().get() {
        kids.push(fit_in_window(entry.content, entry.left, entry.top, entry.above));
    }
    // Drag feedback paints over popovers (it never replaces them) but under toasts.
    if let Some(feedback) = drag_layer_signal().get() {
        kids.push(Positioned::fill(feedback).into_widget());
    }
    // Toasts paint topmost (over modals and popovers) so notifications are always visible.
    kids.extend(crate::toast::overlay_children());
    stack(kids).alignment(Alignment::TOP_LEFT).fit(StackFit::Expand)
}

#[cfg(test)]
mod fit_tests {
    use super::fit_rect;

    const WIN: (f64, f64) = (400.0, 300.0);

    #[test]
    fn inside_the_window_is_unchanged() {
        assert_eq!(fit_rect((50.0, 60.0), (100.0, 80.0), WIN, None), (50.0, 60.0));
    }

    #[test]
    fn past_the_right_edge_shifts_left() {
        // A 340-wide list at x=300 in a 400 window: pulled back to ww - w - 8.
        assert_eq!(fit_rect((300.0, 60.0), (340.0, 80.0), WIN, None).0, 52.0);
    }

    #[test]
    fn past_the_bottom_flips_above_when_there_is_room() {
        // Anchored below y=250 (top of line = 230): 120 tall doesn't fit below, fits above.
        assert_eq!(fit_rect((10.0, 252.0), (100.0, 120.0), WIN, Some(230.0)), (10.0, 110.0));
        // No anchor given: just shifted up inside the margin.
        assert_eq!(fit_rect((10.0, 252.0), (100.0, 120.0), WIN, None), (10.0, 172.0));
    }

    #[test]
    fn too_big_for_either_side_keeps_below_and_clamps() {
        assert_eq!(fit_rect((10.0, 40.0), (100.0, 400.0), WIN, Some(30.0)).1, 8.0f64.min(40.0));
    }
}

//! [`Dialog`] — a modal rendered in the app's overlay layer: a dimmed full-window
//! scrim over the app, with a centered surface holding your content. This is
//! shadcn's Dialog. It runs on the **single** app [`Ui`](pebbles_core::Ui), so it composes safely with
//! the reactive runtime (unlike a separate OS window, which would need a per-`Ui`
//! reactive runtime the engine doesn't have yet).
//!
//! Imperative, Flutter-`showDialog` style: a handler calls
//! `dialog(content).title("…").width(440.0).on_close(..).open()`, returning a
//! [`DialogId`]. Close it from a button via [`close_dialog`], or — when dismissible
//! (the default) — with the Escape key or an outside click.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use pebbles_foundation::{Color, MainAxisAlignment, MainAxisSize};

use crate::theme::theme;
use crate::widgets::{Container, GestureDetector, Positioned, center, gap_h, gap_w};
use pebbles_core::reactive::current_window;
use pebbles_core::widget::{AnyWidget, IntoWidget};
use pebbles_core::{Signal, create_root_signal};

/// Identifies an open dialog.
pub type DialogId = u64;

/// How the surface looks where it doesn't follow the theme (Flutter's `Dialog`).
#[derive(Clone, Default)]
struct DialogLook {
    shape: Option<pebbles_render::BorderRadius>,
    side: Option<pebbles_render::BorderSide>,
    elevation: Option<f64>,
    barrier: Option<Color>,
    alignment: Option<pebbles_foundation::Alignment>,
    inset: Option<pebbles_foundation::EdgeInsets>,
}

/// The live modal: its content, id, panel width, and behavior.
#[derive(Clone)]
struct DialogEntry {
    content: AnyWidget,
    id: DialogId,
    width: f64,
    background: Option<Color>,
    dismissible: bool,
    may_dismiss: Option<Rc<dyn Fn() -> bool>>,
    on_close: Option<Rc<dyn Fn()>>,
    /// A click beside it closes it.
    outside: bool,
    /// Accessible name announced for the dialog surface (C7 semantics).
    title: String,
    /// Anchor the panel this far below the window top instead of centring it.
    top: Option<f64>,
    /// Shared modal open-sequence (see [`crate::overlay::next_modal_seq`]) — the
    /// host paints modals in ascending order, so a dialog opened after a sheet
    /// (a confirm from within a sheet) sits on top of it.
    seq: u64,
    look: DialogLook,
}

thread_local! {
    static NEXT_ID: Cell<DialogId> = const { Cell::new(1) };
    /// One modal signal per window id (main = 0), created lazily on first access. Ids
    /// stay globally unique (a single counter), so `close_dialog(id)` is unambiguous.
    static MODAL: RefCell<HashMap<u32, Signal<Option<DialogEntry>>>> =
        RefCell::new(HashMap::new());
}

/// Create the main window's modal signal. Call once at startup (before the tree runs),
/// like the overlay/focus signals. Secondary windows create theirs lazily.
pub fn init() {
    let _ = modal_signal();
}

/// Forget a closed window's modal state (clear + drop its signal — window ids are
/// never reused).
pub(crate) fn drop_window(window: u32) {
    if let Some(sig) = MODAL.with(|m| m.borrow_mut().remove(&window)) {
        sig.set(None);
        pebbles_core::reactive::dispose_root_signal(sig);
    }
}

/// The current window's modal signal (reactive), created on first access.
fn modal_signal() -> Signal<Option<DialogEntry>> {
    let window = current_window();
    MODAL.with(|cell| *cell.borrow_mut().entry(window).or_insert_with(|| create_root_signal(None)))
}

/// Whether a dialog is currently open in the current window.
pub fn is_open() -> bool {
    modal_signal().peek().is_some()
}

/// Close the open dialog (firing its `on_close`) when it matches `id`. Pass `0` to
/// close whatever is open.
pub fn close_dialog(id: DialogId) {
    if let Some(e) = modal_signal().peek()
        && (id == 0 || e.id == id)
    {
        modal_signal().set(None);
        if let Some(f) = &e.on_close {
            f();
        }
    }
}

/// Close the open dialog if it's dismissible (the Escape / outside-click path). The
/// shell calls this on Escape; the scrim calls it on an outside click.
pub fn dismiss_top() {
    if let Some(e) = modal_signal().peek()
        && e.dismissible
        && e.may_dismiss.as_ref().is_none_or(|f| f())
    {
        close_dialog(e.id);
    }
}

/// A modal dialog. Build it, then [`open`](Dialog::open) it.
pub struct Dialog {
    content: AnyWidget,
    title: String,
    top: Option<f64>,
    width: f64,
    background: Option<Color>,
    dismissible: bool,
    may_dismiss: Option<Rc<dyn Fn() -> bool>>,
    outside: bool,
    on_close: Option<Rc<dyn Fn()>>,
    look: DialogLook,
}

/// Create a [`Dialog`] wrapping `content` (a centered ~480-wide surface by default).
pub fn dialog(content: impl IntoWidget) -> Dialog {
    Dialog {
        content: content.into_widget(),
        title: String::new(),
        top: None,
        width: 480.0,
        background: None,
        dismissible: true,
        may_dismiss: None,
        outside: true,
        on_close: None,
        look: DialogLook::default(),
    }
}

impl Dialog {
    /// An accessible title (also handy as documentation; the surface itself draws no
    /// chrome — compose a header in your content).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
    /// Anchor the panel `px` below the window top, horizontally centred, instead of
    /// centring it — a quick-input picker (VS Code's command palette / Quick Open) keeps
    /// its input in place while the result list grows and shrinks below it.
    pub fn top(mut self, px: f64) -> Self {
        self.top = Some(px);
        self
    }
    /// The panel width (height follows the content).
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }
    /// The surface background (defaults to the theme popover color).
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }
    /// The surface's corners (Flutter `Dialog.shape`).
    pub fn border_radius(mut self, radius: pebbles_render::BorderRadius) -> Self {
        self.look.shape = Some(radius);
        self
    }
    /// The line around the surface.
    pub fn side(mut self, side: pebbles_render::BorderSide) -> Self {
        self.look.side = Some(side);
        self
    }
    /// How far it is raised, 0 to 24.
    pub fn elevation(mut self, elevation: f64) -> Self {
        self.look.elevation = Some(elevation);
        self
    }
    /// What the page behind it is dimmed with (Flutter `barrierColor`).
    pub fn barrier_color(mut self, color: Color) -> Self {
        self.look.barrier = Some(color);
        self
    }
    /// Where in the window it is (default: the middle).
    pub fn alignment(mut self, alignment: pebbles_foundation::Alignment) -> Self {
        self.look.alignment = Some(alignment);
        self
    }
    /// The least room it keeps from the window's edges (Flutter `insetPadding`; default 20 left and right).
    pub fn inset_padding(mut self, room: pebbles_foundation::EdgeInsets) -> Self {
        self.look.inset = Some(room);
        self
    }
    /// Whether Escape / an outside click closes it (default `true`).
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }
    /// Whether a click beside it closes it, when it is dismissible (default `true`).
    pub fn close_on_outside_click(mut self, on: bool) -> Self {
        self.outside = on;
        self
    }
    /// Asked when Escape or a click beside it is about to close it: `false` keeps it open.
    pub fn on_dismiss_requested(mut self, f: impl Fn() -> bool + 'static) -> Self {
        self.may_dismiss = Some(Rc::new(f));
        self
    }
    /// Called when the dialog closes (button, Escape, or outside click).
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
    /// Show the dialog, replacing any that's open. Returns its [`DialogId`].
    pub fn open(self) -> DialogId {
        let id = NEXT_ID.with(|n| {
            let v = n.get();
            n.set(v + 1);
            v
        });
        modal_signal().set(Some(DialogEntry {
            content: self.content,
            id,
            width: self.width,
            background: self.background,
            dismissible: self.dismissible,
            may_dismiss: self.may_dismiss,
            outside: self.outside,
            on_close: self.on_close,
            title: self.title,
            top: self.top,
            look: self.look,
            seq: crate::overlay::next_modal_seq(),
        }));
        id
    }
}

// ---------------------------------------------------------------------------
// Alert Dialog — a preset over Dialog (shadcn AlertDialog)
// ---------------------------------------------------------------------------

/// A confirmation modal: title + description + Cancel/Confirm buttons. Unlike a plain
/// [`Dialog`] it is **non-dismissible by default** (an explicit choice is required).
pub struct AlertDialog {
    title: String,
    description: String,
    confirm: String,
    cancel: String,
    destructive: bool,
    dismissible: bool,
    on_confirm: Option<Rc<dyn Fn()>>,
    on_cancel: Option<Rc<dyn Fn()>>,
}

/// Create an [`AlertDialog`] with the given title.
pub fn alert_dialog(title: impl Into<String>) -> AlertDialog {
    AlertDialog {
        title: title.into(),
        description: String::new(),
        confirm: "Continue".to_string(),
        cancel: "Cancel".to_string(),
        destructive: false,
        dismissible: false,
        on_confirm: None,
        on_cancel: None,
    }
}

impl AlertDialog {
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = s.into();
        self
    }
    /// The confirm button label (default "Continue").
    pub fn confirm(mut self, s: impl Into<String>) -> Self {
        self.confirm = s.into();
        self
    }
    /// The cancel button label (default "Cancel").
    pub fn cancel(mut self, s: impl Into<String>) -> Self {
        self.cancel = s.into();
        self
    }
    /// Style the confirm button as destructive (red).
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }
    /// Allow Escape / outside-click to dismiss (default `false` — shadcn semantics).
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }
    pub fn on_confirm(mut self, f: impl Fn() + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
    /// Build the standard panel and open it as a modal. Returns its [`DialogId`].
    pub fn open(self) -> DialogId {
        use crate::components::{Button, ButtonVariant, button};
        use crate::widgets::{column, row, text};
        let c = theme().colors;

        let on_confirm = self.on_confirm.clone();
        let confirm_variant =
            if self.destructive { ButtonVariant::Destructive } else { ButtonVariant::Primary };
        // Both buttons close the top modal (one per window) then fire their callback.
        // The confirm button autofocuses so opening the dialog pulls keyboard focus
        // into the modal's focus scope (and Enter/Space activates the default action).
        let confirm_btn =
            button(self.confirm.clone()).variant(confirm_variant).autofocus().on_pressed(move || {
                close_dialog(0);
                if let Some(f) = &on_confirm {
                    f();
                }
            });
        let on_cancel = self.on_cancel.clone();
        let cancel_btn: Button =
            button(self.cancel.clone()).variant(ButtonVariant::Outline).on_pressed(move || {
                close_dialog(0);
                if let Some(f) = &on_cancel {
                    f();
                }
            });

        let mut kids: Vec<AnyWidget> =
            vec![text(self.title.clone()).size(18.0).weight(600.0).color(c.foreground).into_widget()];
        if !self.description.is_empty() {
            kids.push(gap_h(8.0).into_widget());
            kids.push(
                text(self.description.clone())
                    .size(14.0)
                    .line_height(1.45)
                    .color(c.muted_foreground)
                    .into_widget(),
            );
        }
        kids.push(gap_h(22.0).into_widget());
        kids.push(
            row(pebbles_core::children![cancel_btn, gap_w(10.0), confirm_btn])
                .main_axis_alignment(MainAxisAlignment::End)
                .into_widget(),
        );

        // The base dialog surface has no inner padding, so the alert supplies its own.
        let content = Container::new().padding(theme().pad(24.0, 22.0)).child(
            column(kids)
                .cross_axis_alignment(pebbles_foundation::CrossAxisAlignment::Start)
                .main_axis_size(MainAxisSize::Min),
        );

        dialog(content).width(440.0).dismissible(self.dismissible).open()
    }
}

/// The open dialog's modal open-sequence, or `None` when none is open. The host
/// uses it to stack modals (dialogs + sheets) in open order. Mirrors
/// [`overlay_children`]'s presence exactly (both key off `modal_signal`).
pub(crate) fn open_seq() -> Option<u64> {
    modal_signal().get().map(|e| e.seq)
}

/// The overlay children for the open dialog (scrim + centered surface), or empty.
/// Rendered by [`OverlayHost`](crate::overlay::OverlayHost); stacked among the other
/// modal surfaces by open order (see [`open_seq`]).
pub(crate) fn overlay_children() -> Vec<AnyWidget> {
    let Some(entry) = modal_signal().get() else {
        return Vec::new();
    };
    let c = theme().colors;

    // Dimming scrim; an outside click dismisses (if dismissible).
    let scrim = Positioned::fill(
        GestureDetector::new(
            Container::new().color(entry.look.barrier.unwrap_or(Color::new([0.0, 0.0, 0.0, 0.45]))),
        )
        .on_tap(move || {
            if entry.outside {
                dismiss_top();
            }
        })
        // Swallow the press too, so it never reaches the page behind the modal.
        .on_pointer_down(|| {})
        .on_button_down(|| {}),
    )
    .into_widget();

    // Centered surface holding the content. Cap the width to the window so a wide
    // dialog (the 440px default) still fits a phone-sized window, with a 20px margin.
    let ww = crate::overlay::window_size().0;
    let room = entry.look.inset.unwrap_or(pebbles_foundation::EdgeInsets::symmetric(20.0, 0.0));
    let beside = room.left + room.right;
    let width = if ww > beside { entry.width.min(ww - beside) } else { entry.width };
    let mut deco = theme().surface(crate::design::look::Part::Dialog, entry.background.unwrap_or(c.popover));
    if let Some(radius) = entry.look.shape {
        deco = deco.radius(radius);
    }
    if let Some(side) = entry.look.side {
        deco = deco.border(pebbles_render::Border::all(side));
    }
    if let Some(e) = entry.look.elevation {
        deco.shadows = pebbles_render::BoxShadow::elevation(e);
    }
    let surface = Container::new().width(width).decoration(deco).child(entry.content);
    // Consume taps on the surface so they don't fall through to the dismiss scrim
    // behind it (a tap OUTSIDE the surface still reaches the scrim and dismisses).
    let surface = GestureDetector::new(surface).on_tap(|| {});
    // C7: announce the surface as a Dialog (label = title) to assistive tech.
    let labelled =
        crate::widgets::semantics(pebbles_render::SemanticsRole::Dialog, entry.title.clone(), surface);
    // Trap Tab traversal inside the modal so keyboard focus can't leak to the page
    // behind it (an autofocused control in the content pulls initial focus into the
    // scope — see AlertDialog's confirm button).
    let trapped = crate::widgets::focus_scope(labelled);
    let panel = match entry.top {
        Some(top) => Positioned::fill(
            Container::new()
                .alignment(pebbles_foundation::Alignment::TOP_CENTER)
                .padding(pebbles_foundation::EdgeInsets::only(0.0, top, 0.0, 0.0))
                .child(trapped),
        )
        .into_widget(),
        None if entry.look.alignment.is_some() || entry.look.inset.is_some() => {
            let at = entry.look.alignment.unwrap_or(pebbles_foundation::Alignment::CENTER);
            Positioned::fill(Container::new().alignment(at).padding(room).child(trapped)).into_widget()
        }
        None => Positioned::fill(center(trapped)).into_widget(),
    };

    vec![scrim, panel]
}

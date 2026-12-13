//! [`RenderPointerListener`] — a transparent single-child box that records pointer
//! callbacks (tap, double-tap, secondary/right-click, and hover enter/exit). It
//! performs no dispatch itself: the shell hit-tests the tree and the widget layer
//! interprets the (type-erased) callbacks. Keeping callbacks erased lets the render
//! crate stay below the widget crate in the dependency graph.

use std::any::Any;
use std::rc::Rc;

use pebbles_foundation::{Offset, Size};

use crate::constraints::BoxConstraints;
use crate::object::RenderObject;
use crate::tree::{LayoutCx, PaintCx};

/// Which pointer button triggered an interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
}

/// Details delivered to a pointer event handler (Flutter's `TapDownDetails` etc.).
#[derive(Clone, Copy, Debug)]
pub struct PointerEvent {
    /// Position within the receiving widget's local coordinate space.
    pub position: Offset,
    /// Position in window (global) coordinates.
    pub global: Offset,
    /// Which button was involved.
    pub button: PointerButton,
    /// Movement since the previous update (drag deltas; `Offset::ZERO` for
    /// non-drag events).
    pub delta: Offset,
    /// The buttons held while this event fired, as a bit set (Flutter's
    /// `PointerEvent.buttons`): [`PRIMARY_BUTTON`](PointerEvent::PRIMARY_BUTTON) |
    /// [`SECONDARY_BUTTON`](PointerEvent::SECONDARY_BUTTON) |
    /// [`MIDDLE_BUTTON`](PointerEvent::MIDDLE_BUTTON). The live set for the Listener-style
    /// `on_button_down` / `on_button_up` / `on_pointer_move` (after a release it no longer
    /// holds the released button); `0` for hover; the event's own button bit for the
    /// gesture callbacks (tap, pan, long-press, …).
    pub buttons: u8,
}

impl PointerEvent {
    /// Bit of the primary (left) button in [`buttons`](PointerEvent::buttons).
    pub const PRIMARY_BUTTON: u8 = 1;
    /// Bit of the secondary (right) button.
    pub const SECONDARY_BUTTON: u8 = 2;
    /// Bit of the middle (tertiary) button.
    pub const MIDDLE_BUTTON: u8 = 4;

    /// The [`buttons`](PointerEvent::buttons) bit of `button`.
    pub fn bit(button: PointerButton) -> u8 {
        match button {
            PointerButton::Primary => Self::PRIMARY_BUTTON,
            PointerButton::Secondary => Self::SECONDARY_BUTTON,
            PointerButton::Middle => Self::MIDDLE_BUTTON,
        }
    }
}

/// How a wheel / trackpad reported its scroll (see [`PointerScrollEvent::unit`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollUnit {
    /// A notched mouse wheel: the raw line counts (positive = scroll down / right), which
    /// the shell converted to [`delta`](PointerScrollEvent::delta) pixels at its line height.
    Lines(Offset),
    /// A precise (trackpad / high-resolution) device: `delta` is the reported pixels.
    Pixels,
}

/// A pointer **signal**: a wheel or trackpad scroll over a widget (Flutter's
/// `PointerScrollEvent`, delivered via `Listener.onPointerSignal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerScrollEvent {
    /// Pointer position within the receiving widget's local space.
    pub position: Offset,
    /// Pointer position in window coordinates.
    pub global: Offset,
    /// The scroll amount in logical pixels, Flutter's `scrollDelta` sign: positive `y`
    /// scrolls DOWN (content moves up), positive `x` scrolls right.
    pub delta: Offset,
    /// Whether the device reported lines (with the raw counts) or pixels.
    pub unit: ScrollUnit,
}

/// A pointer-signal handler: return `true` to CONSUME the scroll (no ancestor handler
/// and no scroll view sees it), `false` to let it continue outward.
pub type PointerSignalCallback = Rc<dyn Fn(PointerScrollEvent) -> bool>;

/// The mouse cursor a widget requests while hovered. The shell maps these to the
/// platform cursor (kept here so the render crate has no windowing dependency).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    ColResize,
    RowResize,
    NotAllowed,
    /// Window edge resize, top/bottom (CSS `ns-resize`).
    NsResize,
    /// Window edge resize, left/right (CSS `ew-resize`).
    EwResize,
    /// Window corner resize, top-left/bottom-right (CSS `nwse-resize`).
    NwseResize,
    /// Window corner resize, top-right/bottom-left (CSS `nesw-resize`).
    NeswResize,
}

/// A callback, type-erased so this crate need not know the widget layer's
/// `Callback` type. The widget layer downcasts it back on dispatch.
pub type TapCallback = Box<dyn Any>;

/// Records pointer callbacks; sizes to its single child. Each event may carry
/// **several** callbacks (so a widget can attach its own internal handler *and* the
/// developer's handler to the same event); dispatch fires all of them.
#[derive(Default)]
pub struct RenderPointerListener {
    /// Primary-button tap (press + release inside).
    pub on_tap: Vec<TapCallback>,
    /// Second primary tap within the double-tap interval.
    pub on_double_tap: Vec<TapCallback>,
    /// Third primary tap within the multi-tap interval (e.g. select-line).
    pub on_triple_tap: Vec<TapCallback>,
    /// Primary press began but ended without a tap (released off / dragged away).
    pub on_tap_cancel: Vec<TapCallback>,
    /// Secondary-button (right-click) tap.
    pub on_secondary_tap: Vec<TapCallback>,
    /// Secondary button pressed down.
    pub on_secondary_tap_down: Vec<TapCallback>,
    /// Secondary button released.
    pub on_secondary_tap_up: Vec<TapCallback>,
    /// Secondary press cancelled.
    pub on_secondary_tap_cancel: Vec<TapCallback>,
    /// Primary button pressed down over this box.
    pub on_pointer_down: Vec<TapCallback>,
    /// Primary button released over this box.
    pub on_pointer_up: Vec<TapCallback>,
    /// Primary button held down beyond the long-press interval.
    pub on_long_press: Vec<TapCallback>,
    /// Primary pressed down — a long press may begin.
    pub on_long_press_down: Vec<TapCallback>,
    /// Long press recognized (with details).
    pub on_long_press_start: Vec<TapCallback>,
    /// Pointer moved during the long press.
    pub on_long_press_move: Vec<TapCallback>,
    /// Pointer released after the long press.
    pub on_long_press_up: Vec<TapCallback>,
    /// Long press ended (with details).
    pub on_long_press_end: Vec<TapCallback>,
    /// A pending long press was cancelled before it began.
    pub on_long_press_cancel: Vec<TapCallback>,
    /// Tertiary (middle) button pressed down.
    pub on_tertiary_tap_down: Vec<TapCallback>,
    /// Tertiary (middle) button released.
    pub on_tertiary_tap_up: Vec<TapCallback>,
    /// Tertiary press cancelled.
    pub on_tertiary_tap_cancel: Vec<TapCallback>,
    /// The pointer entered this box's bounds.
    pub on_enter: Vec<TapCallback>,
    /// The pointer left this box's bounds.
    pub on_exit: Vec<TapCallback>,
    /// The pointer moved while inside this box — fires continuously with the current
    /// position each time the cursor moves over it (hover-move, no button held).
    pub on_move: Vec<TapCallback>,
    /// Primary press began a drag over this box (fires with the down position).
    pub on_pan_start: Vec<TapCallback>,
    /// Pointer moved while the drag it started is active (fires with the position).
    pub on_pan_update: Vec<TapCallback>,
    /// The drag ended (primary released).
    pub on_pan_end: Vec<TapCallback>,
    /// A vertical drag began (recognized once the vertical axis wins the slop).
    pub on_vertical_drag_start: Vec<TapCallback>,
    /// Pointer moved during the vertical drag (event carries the movement delta).
    pub on_vertical_drag_update: Vec<TapCallback>,
    /// The vertical drag ended.
    pub on_vertical_drag_end: Vec<TapCallback>,
    /// A horizontal drag began (recognized once the horizontal axis wins the slop).
    pub on_horizontal_drag_start: Vec<TapCallback>,
    /// Pointer moved during the horizontal drag (event carries the movement delta).
    pub on_horizontal_drag_update: Vec<TapCallback>,
    /// The horizontal drag ended.
    pub on_horizontal_drag_end: Vec<TapCallback>,
    /// Wheel / trackpad scroll over this box (Flutter `Listener.onPointerSignal`); a
    /// handler returning `true` consumes the scroll.
    pub on_pointer_signal: Vec<PointerSignalCallback>,
    /// Any button pressed over this box (Flutter `Listener.onPointerDown`); the event's
    /// `button` says which, `buttons` holds the full set.
    pub on_button_down: Vec<TapCallback>,
    /// Any button released (Flutter `Listener.onPointerUp`), fired on the box under the
    /// pointer.
    pub on_button_up: Vec<TapCallback>,
    /// The pointer moved while a button that went down over this box is held (Flutter
    /// `Listener.onPointerMove`): captured — keeps firing after the pointer leaves the box,
    /// with the position in this box's local space.
    pub on_pointer_move: Vec<TapCallback>,
    /// The cursor to show while hovered.
    pub cursor: Option<Cursor>,
}

impl RenderPointerListener {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether this listener participates in hover tracking.
    pub fn wants_hover(&self) -> bool {
        !self.on_enter.is_empty() || !self.on_exit.is_empty() || !self.on_move.is_empty()
    }

    /// Whether this listener participates in drag/pan tracking.
    pub fn wants_pan(&self) -> bool {
        !self.on_pan_start.is_empty() || !self.on_pan_update.is_empty() || !self.on_pan_end.is_empty()
    }

    /// Whether this listener participates in axis-recognized drag tracking (the
    /// mutually-exclusive alternative to the generic `pan_*` trio).
    pub fn wants_axis_drag(&self) -> bool {
        !self.on_vertical_drag_start.is_empty()
            || !self.on_vertical_drag_update.is_empty()
            || !self.on_vertical_drag_end.is_empty()
            || !self.on_horizontal_drag_start.is_empty()
            || !self.on_horizontal_drag_update.is_empty()
            || !self.on_horizontal_drag_end.is_empty()
    }
}

impl RenderObject for RenderPointerListener {
    /// A single-child wrapper: its intrinsic extent is its child's (so IntrinsicHeight and
    /// stretched rows can measure through it).
    fn intrinsic(
        &self,
        cx: &mut crate::tree::IntrinsicCx<'_>,
        axis: pebbles_foundation::Axis,
        cross_extent: f64,
    ) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_intrinsic(c, axis, cross_extent))
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        match cx.children().first().copied() {
            Some(child) => {
                let size = cx.layout_child(child, constraints);
                cx.set_child_offset(child, Offset::ZERO);
                size
            }
            None => constraints.constrain(Size::ZERO),
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, offset: Offset) {
        if let Some(child) = cx.children().first().copied() {
            cx.paint_child(child, offset + cx.child_offset(child));
        }
    }

    fn baseline(&self, cx: &mut LayoutCx<'_>) -> Option<f64> {
        cx.children().first().copied().and_then(|c| cx.child_baseline(c))
    }

    fn debug_name(&self) -> &'static str {
        "RenderPointerListener"
    }
}

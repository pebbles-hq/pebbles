//! Input dispatch: hit-testing, pointer/tap/pan/long-press gestures, hover,
//! keyboard routing, wheel + scrollbar + drag-to-scroll handling. One half of the
//! [`Ui`] impl — state lives on [`Ui`] in the parent module.

#[allow(clippy::wildcard_imports)]
use super::*;

/// The pointer's position along a scroll view's axis (for drag-to-scroll).
fn drag_axis_pos(axis: Axis, point: Offset) -> f64 {
    match axis {
        Axis::Vertical => point.y,
        Axis::Horizontal => point.x,
    }
}

impl Ui {
    // ----- input -----------------------------------------------------------

    /// Resolve every callback in the `pick`ed slot of a listener into runnable form.
    fn invokes_of(
        listener: &RenderPointerListener,
        pick: impl Fn(&RenderPointerListener) -> &[pebbles_render::TapCallback],
    ) -> Vec<Invoke> {
        pick(listener)
            .iter()
            .filter_map(|any| any.downcast_ref::<Callback>())
            .map(|cb| match cb {
                Callback::Plain(f) => Invoke::Plain(f.clone()),
                Callback::Event(f) => Invoke::Event(f.clone()),
            })
            .collect()
    }

    fn run_invoke(&mut self, invoke: Invoke, event: PointerEvent) {
        match invoke {
            Invoke::Plain(f) => f(),
            Invoke::Event(f) => f(event),
        }
    }

    /// Fire every callback in the topmost listener that has any for the picked event,
    /// passing a [`PointerEvent`] with the position in that widget's local space.
    fn fire_pointer(
        &mut self,
        point: Offset,
        button: PointerButton,
        pick: impl Fn(&RenderPointerListener) -> &[pebbles_render::TapCallback],
    ) -> bool {
        self.fire_pointer_with(point, button, PointerEvent::bit(button), pick)
    }

    /// [`fire_pointer`](Self::fire_pointer) with an explicit held-`buttons` set.
    fn fire_pointer_with(
        &mut self,
        point: Offset,
        button: PointerButton,
        buttons: u8,
        pick: impl Fn(&RenderPointerListener) -> &[pebbles_render::TapCallback],
    ) -> bool {
        let hits = self.render.hit_test(point); // ordered root -> leaf
        for &rid in hits.iter().rev() {
            let invokes = self
                .render
                .object_ref(rid)
                .downcast_ref::<RenderPointerListener>()
                .map(|l| Self::invokes_of(l, &pick))
                .unwrap_or_default();
            if !invokes.is_empty() {
                let local = point - self.render.absolute_offset(rid);
                let event =
                    PointerEvent { position: local, global: point, button, delta: Offset::ZERO, buttons };
                for invoke in invokes {
                    self.run_invoke(invoke, event);
                }
                return true;
            }
        }
        false
    }

    /// A primary-button tap at `point`. Returns `true` if handled.
    pub fn dispatch_tap(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_tap)
    }

    /// A primary-button double tap at `point`.
    pub fn dispatch_double_tap(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_double_tap)
    }

    /// A primary-button triple tap at `point` (e.g. select the whole line).
    pub fn dispatch_triple_tap(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_triple_tap)
    }

    /// A secondary-button (right-click) tap at `point`.
    pub fn dispatch_secondary_tap(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Secondary, |l| &l.on_secondary_tap)
    }

    /// Secondary button pressed down at `point`.
    pub fn dispatch_secondary_tap_down(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Secondary, |l| &l.on_secondary_tap_down)
    }

    /// Secondary button released at `point`.
    pub fn dispatch_secondary_tap_up(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Secondary, |l| &l.on_secondary_tap_up)
    }

    /// A long-press at `point` (button held past the long-press interval).
    pub fn dispatch_long_press(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_long_press)
    }

    /// Primary button pressed down at `point`.
    pub fn dispatch_pointer_down(&mut self, point: Offset) -> bool {
        crate::focus::note_pointer_press();
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_pointer_down)
    }

    /// Primary button released at `point`.
    pub fn dispatch_pointer_up(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Primary, |l| &l.on_pointer_up)
    }

    /// Any button pressed at `point` (Flutter `Listener.onPointerDown`): fires the topmost
    /// `on_button_down` listener with `button` and the held set `buttons` (including it).
    pub fn dispatch_button_down(&mut self, point: Offset, button: PointerButton, buttons: u8) -> bool {
        self.fire_pointer_with(point, button, buttons, |l| &l.on_button_down)
    }

    /// Any button released at `point` (Flutter `Listener.onPointerUp`); `buttons` is the
    /// set still held after the release.
    pub fn dispatch_button_up(&mut self, point: Offset, button: PointerButton, buttons: u8) -> bool {
        self.fire_pointer_with(point, button, buttons, |l| &l.on_button_up)
    }

    /// The source id of the topmost `on_pointer_move` listener under `point` — the
    /// shell captures it at the first button press and feeds it every move until the
    /// last button is released ([`dispatch_pointer_move`](Self::dispatch_pointer_move)).
    pub fn pointer_move_target_at(&self, point: Offset) -> Option<u64> {
        let hits = self.render.hit_test(point);
        hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?;
            if l.on_pointer_move.is_empty() { None } else { self.render.source_of(rid) }
        })
    }

    /// The pointer moved to `point` with `buttons` held: fire `on_pointer_move` on the
    /// captured listener `source` (position in its local space, `delta` since `prev`).
    pub fn dispatch_pointer_move(&mut self, source: u64, point: Offset, prev: Offset, buttons: u8) -> bool {
        let Some(rid) = self.render.find_by_source(source) else { return false };
        let invokes = self
            .render
            .object_ref(rid)
            .downcast_ref::<RenderPointerListener>()
            .map(|l| Self::invokes_of(l, |l| &l.on_pointer_move))
            .unwrap_or_default();
        if invokes.is_empty() {
            return false;
        }
        let button = if buttons & PointerEvent::PRIMARY_BUTTON != 0 {
            PointerButton::Primary
        } else if buttons & PointerEvent::SECONDARY_BUTTON != 0 {
            PointerButton::Secondary
        } else {
            PointerButton::Middle
        };
        let local = point - self.render.absolute_offset(rid);
        let event = PointerEvent { position: local, global: point, button, delta: point - prev, buttons };
        for invoke in invokes {
            self.run_invoke(invoke, event);
        }
        true
    }

    /// A wheel / trackpad scroll at `point` (Flutter's pointer signal): offered to every
    /// `on_pointer_signal` listener under the pointer, innermost first, until one returns
    /// `true` (consumed). `event.position` is rewritten into each listener's local space.
    /// Returns whether it was consumed — the shell then skips scrolling scroll views.
    pub fn dispatch_pointer_signal(
        &mut self,
        point: Offset,
        event: pebbles_render::PointerScrollEvent,
    ) -> bool {
        let hits = self.wheel_hits(point);
        for &rid in hits.iter().rev() {
            let handlers: Vec<pebbles_render::PointerSignalCallback> = self
                .render
                .object_ref(rid)
                .downcast_ref::<RenderPointerListener>()
                .map(|l| l.on_pointer_signal.clone())
                .unwrap_or_default();
            if handlers.is_empty() {
                continue;
            }
            let local = pebbles_render::PointerScrollEvent {
                position: point - self.render.absolute_offset(rid),
                global: point,
                ..event
            };
            let mut consumed = false;
            for h in handlers {
                consumed |= h(local);
            }
            if consumed {
                return true;
            }
        }
        false
    }

    /// The source id of the topmost primary-tap-family listener under `point` (tap
    /// or double-tap) — used to arm a press so a release elsewhere becomes a cancel,
    /// and so a double-tap-only widget (no `on_tap`) still receives its event.
    pub fn tap_target_at(&self, point: Offset) -> Option<u64> {
        let hits = self.render.hit_test(point);
        hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?;
            if l.on_tap.is_empty() && l.on_double_tap.is_empty() && l.on_triple_tap.is_empty() {
                None
            } else {
                self.render.source_of(rid)
            }
        })
    }

    /// Fire a picked event slot on the listener with the given source id, computing
    /// the [`PointerEvent`] in that widget's local space. Used for gestures that stay
    /// bound to their original target after the pointer moves (cancel, long-press).
    fn fire_source(
        &mut self,
        source: u64,
        point: Offset,
        button: PointerButton,
        pick: impl Fn(&RenderPointerListener) -> &[pebbles_render::TapCallback],
    ) -> bool {
        let Some(rid) = self.render.find_by_source(source) else { return false };
        let invokes = self
            .render
            .object_ref(rid)
            .downcast_ref::<RenderPointerListener>()
            .map(|l| Self::invokes_of(l, &pick))
            .unwrap_or_default();
        if invokes.is_empty() {
            return false;
        }
        let local = point - self.render.absolute_offset(rid);
        let event = PointerEvent {
            position: local,
            global: point,
            button,
            delta: Offset::ZERO,
            buttons: PointerEvent::bit(button),
        };
        for invoke in invokes {
            self.run_invoke(invoke, event);
        }
        true
    }

    /// Fire `on_tap_cancel` on the armed target.
    pub fn dispatch_tap_cancel(&mut self, source: u64) -> bool {
        self.fire_source(source, Offset::ZERO, PointerButton::Primary, |l| &l.on_tap_cancel)
    }

    /// The source id of the topmost long-press listener under `point`.
    pub fn long_press_target_at(&self, point: Offset) -> Option<u64> {
        let hits = self.render.hit_test(point);
        hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?;
            let wants = !l.on_long_press.is_empty()
                || !l.on_long_press_down.is_empty()
                || !l.on_long_press_start.is_empty()
                || !l.on_long_press_move.is_empty()
                || !l.on_long_press_up.is_empty()
                || !l.on_long_press_end.is_empty()
                || !l.on_long_press_cancel.is_empty();
            if wants { self.render.source_of(rid) } else { None }
        })
    }

    /// Long press: pointer contacted (may begin a long press).
    pub fn dispatch_long_press_down(&mut self, source: u64, point: Offset) -> bool {
        self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press_down)
    }
    /// Long press recognized: fires `on_long_press` + `on_long_press_start`.
    pub fn dispatch_long_press_begin(&mut self, source: u64, point: Offset) -> bool {
        let a = self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press);
        let b = self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press_start);
        a | b
    }
    /// Pointer moved during a long press.
    pub fn dispatch_long_press_move(&mut self, source: u64, point: Offset) -> bool {
        self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press_move)
    }
    /// Long press ended: fires `on_long_press_up` + `on_long_press_end`.
    pub fn dispatch_long_press_end(&mut self, source: u64, point: Offset) -> bool {
        let a = self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press_up);
        let b = self.fire_source(source, point, PointerButton::Primary, |l| &l.on_long_press_end);
        a | b
    }
    /// A pending long press was cancelled.
    pub fn dispatch_long_press_cancel(&mut self, source: u64) -> bool {
        self.fire_source(source, Offset::ZERO, PointerButton::Primary, |l| &l.on_long_press_cancel)
    }

    /// The source id of the topmost drag (pan) listener under `point`.
    pub fn pan_target_at(&self, point: Offset) -> Option<u64> {
        let hits = self.render.hit_test(point);
        hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?;
            if l.wants_pan() { self.render.source_of(rid) } else { None }
        })
    }

    /// The source id of the topmost axis-drag listener under `point` (the
    /// mutually-exclusive alternative to [`Ui::pan_target_at`](crate::Ui::pan_target_at)).
    pub fn axis_pan_target_at(&self, point: Offset) -> Option<u64> {
        let hits = self.render.hit_test(point);
        hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?;
            if l.wants_axis_drag() { self.render.source_of(rid) } else { None }
        })
    }

    /// A drag began on the target (primary press).
    pub fn dispatch_pan_start(&mut self, source: u64, point: Offset) -> bool {
        self.pan_at = Some((source, point));
        self.fire_source(source, point, PointerButton::Primary, |l| &l.on_pan_start)
    }
    /// The pointer moved during an active drag.
    pub fn dispatch_pan_update(&mut self, source: u64, point: Offset) -> bool {
        // How far since the last time (Flutter's `DragUpdateDetails.delta`).
        let from = self.pan_at.filter(|(s, _)| *s == source).map_or(point, |(_, at)| at);
        self.pan_at = Some((source, point));
        self.fire_source_delta(source, point, point - from, |l| &l.on_pan_update)
    }
    /// The drag ended (primary released).
    pub fn dispatch_pan_end(&mut self, source: u64, point: Offset) -> bool {
        self.pan_at = None;
        self.fire_source(source, point, PointerButton::Primary, |l| &l.on_pan_end)
    }

    // ----- content drag (drag-to-scroll viewports) -------------------------

    /// Whether a content drag is currently in progress (began with
    /// [`begin_content_drag`](Self::begin_content_drag)).
    pub fn content_drag_active(&self) -> bool {
        self.content_drag.is_some() || self.list_drag.is_some()
    }

    /// Claim a pointer drag as a **content drag** on a drag-scroll viewport under
    /// `point`. Arbitration: a pan-hungry descendant at the point wins — the
    /// viewport only claims drags nothing else wants (A4).
    pub fn begin_content_drag(&mut self, point: Offset) -> bool {
        if self.content_drag.is_some() || self.list_drag.is_some() || self.pan_target_at(point).is_some() {
            return false;
        }
        let hits = self.render.hit_test(point);
        let rid = hits.iter().rev().find_map(|&rid| {
            let s = self.render.object_ref(rid).downcast_ref::<RenderScroll>()?;
            s.drag_scroll.then_some(rid)
        });
        if let Some(rid) = rid {
            let now = self.clock_now();
            let (at, claimed) = self
                .render
                .object_mut(rid)
                .downcast_mut::<RenderScroll>()
                .map(|s| (drag_axis_pos(s.axis, point), s.drag_begin(drag_axis_pos(s.axis, point), now)))
                .unwrap_or((0.0, false));
            let _ = at;
            if claimed {
                self.content_drag = Some(rid);
            }
            return claimed;
        }
        // No imperative scroll view — fall back to a controlled (virtualized) list under
        // the point. This is what makes ListView/GridView finger-scroll on touch: the
        // drag routes to the list's offset signal (same path the wheel uses).
        let list = hits.iter().rev().find_map(|&rid| {
            let l = self.render.object_ref(rid).downcast_ref::<RenderList>()?;
            (l.drag_scroll && l.scrollable()).then_some((rid, l.id, drag_axis_pos(l.axis, point)))
        });
        if let Some((rid, id, at)) = list {
            self.list_drag = Some((rid, id, at));
            return true;
        }
        false
    }

    /// The pointer moved during a content drag: moves the content 1:1 (the
    /// rubber-band math lives in [`RenderScroll::drag_move`]) and fires any
    /// pull-to-refresh arm trigger (A5).
    pub fn update_content_drag(&mut self, point: Offset) -> bool {
        // Controlled list: route the finger delta to its offset signal (dragging the
        // content down — positive axis delta — scrolls toward the top, so `By(-delta)`).
        if let Some((rid, id, last)) = self.list_drag {
            let Some(axis) =
                self.render.try_object_mut(rid).and_then(|o| o.downcast_mut::<RenderList>()).map(|l| l.axis)
            else {
                self.list_drag = None;
                return false;
            };
            let at = drag_axis_pos(axis, point);
            let delta = at - last;
            self.list_drag = Some((rid, id, at));
            if delta == 0.0 {
                return false;
            }
            let moved = crate::scroll::dispatch(id, ScrollTo::By(-delta));
            if moved {
                self.scroll_moved(rid);
            }
            return moved;
        }
        let Some(rid) = self.content_drag else { return false };
        let now = self.clock_now();
        // The scroll view may have unmounted mid-drag (navigation, overlay close)
        // — drop the stale drag instead of indexing a freed node.
        let Some(moved) =
            self.render.try_object_mut(rid).and_then(|o| o.downcast_mut::<RenderScroll>()).map(|s| {
                let at = drag_axis_pos(s.axis, point);
                let moved = s.drag_move(at, now);
                s.refresh_update();
                moved
            })
        else {
            self.content_drag = None;
            return false;
        };
        if moved {
            self.scroll_moved(rid);
        }
        moved
    }

    /// End the content drag: estimates the fling velocity and lets the spring
    /// settle (or snap back from overscroll). An armed pull-to-refresh fires its
    /// release callback here. Frames keep ticking while the spring settles.
    pub fn end_content_drag(&mut self, point: Offset) -> bool {
        // Controlled list: apply the final delta and end. No fling in 0.1.0 — a
        // signal-driven fling is a backlog item; the offset settles where released.
        if let Some((rid, id, last)) = self.list_drag.take() {
            if let Some(axis) =
                self.render.try_object_mut(rid).and_then(|o| o.downcast_mut::<RenderList>()).map(|l| l.axis)
            {
                let delta = drag_axis_pos(axis, point) - last;
                if delta != 0.0 && crate::scroll::dispatch(id, ScrollTo::By(-delta)) {
                    self.scroll_moved(rid);
                }
            }
            return true;
        }
        let Some(rid) = self.content_drag.take() else { return false };
        let now = self.clock_now();
        // Unmounted mid-drag → nothing to settle; the drag is simply over.
        let ended = self
            .render
            .try_object_mut(rid)
            .and_then(|o| o.downcast_mut::<RenderScroll>())
            .map(|s| {
                let at = drag_axis_pos(s.axis, point);
                s.drag_move(at, now);
                s.refresh_end();
                s.drag_end(now)
            })
            .unwrap_or(false);
        if ended {
            self.scroll_anim.insert(rid);
            self.scroll_moved(rid);
        }
        ended
    }

    /// Monotonic seconds for drag velocity estimation. Production uses the wall
    /// clock; tests fix it with [`set_test_clock`](Self::set_test_clock) so fling
    /// velocities are deterministic.
    fn clock_now(&self) -> f64 {
        if let Some(t) = self.clock_override {
            t
        } else {
            // web_time, not std::time: SystemTime::now() panics on wasm.
            web_time::SystemTime::now()
                .duration_since(web_time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0)
        }
    }

    /// Fix the drag clock to `t` (test-only): drag/fling velocity estimates then
    /// use exactly this time base. Pass `None` to restore the wall clock.
    #[doc(hidden)]
    pub fn set_test_clock(&mut self, t: Option<f64>) {
        self.clock_override = t;
    }

    /// Fire an axis-drag event with a movement `delta` in the event.
    fn fire_source_delta(
        &mut self,
        source: u64,
        point: Offset,
        delta: Offset,
        pick: impl Fn(&RenderPointerListener) -> &[pebbles_render::TapCallback],
    ) -> bool {
        let Some(rid) = self.render.find_by_source(source) else { return false };
        let invokes = self
            .render
            .object_ref(rid)
            .downcast_ref::<RenderPointerListener>()
            .map(|l| Self::invokes_of(l, &pick))
            .unwrap_or_default();
        if invokes.is_empty() {
            return false;
        }
        let local = point - self.render.absolute_offset(rid);
        let event = PointerEvent {
            position: local,
            global: point,
            button: PointerButton::Primary,
            delta,
            buttons: PointerEvent::PRIMARY_BUTTON,
        };
        for invoke in invokes {
            self.run_invoke(invoke, event);
        }
        true
    }

    /// A vertical drag began (vertical axis won the slop).
    pub fn dispatch_vertical_drag_start(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_vertical_drag_start)
    }
    /// Pointer moved during a vertical drag.
    pub fn dispatch_vertical_drag_update(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_vertical_drag_update)
    }
    /// The vertical drag ended.
    pub fn dispatch_vertical_drag_end(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_vertical_drag_end)
    }
    /// A horizontal drag began (horizontal axis won the slop).
    pub fn dispatch_horizontal_drag_start(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_horizontal_drag_start)
    }
    /// Pointer moved during a horizontal drag.
    pub fn dispatch_horizontal_drag_update(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_horizontal_drag_update)
    }
    /// The horizontal drag ended.
    pub fn dispatch_horizontal_drag_end(&mut self, source: u64, point: Offset, delta: Offset) -> bool {
        self.fire_source_delta(source, point, delta, |l| &l.on_horizontal_drag_end)
    }

    /// Tertiary (middle) button pressed at `point`.
    pub fn dispatch_tertiary_down(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Middle, |l| &l.on_tertiary_tap_down)
    }
    /// Tertiary (middle) button released at `point`.
    pub fn dispatch_tertiary_up(&mut self, point: Offset) -> bool {
        self.fire_pointer(point, PointerButton::Middle, |l| &l.on_tertiary_tap_up)
    }

    /// Update hover state for the pointer at `point`, firing enter/exit callbacks as
    /// the set of hover-listeners under it changes (every one on the hit path). Identity is by element id (stable across
    /// rebuilds); exit actions are stored on enter so they fire reliably even after
    /// the widget restyles itself. A pointer staying over the same widget is a no-op.
    pub fn dispatch_hover(&mut self, point: Offset) -> bool {
        let hits = self.render.hover_test(point);
        // Every hover listener on the hit path, innermost first: (source, enter, exit, move).
        // Flutter's MouseTracker delivers enter/exit to each MouseRegion under the pointer,
        // not only the innermost, so an ancestor (a tooltip) still sees a hoverable child.
        #[allow(clippy::type_complexity)]
        let mut found: Vec<(u64, Vec<Invoke>, Vec<Invoke>, Vec<Invoke>, Offset)> = Vec::new();
        for &rid in hits.iter().rev() {
            let Some(listener) = self.render.object_ref(rid).downcast_ref::<RenderPointerListener>() else {
                continue;
            };
            if !listener.wants_hover() {
                continue;
            }
            let Some(source) = self.render.source_of(rid) else { continue };
            if found.iter().any(|f| f.0 == source) {
                continue;
            }
            let enters = Self::invokes_of(listener, |l| &l.on_enter);
            let exits = Self::invokes_of(listener, |l| &l.on_exit);
            let moves = Self::invokes_of(listener, |l| &l.on_move);
            found.push((source, enters, exits, moves, self.render.absolute_offset(rid)));
        }

        // Each listener gets the position in ITS local space (like every other pointer
        // callback); exits of a region that is gone from under the pointer use its last
        // known origin when it still exists.
        let hover_event = |origin: Offset| PointerEvent {
            position: point - origin,
            global: point,
            button: PointerButton::Primary,
            delta: Offset::ZERO,
            buttons: 0,
        };
        let mut fired = self.update_scrollbar_hover(point);

        // Exits first (regions the pointer left), innermost first.
        let old = std::mem::take(&mut self.hovered);
        let old_sources: Vec<u64> = old.iter().map(|t| t.source).collect();
        for target in old.into_iter().filter(|t| !found.iter().any(|f| f.0 == t.source)) {
            // Only fire the exit handlers if the element still exists. If it unmounted while
            // hovered (e.g. a click swapped the panel out from under the cursor), its handler
            // closures capture now-freed signals — invoking them would use-after-free. Keying
            // by the stable source (not the render id) means a mere re-render that reassigned
            // render ids still counts as "exists", so exit fires correctly.
            if let Some(rid) = self.render.find_by_source(target.source) {
                let event = hover_event(self.render.absolute_offset(rid));
                for invoke in target.exits {
                    self.run_invoke(invoke, event);
                    fired = true;
                }
            }
        }
        // Then enters for newly entered regions, and moves for all of them.
        let mut now_hovered = Vec::with_capacity(found.len());
        for (source, enters, exits, moves, origin) in found {
            let event = hover_event(origin);
            if !old_sources.contains(&source) {
                for invoke in enters {
                    self.run_invoke(invoke, event);
                    fired = true;
                }
            }
            for invoke in moves {
                self.run_invoke(invoke, event);
                fired = true;
            }
            now_hovered.push(HoverTarget { source, exits });
        }
        self.hovered = now_hovered;
        fired
    }

    /// The cursor icon the topmost hover-listener under `point` requests, if any.
    pub fn cursor_at(&self, point: Offset) -> Option<pebbles_render::Cursor> {
        // Over a scrollbar the arrow shows (the bar sits above the content), never the
        // I-beam / hand of the text or link beneath it.
        if self.scrollbar_at(point).is_some() {
            return None;
        }
        let hits = self.render.hover_test(point);
        hits.iter()
            .rev()
            .find_map(|&rid| self.render.object_ref(rid).downcast_ref::<RenderPointerListener>()?.cursor)
    }

    /// Activate the focused widget (Enter/Space). Returns whether handled.
    pub fn dispatch_activate(&mut self) -> bool {
        crate::focus::activate_focused()
    }

    /// Route a keyboard edit intent to the focused text editor. Returns whether an
    /// editor consumed it.
    pub fn dispatch_key(&mut self, key: crate::keyboard::KeyInput) -> bool {
        crate::focus::dispatch_key(key)
    }

    /// Offer a raw key event (down / repeat / up) to the focused widget's
    /// [`on_key_event`](crate::focus::FocusNode::on_key_event) handler — the first stage
    /// of key routing, before [`dispatch_key`](Self::dispatch_key).
    pub fn dispatch_key_event(
        &mut self,
        event: &crate::keyboard::KeyEvent,
    ) -> crate::keyboard::KeyEventResult {
        crate::focus::dispatch_key_event(event)
    }

    /// Whether the focused node is a text editor (shell key-routing precedence).
    pub fn focused_is_editor(&self) -> bool {
        crate::focus::focused_is_editor()
    }

    /// Move keyboard focus to the next (`forward`) or previous focusable (Tab).
    pub fn focus_move(&mut self, forward: bool) -> bool {
        crate::focus::focus_move(self.ui_id, forward)
    }

    /// Scroll the topmost scrollable under `point` by `delta` (logical px). Returns
    /// `true` if an offset actually changed (caller should relayout + redraw).
    ///
    /// The wheel arrives as a vertical delta, so a vertical scrollable is preferred:
    /// we bubble PAST an axis-mismatched scrollable (e.g. a horizontal carousel) rather
    /// than let it steal a vertical wheel. Only if no vertical scrollable takes it do we
    /// fall back to any axis, so a lone horizontal list still wheels when it's the only
    /// option.
    pub fn dispatch_scroll(&mut self, point: Offset, delta: f64) -> bool {
        self.scroll_pass(point, delta, Some(Axis::Vertical)) || self.scroll_pass(point, delta, None)
    }

    /// Scroll the innermost HORIZONTAL scrollable under `point` by `delta` px (a
    /// sideways wheel / trackpad swipe, or Shift+wheel). Never falls back to a vertical
    /// viewport.
    pub fn dispatch_scroll_horizontal(&mut self, point: Offset, delta: f64) -> bool {
        self.scroll_pass(point, delta, Some(Axis::Horizontal))
    }

    /// A wheel / trackpad delta (`x` right, `y` down, logical px) at `point`, as the
    /// browser and every desktop toolkit route it: Shift turns a vertical-only wheel
    /// into a horizontal scroll; otherwise each axis goes to the innermost viewport of
    /// that axis (vertical keeps its fallback to any axis). Returns whether anything
    /// scrolled.
    pub fn dispatch_wheel(&mut self, point: Offset, delta: Offset) -> bool {
        let (dx, dy) =
            if crate::keyboard::shift_held() && delta.x == 0.0 { (delta.y, 0.0) } else { (delta.x, delta.y) };
        let h = dx != 0.0 && self.dispatch_scroll_horizontal(point, dx);
        let v = dy != 0.0 && self.dispatch_scroll(point, dy);
        h || v
    }

    /// The nodes a wheel at `point` may go to, root → leaf: the topmost wheel-relevant
    /// node under the pointer (a pointer listener, scroll view or list) and its
    /// ancestors — as the browser and Flutter route a wheel. `hit_test` also returns
    /// nodes painted BEHIND the topmost content (siblings under a dialog, the editor under
    /// a popup); those must never receive it. Non-interactive layers (an empty overlay
    /// host, a decoration) don't pick the target, so they can't swallow the wheel.
    fn wheel_hits(&self, point: Offset) -> Vec<RenderId> {
        let hits = self.render.hit_test(point);
        let relevant = |rid: RenderId| {
            let o = self.render.object_ref(rid);
            o.downcast_ref::<RenderPointerListener>().is_some()
                || o.downcast_ref::<RenderScroll>().is_some()
                || o.downcast_ref::<RenderList>().is_some()
        };
        let Some(&top) = hits.iter().rev().find(|&&rid| relevant(rid)) else {
            return hits;
        };
        let mut chain = std::collections::HashSet::new();
        let mut cur = Some(top);
        while let Some(id) = cur {
            chain.insert(id);
            cur = self.render.parent(id);
        }
        hits.into_iter().filter(|id| chain.contains(id)).collect()
    }

    /// One hit-test walk (leaf → root) applying `delta` to the first scrollable that
    /// matches `want` (any axis when `None`) and isn't already pinned at its edge.
    fn scroll_pass(&mut self, point: Offset, delta: f64, want: Option<Axis>) -> bool {
        let hits = self.wheel_hits(point);
        for &rid in hits.iter().rev() {
            // Imperative scroll view: nudge its spring target directly.
            if let Some(s) = self.render.object_ref(rid).downcast_ref::<RenderScroll>() {
                if want.is_some_and(|a| a != s.axis) {
                    continue; // wrong axis for this wheel — let a matching ancestor take it
                }
                if s.at_edge(delta) {
                    continue; // bubble to an ancestor scroll view
                }
                let before = (s.offset, s.target);
                let moved = self
                    .render
                    .object_mut(rid)
                    .downcast_mut::<RenderScroll>()
                    .is_some_and(|s| s.scroll_by(delta));
                if pebbles_render::scroll_debug()
                    && let Some(s) = self.render.object_ref(rid).downcast_ref::<RenderScroll>()
                {
                    eprintln!(
                        "[scroll] wheel {delta:+.1} -> {rid:?} {:?} offset {:.1} target {:.1} -> {:.1} max {:.1} moved={moved}",
                        s.axis, before.0, before.1, s.target, s.max_offset
                    );
                }
                if moved {
                    self.scroll_anim.insert(rid);
                    self.scroll_moved(rid);
                }
                return moved;
            }
            // Controlled (virtualized) list: route to its offset signal.
            if let Some(list) = self.render.object_ref(rid).downcast_ref::<RenderList>() {
                if want.is_some_and(|a| a != list.axis) {
                    continue;
                }
                if list.at_edge(delta) {
                    continue;
                }
                if pebbles_render::scroll_debug() {
                    eprintln!("[scroll] wheel {delta:+.1} -> list {rid:?} {:?}", list.axis);
                }
                return crate::scroll::dispatch(list.id, ScrollTo::By(delta));
            }
        }
        false
    }

    /// A scroll offset changed: re-position the clipped content (a paint-time
    /// concern) and request paint. Scrolling NEVER relayouts the content — layout
    /// runs only when the viewport or the content itself changes. The content
    /// child keeps the size/offsets of its last layout; only its offset within
    /// the (clipping) viewport moves.
    fn scroll_moved(&mut self, rid: RenderId) {
        let Some((axis, off)) = self
            .render
            .try_object_mut(rid)
            .and_then(|o| o.downcast_mut::<RenderScroll>())
            .map(|s| (s.axis, s.offset))
        else {
            return;
        };
        let child_offset = match axis {
            Axis::Vertical => Offset::new(0.0, -off),
            Axis::Horizontal => Offset::new(-off, 0.0),
        };
        self.render.set_scrolled_child_offset(rid, child_offset);
        self.render.mark_needs_paint(rid);
    }

    /// Advance every animating scroll spring by `dt`. Returns whether any are still
    /// moving (the shell keeps requesting frames while true).
    pub fn tick_scrolls(&mut self, dt: f64) -> bool {
        if self.scroll_anim.is_empty() {
            return false;
        }
        for rid in self.scroll_anim.iter().copied().collect::<Vec<_>>() {
            // The node may have unmounted mid-spring (navigation while the wheel
            // momentum is still settling) — drop the dead spring, touch nothing.
            let still = self
                .render
                .try_object_mut(rid)
                .and_then(|o| o.downcast_mut::<RenderScroll>())
                .map(|s| s.tick(dt));
            match still {
                Some(still) => {
                    self.scroll_moved(rid);
                    if !still {
                        self.scroll_anim.remove(&rid);
                    }
                }
                None => {
                    self.scroll_anim.remove(&rid);
                }
            }
        }
        !self.scroll_anim.is_empty()
    }

    /// The viewport extent of the innermost scroll view under `point`.
    fn viewport_under(&self, point: Offset) -> Option<f64> {
        self.render.hit_test(point).iter().rev().find_map(|&rid| {
            if let Some(s) = self.render.object_ref(rid).downcast_ref::<RenderScroll>() {
                return Some(s.viewport_extent);
            }
            self.render.object_ref(rid).downcast_ref::<RenderList>().map(|l| l.viewport())
        })
    }

    /// Keyboard page scroll (`sign` = +1 down / -1 up) on the scroll view under
    /// `point`. Scrolls ~85% of a viewport.
    pub fn scroll_page(&mut self, point: Offset, sign: f64) -> bool {
        match self.viewport_under(point) {
            Some(vp) => self.dispatch_scroll(point, sign * vp * 0.85),
            None => false,
        }
    }

    /// Keyboard line scroll (`sign` = +1 down / -1 up).
    pub fn scroll_line(&mut self, point: Offset, sign: f64) -> bool {
        self.dispatch_scroll(point, sign * 48.0)
    }

    /// Keyboard Home/End — jump to the start or end of the scroll view under `point`.
    pub fn scroll_to_end(&mut self, point: Offset, end: bool) -> bool {
        let hits = self.render.hit_test(point);
        for &rid in hits.iter().rev() {
            if self.render.object_ref(rid).is::<RenderScroll>() {
                if let Some(s) = self.render.object_mut(rid).downcast_mut::<RenderScroll>() {
                    let to = if end { s.max_offset } else { 0.0 };
                    s.scroll_to(to);
                    self.scroll_anim.insert(rid);
                    self.scroll_moved(rid);
                }
                return true;
            }
            if let Some(list) = self.render.object_ref(rid).downcast_ref::<RenderList>() {
                let frac = if end { 1.0 } else { 0.0 };
                return crate::scroll::dispatch(list.id, ScrollTo::ToFraction(frac));
            }
        }
        false
    }

    /// The innermost scroll view under `point` whose scrollbar strip contains it. The
    /// walk goes leaf → root and skips scroll views whose bar is elsewhere, so an outer
    /// viewport's bar is still reachable over a nested scroll view of the other axis
    /// (an editor's vertical bar over its horizontally scrolling text).
    fn scrollbar_at(&self, point: Offset) -> Option<RenderId> {
        self.scrollbar_in(&self.render.hit_test(point), point)
    }

    fn scrollbar_in(&self, hits: &[RenderId], point: Offset) -> Option<RenderId> {
        // Only viewports on the topmost hit's ancestor chain: `hits` holds every layer under
        // the point, and a bar painted beneath another layer (a select menu over a table's
        // scrollbar) must not take the press from it.
        std::iter::successors(hits.last().copied(), |&id| self.render.parent(id)).find(|&rid| {
            let local = point - self.render.absolute_offset(rid);
            let size = self.render.size_of(rid);
            let obj = self.render.object_ref(rid);
            if let Some(s) = obj.downcast_ref::<RenderScroll>() {
                return s.scrollbar_hit(local, size);
            }
            obj.downcast_ref::<RenderList>().is_some_and(|l| l.scrollbar_hit(local, size))
        })
    }

    /// Whether `point` lands on a viewport's scrollbar strip (a press there grabs the
    /// bar rather than the content under it).
    pub fn over_scrollbar(&self, point: Offset) -> bool {
        self.scrollbar_at(point).is_some()
    }

    /// Begin a scrollbar drag if `point` lands on a viewport's scrollbar strip.
    /// Returns whether one was grabbed (the shell then routes moves to it). A press on
    /// the thumb grabs it where pressed; a press on the track centres the thumb there.
    pub fn begin_scrollbar_drag(&mut self, point: Offset) -> bool {
        let Some(rid) = self.scrollbar_at(point) else { return false };
        let local = point - self.render.absolute_offset(rid);
        let size = self.render.size_of(rid);
        if let Some(s) = self.render.object_mut(rid).downcast_mut::<RenderScroll>() {
            s.bar_press(local, size);
        } else if let Some(l) = self.render.object_mut(rid).downcast_mut::<RenderList>() {
            l.bar_press(local, size);
        }
        self.scrollbar_drag = Some(rid);
        self.update_scrollbar_drag(point);
        self.render.mark_needs_paint(rid);
        true
    }

    /// Update the scrollbar hover state for the pointer at `point` (hover colour on the
    /// bar under it, cleared elsewhere). Returns whether anything needs a repaint.
    pub fn update_scrollbar_hover(&mut self, point: Offset) -> bool {
        let dragging = self.scrollbar_drag.is_some();
        let hits = self.render.hit_test(point);
        // The `OnHover` bar shows while the pointer is over its viewport (kept during a drag).
        let over = if dragging {
            self.viewport_hover
        } else {
            hits.iter().rev().copied().find(|&rid| {
                self.render
                    .object_ref(rid)
                    .downcast_ref::<RenderScroll>()
                    .is_some_and(|s| s.scrollbar.policy == pebbles_render::ScrollbarPolicy::OnHover)
            })
        };
        let mut changed = false;
        if over != self.viewport_hover {
            for (rid, on) in [(self.viewport_hover, false), (over, true)] {
                let Some(rid) = rid.filter(|r| self.render.contains(*r)) else { continue };
                if let Some(s) = self.render.object_mut(rid).downcast_mut::<RenderScroll>() {
                    s.viewport_hover = on;
                }
                self.render.mark_needs_paint(rid);
            }
            self.viewport_hover = over;
            changed = true;
        }
        let now = if dragging { self.scrollbar_hover } else { self.scrollbar_in(&hits, point) };
        if now == self.scrollbar_hover {
            return changed;
        }
        let set = |ui: &mut Self, rid: RenderId, on: bool| {
            if !ui.render.contains(rid) {
                return;
            }
            let obj = ui.render.object_mut(rid);
            if let Some(s) = obj.downcast_mut::<RenderScroll>() {
                s.set_bar_hover(on);
            } else if let Some(l) = obj.downcast_mut::<RenderList>() {
                l.bar_hover = on;
            }
            ui.render.mark_needs_paint(rid);
        };
        if let Some(old) = self.scrollbar_hover.take() {
            set(self, old, false);
        }
        if let Some(new) = now {
            set(self, new, true);
        }
        self.scrollbar_hover = now;
        true
    }

    /// Whether the pointer is over a scrollbar (the shell shows the arrow cursor there,
    /// not the I-beam of the text under it).
    pub fn scrollbar_hovered(&self) -> bool {
        self.scrollbar_hover.is_some() || self.scrollbar_drag.is_some()
    }

    /// Update the active scrollbar drag to `point`. Returns whether it scrolled.
    pub fn update_scrollbar_drag(&mut self, point: Offset) -> bool {
        let Some(rid) = self.scrollbar_drag else { return false };
        // The scroll view may have unmounted mid-drag (e.g. its overlay closed on a
        // wheel/resize). Drop the stale drag instead of indexing a freed node.
        if !self.render.contains(rid) {
            self.scrollbar_drag = None;
            return false;
        }
        let local = point - self.render.absolute_offset(rid);
        let size = self.render.size_of(rid);
        // Imperative scroll view.
        if let Some(s) = self.render.object_mut(rid).downcast_mut::<RenderScroll>() {
            let changed = s.set_offset_from_point(local, size);
            if changed {
                self.scroll_moved(rid);
            }
            return changed;
        }
        // Controlled list: map to a fraction and route to its offset signal.
        if let Some(list) = self.render.object_ref(rid).downcast_ref::<RenderList>() {
            let frac = list.fraction_at(local);
            return crate::scroll::dispatch(list.id, ScrollTo::ToFraction(frac));
        }
        false
    }

    /// End any active scrollbar drag.
    pub fn end_scrollbar_drag(&mut self) {
        if let Some(rid) = self.scrollbar_drag
            && self.render.contains(rid)
        {
            if let Some(s) = self.render.object_mut(rid).downcast_mut::<RenderScroll>() {
                s.end_scroll_activity(); // fire the closing ScrollEvent::End
            } else if let Some(l) = self.render.object_mut(rid).downcast_mut::<RenderList>() {
                l.bar_grab = None;
            }
            self.render.mark_needs_paint(rid); // drop the active colour
        }
        self.scrollbar_drag = None;
    }

    /// Whether a scrollbar drag is currently active.
    pub fn scrollbar_dragging(&self) -> bool {
        self.scrollbar_drag.is_some()
    }
}

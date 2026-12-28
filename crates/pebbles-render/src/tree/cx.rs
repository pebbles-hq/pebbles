//! The traversal contexts handed to `RenderObject` — [`LayoutCx`], [`IntrinsicCx`],
//! and [`PaintCx`]. Each owns a borrow of the [`RenderTree`](super::RenderTree) and
//! exposes exactly the operations an object needs (enumerate / lay out / measure / paint
//! children). Split out of `tree.rs` as a CHILD module so it keeps direct access to the
//! tree's private internals while `tree.rs` stays focused on the arena + reconcile.

use super::*;

/// Traversal context handed to [`RenderObject::layout`]. It exposes exactly the
/// operations a parent needs — enumerate children, lay a child out under
/// constraints, position it — while owning a `&mut` borrow of the whole tree.
pub struct LayoutCx<'a> {
    pub(super) tree: &'a mut RenderTree,
    pub(super) current: RenderId,
    /// Font/layout contexts for text render objects.
    pub text: &'a mut TextEnv,
}

impl LayoutCx<'_> {
    /// A waker for the object being laid out: pushing its id marks it for layout at the
    /// tree's next `layout()` (a scroll view's controller uses it for `scroll_to`).
    pub(crate) fn layout_waker(&self) -> (std::rc::Rc<std::cell::RefCell<Vec<RenderId>>>, RenderId) {
        (self.tree.scroll_wake.clone(), self.current)
    }

    /// The node of the object being laid out.
    pub(crate) fn id(&self) -> RenderId {
        self.current
    }

    /// The object being laid out follows a target: the tree places it once everything is laid out.
    pub(crate) fn follow(&mut self) {
        if !self.tree.followers.contains(&self.current) {
            self.tree.followers.push(self.current);
        }
    }

    /// The children of the object currently being laid out, in paint order.
    pub fn children(&self) -> SmallVec<[RenderId; 4]> {
        self.tree.nodes[self.current].children.clone()
    }

    pub fn child_count(&self) -> usize {
        self.tree.nodes[self.current].children.len()
    }

    /// Lay `child` out under `constraints`, returning (and recording) its size.
    /// This is the re-entrant call: `child`'s object is lifted out of the arena
    /// for the duration so the recursion holds a hole-free `&mut RenderTree`.
    pub fn layout_child(&mut self, child: RenderId, constraints: BoxConstraints) -> Size {
        // Clean-subtree early-out: nothing below this node is dirty (dirt marks
        // propagate to the root) and the constraints are byte-identical to the
        // last pass — the stored size is still the answer. This is what makes a
        // local change O(dirty path) instead of O(tree).
        {
            let node = &self.tree.nodes[child];
            if !node.needs_layout && node.last_constraints == Some(constraints) {
                crate::stats::bump_layout_skip();
                return node.size;
            }
        }
        crate::stats::bump_layout();
        // Layout runs top-down, so every boundary enclosing this node ran too: dropping
        // this node's retained layer covers any size/offset change below it.
        self.tree.nodes[child].layer_valid.set(false);
        // Clear any parent-applied transform; a parent that wants one re-sets it with
        // `set_child_transform` after this call (so stale transforms never linger).
        self.tree.nodes[child].layout_transform = None;
        let mut object = self.tree.nodes[child].object.take().expect("child object present during layout");
        let size = {
            let mut cx = LayoutCx { tree: &mut *self.tree, current: child, text: &mut *self.text };
            object.layout(&mut cx, constraints)
        };
        // A non-finite (∞/NaN) size is always a bug — a widget filled an unbounded
        // constraint (e.g. a fill/stretch inside a scroll view) or divided by zero.
        // It would become a NaN path coordinate the renderer has to drop, so clamp it
        // here at the one
        // chokepoint every child size passes through. The clamp target is the
        // finite max constraint, else 0.
        let clean = sanitize_size(size, constraints);
        if clean != size && pebbles_foundation::log::dev_mode() {
            let name = object.debug_name();
            // The deepest node lays out first, so the first clamp of a frame names
            // the SOURCE widget. Throttled so it doesn't spam every frame.
            if clamp_should_log(name) {
                pebbles_foundation::log::warn(
                    pebbles_foundation::log::Cat::Layout,
                    format!(
                        "clamped non-finite size on {name}: {}×{} → {}×{} (a fill/stretch in an \
                         unbounded constraint, or a divide-by-zero — fix the widget's sizing)",
                        size.width, size.height, clean.width, clean.height
                    ),
                );
            }
        }
        let size = clean;
        let node = &mut self.tree.nodes[child];
        node.object = Some(object);
        node.size = size;
        node.needs_layout = false;
        node.last_constraints = Some(constraints);
        size
    }

    /// Ask `child` for its intrinsic extent on `axis` (see
    /// [`RenderObject::intrinsic`]), with `cross_extent` fixed on the perpendicular
    /// axis. The intrinsic-objects ([`crate::objects::RenderIntrinsicWidth`]) drive layout from
    /// this; ordinary parents rarely need it.
    pub fn child_intrinsic(&mut self, child: RenderId, axis: Axis, cross_extent: f64) -> Option<f64> {
        self.measure_child(child, axis, cross_extent, false, false)
    }

    /// Like [`child_intrinsic`](Self::child_intrinsic) but CSS max-content (Flutter's `getMaxIntrinsicWidth`): the size the
    /// child takes when nothing makes it smaller. A text's width is its longest line unwrapped, and its height at
    /// `cross_extent` counts `max_lines`; a wrap puts everything on one line.
    pub fn child_max_content(&mut self, child: RenderId, axis: Axis, cross_extent: f64) -> Option<f64> {
        self.measure_child(child, axis, cross_extent, false, true)
    }

    /// Like [`child_intrinsic`](Self::child_intrinsic) but CSS min-content: the smallest size the
    /// child can take without its content overflowing (a flex item's `min-width: auto` floor).
    /// A fixed-size box with no content is 0, and clipping text (ellipsis) is 0.
    pub fn child_min_content(&mut self, child: RenderId, axis: Axis, cross_extent: f64) -> Option<f64> {
        self.measure_child(child, axis, cross_extent, true, false)
    }

    fn measure_child(
        &mut self,
        child: RenderId,
        axis: Axis,
        cross_extent: f64,
        min_content: bool,
        max_content: bool,
    ) -> Option<f64> {
        let object =
            self.tree.nodes[child].object.take().expect("child object present during intrinsic measurement");
        let result = {
            let mut cx = IntrinsicCx {
                tree: &mut *self.tree,
                current: child,
                text: &mut *self.text,
                min_content,
                max_content,
                clips: min_content,
            };
            object.intrinsic(&mut cx, axis, cross_extent)
        };
        let node = &mut self.tree.nodes[child];
        node.object = Some(object);
        result
    }

    /// Position an already-laid-out `child` relative to the current object's origin.
    pub fn set_child_offset(&mut self, child: RenderId, offset: Offset) {
        self.tree.nodes[child].offset = offset;
    }

    /// Apply an affine to `child`'s whole subtree (paint + hit-test), on top of the
    /// child's own [`RenderObject::transform`] — the affine generalization of
    /// [`set_child_offset`](Self::set_child_offset). Cleared before each layout, so
    /// re-set it every pass. Backs `Flow`'s per-child transforms.
    pub fn set_child_transform(&mut self, child: RenderId, transform: Affine) {
        self.tree.nodes[child].layout_transform = Some(transform);
    }

    pub fn child_size(&self, child: RenderId) -> Size {
        self.tree.nodes[child].size
    }

    /// Read a child's typed parent data (e.g. a flex factor), if present and of
    /// the requested type.
    pub fn child_parent_data<T: 'static>(&self, child: RenderId) -> Option<&T> {
        self.tree.nodes[child].parent_data.as_ref().and_then(|d| d.downcast_ref::<T>())
    }

    /// Ask `child` for its first text baseline, in this parent's coordinate space
    /// (the child's own baseline plus its top offset). See
    /// [`RenderObject::baseline`].
    pub fn child_baseline(&mut self, child: RenderId) -> Option<f64> {
        let offset = self.tree.nodes[child].offset;
        self.child_own_baseline(child).map(|b| b + offset.y)
    }

    /// `child`'s baseline in its own space (no parent offset). A parent that has not
    /// placed the child yet this pass (flex, `Baseline`) must use this: the stored
    /// offset is still the previous pass's.
    pub fn child_own_baseline(&mut self, child: RenderId) -> Option<f64> {
        let object = self.tree.nodes[child].object.take().expect("child object present");
        let result = {
            let mut cx = LayoutCx { tree: &mut *self.tree, current: child, text: &mut *self.text };
            object.baseline(&mut cx)
        };
        self.tree.nodes[child].object = Some(object);
        result
    }
}

/// Traversal context handed to [`RenderObject::intrinsic`]. Mirrors [`LayoutCx`]'s
/// arena discipline: a parent asks for its children's intrinsic extents through
/// the context, which lifts each child's object out of the arena for the duration.
pub struct IntrinsicCx<'a> {
    pub(super) tree: &'a mut RenderTree,
    pub(super) current: RenderId,
    /// Font/layout contexts for text render objects.
    pub text: &'a mut TextEnv,
    /// Set while a flex measures a CSS min-content floor (see [`LayoutCx::child_min_content`]).
    pub min_content: bool,
    /// Set while a parent measures CSS max-content (see [`LayoutCx::child_max_content`]).
    pub max_content: bool,
    /// With `min_content`: whether this object may itself clip (CSS `overflow: hidden`, so ellipsis text
    /// floors at 0). A flex/wrap clears it for its children: clipping text inside a container still
    /// contributes its nowrap width to the container's min-content.
    pub clips: bool,
}

impl IntrinsicCx<'_> {
    /// The children of the object currently being measured, in paint order.
    pub fn children(&self) -> SmallVec<[RenderId; 4]> {
        self.tree.nodes[self.current].children.clone()
    }

    /// The parent data a flex gave `child`, so a flex can tell its shrinkable items apart while measuring.
    pub fn child_parent_data<T: 'static>(&self, child: RenderId) -> Option<&T> {
        self.tree.nodes[child].parent_data.as_ref().and_then(|d| d.downcast_ref::<T>())
    }

    /// Ask `child` for its intrinsic extent on `axis`, given `cross_extent` fixed
    /// on the perpendicular axis (infinite when unconstrained). `None` when the
    /// child has no intrinsic notion.
    pub fn child_intrinsic(&mut self, child: RenderId, axis: Axis, cross_extent: f64) -> Option<f64> {
        self.measure(child, axis, cross_extent, false)
    }

    /// [`child_intrinsic`](Self::child_intrinsic) for a container that sums or maxes its children: they
    /// no longer count as the clipping item themselves (see [`clips`](Self::clips)).
    pub fn child_intrinsic_nested(&mut self, child: RenderId, axis: Axis, cross_extent: f64) -> Option<f64> {
        self.measure(child, axis, cross_extent, true)
    }

    fn measure(&mut self, child: RenderId, axis: Axis, cross_extent: f64, nested: bool) -> Option<f64> {
        let object = self.tree.nodes[child].object.take().expect("child object present during intrinsics");
        let result = {
            let mut cx = IntrinsicCx {
                tree: &mut *self.tree,
                current: child,
                text: &mut *self.text,
                min_content: self.min_content,
                max_content: self.max_content,
                clips: self.clips && !nested,
            };
            object.intrinsic(&mut cx, axis, cross_extent)
        };
        let node = &mut self.tree.nodes[child];
        node.object = Some(object);
        result
    }
}

/// Traversal context handed to [`RenderObject::paint`]. It carries the mutable,
/// backend-agnostic [`Scene`](crate::paint::Scene) being built, a shared borrow of the tree,
/// and the id of the object currently painting (so it can read its own size and children).
pub struct PaintCx<'a> {
    /// The backend-agnostic drawing surface (see [`crate::paint`]). RenderObjects call
    /// its verbs (`fill`, `stroke`, `push_layer`, `draw_glyphs`, …) and never name a
    /// concrete GPU scene, so the rasterizer is swappable.
    pub scene: crate::paint::Painter<'a>,
    /// Font/layout contexts + the window's shape cache (P5.2): paint-time
    /// shaping access, so lazily materialized text (a huge field's line table)
    /// shapes lines the moment they scroll into view.
    pub text: &'a mut TextEnv,
    pub(super) tree: &'a RenderTree,
    pub(super) current: RenderId,
    /// The window-space rect anything painted from here can possibly show in —
    /// the window rect, narrowed by each clipping ancestor (scroll viewports,
    /// clip-rrects, opacity layers). `paint_child` culls subtrees against it.
    pub(super) visible: Rect,
    /// Corrective-relayout requests (see [`RenderTree::paint`]).
    pub(super) relayout: &'a std::cell::RefCell<SmallVec<[RenderId; 2]>>,
    /// Set when something painted into the current recording is volatile
    /// ([`RenderObject::paint_is_volatile`]): the enclosing repaint boundaries must not
    /// keep their layer.
    pub(super) volatile: &'a std::cell::Cell<bool>,
    /// Window-space position of the current recording's origin: a retained layer records
    /// at its LOCAL origin, so paint offsets inside it are relative to this.
    pub(super) origin: Offset,
    /// See [`line_scale`](Self::line_scale).
    pub(super) line_scale: Option<f64>,
}
impl PaintCx<'_> {
    /// Under a zoom ([`RenderObject::line_scale`]): how many device pixels a unit has here. Lines are then whole device pixels wide and
    /// never thinner than one.
    pub fn line_scale(&self) -> Option<f64> {
        self.line_scale
    }

    /// The size of the object currently painting (computed during layout).
    pub fn size(&self) -> Size {
        self.tree.nodes[self.current].size
    }

    /// The children of the object currently painting, in paint order.
    pub fn children(&self) -> SmallVec<[RenderId; 4]> {
        self.tree.nodes[self.current].children.clone()
    }

    /// The visible window (in window space) painting is currently culled against.
    pub fn visible(&self) -> Rect {
        self.visible
    }

    /// Request a **corrective relayout** for the object currently painting: a
    /// lazy paint-time measurement (P5.2) changed geometry the last layout pass
    /// only estimated. The node is marked `needs_layout` after this paint and
    /// one more frame is scheduled — the estimate-then-measure settle loop.
    pub fn request_relayout(&mut self) {
        self.relayout.borrow_mut().push(self.current);
    }

    /// Paint `child` at the given **absolute** window offset. If the child object
    /// declares a `transform`, its subtree is painted into a fresh scene at the
    /// local origin and appended transformed, so rotation/scale affect the whole
    /// subtree (matching the inverse mapping in hit-testing).
    ///
    /// This is the ONE viewport-culling chokepoint: a subtree whose
    /// [`paint_bounds`](RenderObject::paint_bounds) cannot intersect the visible
    /// window is skipped entirely — nothing offscreen is ever encoded into the
    /// scene. Each child is judged by its OWN bounds (children may overflow their
    /// parent); a pure-translation transform folds into the offset with no
    /// sub-scene cost.
    pub fn paint_child(&mut self, child: RenderId, absolute_offset: Offset) {
        self.paint_child_impl(child, absolute_offset, false);
    }

    /// Like [`paint_child`](Self::paint_child), but treats `child` as a repaint boundary
    /// whatever its object says (scroll viewports retain their content this way).
    pub fn paint_child_as_boundary(&mut self, child: RenderId, absolute_offset: Offset) {
        self.paint_child_impl(child, absolute_offset, true);
    }

    /// [`paint_child_clipped`](Self::paint_child_clipped) with `child` as a repaint
    /// boundary (see [`paint_child_as_boundary`](Self::paint_child_as_boundary)).
    pub fn paint_child_clipped_as_boundary(&mut self, child: RenderId, absolute_offset: Offset, clip: Rect) {
        let saved = self.visible;
        self.visible = Rect::new(
            saved.x0.max(clip.x0),
            saved.y0.max(clip.y0),
            saved.x1.min(clip.x1),
            saved.y1.min(clip.y1),
        );
        self.paint_child_impl(child, absolute_offset, true);
        self.visible = saved;
    }

    /// The window-space position of `offset` (a paint offset handed to this object): paint
    /// inside a retained layer is recorded relative to the layer's origin. Only for side
    /// channels that need window coordinates (the IME caret); never for drawing.
    pub fn window_offset(&self, offset: Offset) -> Offset {
        self.origin + offset
    }

    fn paint_child_impl(&mut self, child: RenderId, absolute_offset: Offset, force_boundary: bool) {
        let node = &self.tree.nodes[child];
        let Some(object) = node.object.as_deref() else { return };
        let boundary = force_boundary
            || object.is_repaint_boundary()
            || (object.is_container_repaint_boundary() && !node.children.is_empty());
        if object.paint_is_volatile() {
            self.volatile.set(true);
        }
        let line_scale = object.line_scale().or(self.line_scale);
        let local = node.paint_rect;
        if let Some(h) = object.projection(node.size) {
            // 09 §10.7 (L66): the subtree paints in local space into a projected layer.
            crate::stats::bump_painted();
            let placed = h.then(&crate::paint::Projective::from_affine(Affine::translate((
                absolute_offset.x,
                absolute_offset.y,
            ))));
            let mut sub_scene = crate::paint::scene();
            let mut sub = PaintCx {
                scene: crate::paint::Painter::new(&mut sub_scene),
                text: &mut *self.text,
                tree: self.tree,
                current: child,
                visible: Rect::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY),
                relayout: self.relayout,
                volatile: self.volatile,
                origin: self.origin,
                line_scale,
            };
            object.paint(&mut sub, Offset::ZERO);
            self.scene.push_projected_layer(placed, local, None::<&Rect>);
            self.scene.append(&sub_scene, None);
            self.scene.pop_layer();
            return;
        }
        match node_transform(node) {
            // Pure translation: no sub-scene, no bbox math — fold into the offset.
            Some(t) if is_translation(t) => {
                let c = t.as_coeffs();
                let at = absolute_offset + Offset::new(c[4], c[5]);
                let world = Rect::new(local.x0 + at.x, local.y0 + at.y, local.x1 + at.x, local.y1 + at.y);
                if !overlaps(world, self.visible) {
                    crate::stats::bump_culled();
                    return;
                }
                crate::stats::bump_painted();
                if boundary {
                    self.paint_layer(child, object, at, line_scale);
                    return;
                }
                let mut sub = PaintCx {
                    scene: self.scene.reborrow(),
                    text: &mut *self.text,
                    tree: self.tree,
                    current: child,
                    visible: self.visible,
                    relayout: self.relayout,
                    volatile: self.volatile,
                    origin: self.origin,
                    line_scale,
                };
                object.paint(&mut sub, at);
            }
            Some(local_t) => {
                let placement = Affine::translate((absolute_offset.x, absolute_offset.y)) * local_t;
                if !overlaps(placement.transform_rect_bbox(local), self.visible) {
                    crate::stats::bump_culled();
                    return;
                }
                crate::stats::bump_painted();
                // Map the visible window into the subtree's local space so nested
                // culling keeps working under the transform; a degenerate matrix
                // disables culling for the subtree rather than mis-culling it.
                let local_visible = if placement.determinant().abs() > 1e-9 {
                    placement.inverse().transform_rect_bbox(self.visible)
                } else {
                    Rect::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY)
                };
                let mut sub_scene = crate::paint::scene();
                let mut sub = PaintCx {
                    scene: crate::paint::Painter::new(&mut sub_scene),
                    text: &mut *self.text,
                    tree: self.tree,
                    current: child,
                    visible: local_visible,
                    relayout: self.relayout,
                    volatile: self.volatile,
                    origin: self.origin,
                    line_scale,
                };
                object.paint(&mut sub, Offset::ZERO);
                self.scene.append(&sub_scene, Some(placement));
            }
            None => {
                let world = Rect::new(
                    local.x0 + absolute_offset.x,
                    local.y0 + absolute_offset.y,
                    local.x1 + absolute_offset.x,
                    local.y1 + absolute_offset.y,
                );
                if !overlaps(world, self.visible) {
                    crate::stats::bump_culled();
                    return;
                }
                crate::stats::bump_painted();
                if boundary {
                    self.paint_layer(child, object, absolute_offset, line_scale);
                    return;
                }
                let mut sub = PaintCx {
                    scene: self.scene.reborrow(),
                    text: &mut *self.text,
                    tree: self.tree,
                    current: child,
                    visible: self.visible,
                    relayout: self.relayout,
                    volatile: self.volatile,
                    origin: self.origin,
                    line_scale,
                };
                object.paint(&mut sub, absolute_offset);
            }
        }
    }

    /// Like [`paint_child`](Self::paint_child), but narrows the visible window to
    /// `clip` for the child's whole subtree. Clipping render objects (scroll
    /// viewports, clip-rrects, opacity layers) call this alongside their backend
    /// clip layer so culling matches what the layer would clip away anyway.
    pub fn paint_child_clipped(&mut self, child: RenderId, absolute_offset: Offset, clip: Rect) {
        let saved = self.visible;
        self.visible = Rect::new(
            saved.x0.max(clip.x0),
            saved.y0.max(clip.y0),
            saved.x1.min(clip.x1),
            saved.y1.min(clip.y1),
        );
        self.paint_child(child, absolute_offset);
        self.visible = saved;
    }

    /// Paint repaint boundary `child` at `at` through its retained layer: re-record the
    /// layer (at the LOCAL origin, under the visible window mapped into local space) only
    /// when it was invalidated or the window changed what culling would keep, then append
    /// it as ONE `Op::Fragment` translated to `at`. A clean boundary re-appends the SAME
    /// op list (`Arc`) frame after frame, which is what lets the renderer's damage tracking
    /// skip it.
    fn paint_layer(
        &mut self,
        child: RenderId,
        object: &dyn RenderObject,
        at: Offset,
        line_scale: Option<f64>,
    ) {
        let node = &self.tree.nodes[child];
        let v = self.visible;
        let local_visible = Rect::new(v.x0 - at.x, v.y0 - at.y, v.x1 - at.x, v.y1 - at.y);
        let reach = node.paint_rect;
        let covers = |w: Rect| w.x0 <= reach.x0 && w.y0 <= reach.y0 && w.x1 >= reach.x1 && w.y1 >= reach.y1;
        let mut slot = node.layer.borrow_mut();
        // The recorded layer stands for any window that culls the same: the identical
        // window, or - when nothing was culled - any window that still covers the subtree.
        let reusable = node.layer_valid.get()
            && slot.as_ref().is_some_and(|(_, w, lines)| {
                *lines == line_scale && (*w == local_visible || (covers(*w) && covers(local_visible)))
            });
        let (layer, window, lines) =
            slot.get_or_insert_with(|| (crate::paint::scene(), local_visible, line_scale));
        if reusable {
            crate::stats::bump_fragment_reuse();
        } else {
            layer.reset();
            let volatile = std::cell::Cell::new(false);
            let mut sub = PaintCx {
                scene: crate::paint::Painter::new(layer),
                text: &mut *self.text,
                tree: self.tree,
                current: child,
                visible: local_visible,
                relayout: self.relayout,
                volatile: &volatile,
                origin: self.origin + at,
                line_scale,
            };
            object.paint(&mut sub, Offset::ZERO);
            *window = local_visible;
            *lines = line_scale;
            // A volatile subtree re-records every frame, and so does every boundary
            // around it (they hold its fragment by `Arc`).
            node.layer_valid.set(!volatile.get());
            if volatile.get() {
                self.volatile.set(true);
            }
            crate::stats::bump_fragment_encode();
        }
        self.scene.append(layer, Some(Affine::translate((at.x, at.y))));
    }

    /// The relative offset a child was assigned during layout.
    pub fn child_offset(&self, child: RenderId) -> Offset {
        self.tree.nodes[child].offset
    }

    pub fn child_size(&self, child: RenderId) -> Size {
        self.tree.nodes[child].size
    }

    /// The child's subtree paint rect (its ink, shadows included) in its own local space.
    pub fn child_paint_rect(&self, child: RenderId) -> Rect {
        self.tree.nodes[child].paint_rect
    }
}

//! The render tree: a generational arena of [`RenderNode`]s plus the layout,
//! paint and hit-test drivers and the [`LayoutCx`] / [`PaintCx`] traversal contexts.
//!
//! ### Why an arena?
//! A parent render object must lay out its children, which means mutating another
//! node in the same tree while it is itself being mutated. `Rc<RefCell<…>>` makes
//! that possible but pays refcount + borrow-flag costs on every access and invites
//! borrow panics. Instead every node lives in a [`slotmap::SlotMap`] keyed by a
//! generational [`RenderId`], and traversal happens through ids. To lay out a
//! child we *take its boxed object out of the arena*, recurse with a fresh context
//! that holds `&mut` to the (now-hole-free) arena, then put the object back. No
//! aliasing, no interior mutability, no panics.

use std::any::Any;

use kurbo::Affine;
use pebbles_foundation::{Axis, Offset, Rect, Size};
use slotmap::{SlotMap, new_key_type};
use smallvec::SmallVec;

use crate::constraints::BoxConstraints;
use crate::object::{HitBehavior, RenderObject, SemanticsFlag};
use crate::objects::{RenderLinkFollower, RenderLinkTarget};
use crate::text::TextEnv;

new_key_type! {
    /// A stable, generational handle to a node in the [`RenderTree`].
    pub struct RenderId;
}

/// One node in the render tree: a boxed [`RenderObject`] plus the structural and
/// computed-layout data the framework maintains around it.
pub struct RenderNode {
    /// The render object. `None` only transiently, while it is taken out of the
    /// arena for a re-entrant layout call.
    object: Option<Box<dyn RenderObject>>,
    /// Parent link, or `None` for the root.
    pub parent: Option<RenderId>,
    /// Child links, in paint order (first painted first, i.e. bottom to top).
    pub children: SmallVec<[RenderId; 4]>,
    /// Position relative to the parent's origin, assigned by the parent's layout.
    pub offset: Offset,
    /// An optional affine the PARENT applies to this child's whole subtree (paint +
    /// hit-test), composed on top of the child's own [`RenderObject::transform`]. It
    /// is the affine generalization of [`offset`](Self::offset) — the parent sets it
    /// with [`LayoutCx::set_child_transform`], and it is cleared before each layout so
    /// only a parent that opts in carries one. Backs `Flow`'s per-child transforms.
    pub layout_transform: Option<Affine>,
    /// Size computed by the most recent layout pass.
    pub size: Size,
    /// Layout-time data the parent attaches to this child (e.g. flex factor).
    pub parent_data: Option<Box<dyn Any>>,
    /// Opaque id of the widget-layer element that created this node (for stable
    /// identity across rebuilds, e.g. gesture arming). Set by the widget layer.
    pub source: Option<u64>,
    /// Accessibility annotation attached by a `Semantics` widget, if any.
    pub semantics: Option<crate::SemanticsProps>,
    /// The subtree's paint reach in this node's LOCAL space: this object's
    /// [`paint_bounds`](RenderObject::paint_bounds) unioned with every child's
    /// paint rect (offset), capped at clipping nodes. Recomputed after each
    /// layout pass; the paint-time viewport culling tests against it, so a
    /// shadow that bleeds outside a tight wrapper still gets painted.
    pub paint_rect: Rect,
    /// The constraints of this node's last layout — the layout-skip key: a clean
    /// node re-laid-out under identical constraints returns its stored size
    /// without running `layout` (Flutter's clean-subtree early-out).
    pub last_constraints: Option<BoxConstraints>,
    pub needs_layout: bool,
    pub needs_paint: bool,
    /// Repaint boundaries (Flutter `isRepaintBoundary`): the subtree's retained paint at
    /// the LOCAL origin, plus the local visible window it was recorded under. Re-appended
    /// (same `Arc`) while [`layer_valid`](Self::layer_valid) holds.
    pub(crate) layer: std::cell::RefCell<Option<(crate::paint::Scene, Rect, Option<f64>)>>,
    /// Whether [`layer`](Self::layer) still equals what painting this subtree would record.
    /// Cleared on every node of a dirty path (paint marks, layout marks, a layout pass that
    /// ran this node, mutable object access); set when a boundary records its layer.
    pub(crate) layer_valid: std::cell::Cell<bool>,
}

impl RenderNode {
    fn new(object: Box<dyn RenderObject>) -> Self {
        RenderNode {
            object: Some(object),
            parent: None,
            children: SmallVec::new(),
            offset: Offset::ZERO,
            layout_transform: None,
            size: Size::ZERO,
            parent_data: None,
            source: None,
            semantics: None,
            paint_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            last_constraints: None,
            needs_layout: true,
            needs_paint: true,
            layer: std::cell::RefCell::new(None),
            layer_valid: std::cell::Cell::new(false),
        }
    }
}

/// Replace any non-finite (∞ / NaN) dimension of a laid-out `size` with a finite
/// value — the finite max constraint if there is one, else 0. A non-finite size
/// is always a layout bug (a fill/stretch inside an unbounded constraint, a
/// divide-by-zero); left alone it becomes a NaN path coordinate the renderer has to
/// drop. Clamping here — the
/// single chokepoint every node size passes through — makes a layout bug degrade
/// to a visual glitch instead of a crash. In dev mode the `nan_report` tripwire
/// still surfaces the offending widget.
/// Throttle clamp warnings to once per ~3s per widget name (a persistent bug
/// re-clamps every frame otherwise).
fn clamp_should_log(name: &'static str) -> bool {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::Duration;

    use web_time::Instant; // std::time::Instant panics on wasm
    thread_local! {
        static SEEN: RefCell<HashMap<&'static str, Instant>> = RefCell::new(HashMap::new());
    }
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        let now = Instant::now();
        match seen.get(name) {
            Some(&t) if now.duration_since(t) < Duration::from_secs(3) => false,
            _ => {
                seen.insert(name, now);
                true
            }
        }
    })
}

fn sanitize_size(size: Size, constraints: BoxConstraints) -> Size {
    fn fix(v: f64, max: f64) -> f64 {
        if v.is_finite() {
            v
        } else if max.is_finite() {
            max
        } else {
            0.0
        }
    }
    Size::new(fix(size.width, constraints.max_width), fix(size.height, constraints.max_height))
}

/// The arena that owns every render object plus the identity of the root.
#[derive(Default)]
pub struct RenderTree {
    nodes: SlotMap<RenderId, RenderNode>,
    pub root: Option<RenderId>,
    /// The root constraints the last `layout()` ran under — so an idle frame
    /// (nothing dirty, same window size) can skip the whole pass.
    last_constraints: Option<BoxConstraints>,
    /// Scroll views whose [`ScrollHandle`](crate::ScrollHandle) queued a programmatic move
    /// since the last layout: marked dirty at the next `layout()`, so `scroll_to` applies
    /// even when nothing else changed (Flutter's `jumpTo` marks the viewport for layout).
    pub(crate) scroll_wake: std::rc::Rc<std::cell::RefCell<Vec<RenderId>>>,
    /// The followers of a [`LayerLink`](crate::LayerLink) laid out so far, placed beside their targets at the end of `layout()`.
    followers: Vec<RenderId>,
}

impl RenderTree {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a detached render object and return its id.
    pub fn insert(&mut self, object: Box<dyn RenderObject>) -> RenderId {
        self.nodes.insert(RenderNode::new(object))
    }

    pub fn contains(&self, id: RenderId) -> bool {
        self.nodes.contains_key(id)
    }

    /// The parent of `id` (`None` for the root or a missing node).
    pub fn parent(&self, id: RenderId) -> Option<RenderId> {
        self.nodes.get(id).and_then(|n| n.parent)
    }

    /// Number of live render nodes in this tree (debug observability for the
    /// lifecycle soak test).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// The laid-out size of the node `id`.
    ///
    /// # Panics
    /// Panics if `id` is not a live node in this tree (a stale/disposed `RenderId`) — it
    /// indexes directly. Use [`children_of`](Self::children_of)/[`try_object_mut`](Self::try_object_mut)
    /// style access if the id may be gone.
    pub fn size_of(&self, id: RenderId) -> Size {
        self.nodes[id].size
    }

    /// The child render ids of `id`, in paint order (for tree walks — the scene-graph
    /// golden serializer, the inspector, diagnostics).
    pub fn children_of(&self, id: RenderId) -> &[RenderId] {
        self.nodes.get(id).map(|n| n.children.as_slice()).unwrap_or(&[])
    }

    /// The render object's `debug_name` (for the F2 inspector / diagnostics).
    pub fn debug_name(&self, id: RenderId) -> &'static str {
        self.nodes.get(id).and_then(|n| n.object.as_ref()).map(|o| o.debug_name()).unwrap_or("<taken>")
    }

    /// Find the first render node whose object is of type `T`. Handy for tests and
    /// debugging (locate a specific box in a laid-out tree).
    pub fn find<T: RenderObject>(&self) -> Option<RenderId> {
        self.nodes
            .iter()
            .find(|(_, node)| node.object.as_deref().is_some_and(|o| o.is::<T>()))
            .map(|(id, _)| id)
    }

    /// All render nodes whose object is of type `T`, in insertion order. For tests
    /// and tooling that must tell multiple instances apart (or pick, say, the
    /// widest constrained box rather than the first).
    pub fn find_all<T: RenderObject>(&self) -> Vec<RenderId> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.object.as_deref().is_some_and(|o| o.is::<T>()))
            .map(|(id, _)| id)
            .collect()
    }

    /// Dev diagnostic: the first render node whose size or offset is non-finite
    /// (NaN / ∞) — such a value becomes a NaN path coordinate the renderer has to
    /// drop. Returns the node's
    /// debug name + the bad numbers so the offending widget can be found.
    pub fn nan_report(&self) -> Option<String> {
        fn bad(f: f64) -> bool {
            !f.is_finite()
        }
        // Focus on non-finite SIZE (an ∞ dimension is the root; NaN offsets are
        // just downstream fallout of positioning against ∞). The SOURCE is the
        // deepest node with a bad size whose children all have finite size.
        let size_bad =
            |id: RenderId| self.nodes.get(id).is_some_and(|n| bad(n.size.width) || bad(n.size.height));
        for (_id, node) in self.nodes.iter() {
            if !(bad(node.size.width) || bad(node.size.height)) {
                continue;
            }
            if node.children.iter().any(|&c| size_bad(c)) {
                continue; // a child is the deeper source
            }
            let name = node.object.as_deref().map(|ob| ob.debug_name()).unwrap_or("(lifted)");
            // Walk up to the root so we can see WHICH part of the UI it is.
            let mut chain = vec![name];
            let mut cur = node.parent;
            while let Some(p) = cur {
                let Some(pn) = self.nodes.get(p) else { break };
                chain.push(pn.object.as_deref().map(|ob| ob.debug_name()).unwrap_or("(lifted)"));
                cur = pn.parent;
            }
            chain.reverse();
            return Some(format!(
                "{name}: size {}×{} — SOURCE of the ∞\n    path: {}",
                node.size.width,
                node.size.height,
                chain.join(" › ")
            ));
        }
        None
    }

    /// A human-readable tree dump (debug names + sizes), indented by depth. For
    /// tests and tooling.
    pub fn debug_dump(&self) -> String {
        fn walk(tree: &RenderTree, id: RenderId, depth: usize, out: &mut String) {
            let node = &tree.nodes[id];
            let name = node.object.as_deref().map(|o| o.debug_name()).unwrap_or("(lifted)");
            out.push_str(&format!(
                "{}{} {:.1}×{:.1} @ {:.1},{:.1}\n",
                "  ".repeat(depth),
                name,
                node.size.width,
                node.size.height,
                node.offset.x,
                node.offset.y,
            ));
            for &child in &node.children {
                walk(tree, child, depth + 1, out);
            }
        }
        let mut out = String::new();
        if let Some(root) = self.root {
            walk(self, root, 0, &mut out);
        }
        out
    }

    /// The node's offset relative to its parent.
    ///
    /// # Panics
    /// Panics if `id` is not a live node in this tree (a stale/disposed `RenderId`) — it
    /// indexes directly.
    pub fn offset_of(&self, id: RenderId) -> Offset {
        self.nodes[id].offset
    }

    /// Replace the boxed render object at `id` in place, preserving its structural
    /// links. Used by the widget layer when a widget updates its render object's
    /// properties without changing the tree shape.
    ///
    /// # Panics
    /// Panics if `id` is not a live node (a stale `RenderId`), or if the object is
    /// currently taken out of the tree (i.e. called during that node's own layout pass).
    /// Use [`try_object_mut`](Self::try_object_mut) when the node may be gone.
    pub fn object_mut(&mut self, id: RenderId) -> &mut dyn RenderObject {
        // A mutable borrow may change what the object paints: drop the retained layers on
        // its path (conservative — a stale repaint boundary is a bug, a re-record is not).
        self.invalidate_layers(id);
        self.nodes[id].object.as_deref_mut().expect("object present outside of layout")
    }

    /// A shared borrow of the render object at `id`.
    ///
    /// # Panics
    /// Panics if `id` is not a live node (a stale `RenderId`), or if the object is
    /// currently taken out of the tree (i.e. called during that node's own paint pass).
    pub fn object_ref(&self, id: RenderId) -> &dyn RenderObject {
        self.nodes[id].object.as_deref().expect("object present outside of paint")
    }

    /// Like [`object_mut`](Self::object_mut) but returns `None` if the node no longer
    /// exists (e.g. an animating scroll view was unmounted mid-tick).
    pub fn try_object_mut(&mut self, id: RenderId) -> Option<&mut dyn RenderObject> {
        self.invalidate_layers(id);
        self.nodes.get_mut(id)?.object.as_deref_mut()
    }

    /// Attach `child` under `parent` at `index` (appending if `index` is out of
    /// range). Marks the subtree dirty.
    pub fn insert_child(&mut self, parent: RenderId, child: RenderId, index: usize) {
        self.nodes[child].parent = Some(parent);
        let children = &mut self.nodes[parent].children;
        let idx = index.min(children.len());
        children.insert(idx, child);
        self.mark_needs_layout(parent);
    }

    /// Remove `child` from `parent`'s child list (does not free the node).
    pub fn remove_child(&mut self, parent: RenderId, child: RenderId) {
        if let Some(pos) = self.nodes[parent].children.iter().position(|&c| c == child) {
            self.nodes[parent].children.remove(pos);
        }
        if self.nodes.contains_key(child) {
            self.nodes[child].parent = None;
        }
        self.mark_needs_layout(parent);
    }

    /// Replace `parent`'s entire child list, fixing up parent links on both the
    /// old and new children. Used by the widget layer to re-project the element
    /// tree onto the render tree after a build.
    pub fn set_children(&mut self, parent: RenderId, children: Vec<RenderId>) {
        let old = std::mem::take(&mut self.nodes[parent].children);
        let unchanged = old.len() == children.len() && old.iter().zip(&children).all(|(a, b)| a == b);
        for c in old {
            if self.nodes.contains_key(c) {
                self.nodes[c].parent = None;
            }
        }
        let mut next = SmallVec::<[RenderId; 4]>::new();
        for c in children {
            if self.nodes.contains_key(c) {
                self.nodes[c].parent = Some(parent);
                next.push(c);
            }
        }
        self.nodes[parent].children = next;
        // The widget layer re-projects the whole tree after every build: an unchanged child
        // list is not a change (object updates mark their own nodes), so it must not dirty
        // the path — that would invalidate every repaint boundary on every rebuild.
        if !unchanged {
            self.mark_needs_layout(parent);
        }
    }

    /// Remove a single node (not its descendants), detaching it from its parent.
    /// The widget layer unmounts elements depth-first, so each element removes only
    /// its own render node.
    pub fn remove_node(&mut self, id: RenderId) {
        if !self.nodes.contains_key(id) {
            return;
        }
        if let Some(parent) = self.nodes[id].parent
            && self.nodes.contains_key(parent)
            && let Some(pos) = self.nodes[parent].children.iter().position(|&c| c == id)
        {
            self.nodes[parent].children.remove(pos);
            self.mark_needs_layout(parent);
        }
        self.nodes.remove(id);
        if self.root == Some(id) {
            self.root = None;
        }
    }

    /// Recursively free `id` and all of its descendants.
    pub fn drop_subtree(&mut self, id: RenderId) {
        if !self.nodes.contains_key(id) {
            return;
        }
        let children = std::mem::take(&mut self.nodes[id].children);
        for child in children {
            self.drop_subtree(child);
        }
        self.nodes.remove(id);
    }

    pub fn set_parent_data(&mut self, id: RenderId, data: Box<dyn Any>) {
        self.nodes[id].parent_data = Some(data);
    }

    /// Tag a node with the id of the element that created it.
    pub fn set_source(&mut self, id: RenderId, source: u64) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.source = Some(source);
        }
    }

    /// Attach an accessibility annotation to a node (set by a `Semantics` widget).
    pub fn set_semantics(&mut self, id: RenderId, props: crate::SemanticsProps) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.semantics = Some(props);
        }
    }

    /// Walk the laid-out tree and collect every semantics-annotated node into a flat
    /// list (each with window-space bounds + the owning element id), in paint order.
    /// The shell maps this onto the platform accessibility tree each frame.
    pub fn semantics_tree(&self) -> Vec<crate::SemanticsNode> {
        let mut out = Vec::new();
        if let Some(root) = self.root {
            let mut synth = 0u64;
            self.collect_semantics(root, &mut out, &mut synth);
        }
        out
    }

    fn semantics_flag_of(&self, id: RenderId) -> Option<SemanticsFlag> {
        self.nodes[id].object.as_deref().and_then(|o| o.semantics_flag())
    }

    /// A synthesized id for a semantics node with no owning element (`u64::MAX` down).
    fn synth_id(synth: &mut u64) -> u64 {
        *synth += 1;
        u64::MAX - *synth
    }

    fn collect_semantics(&self, id: RenderId, out: &mut Vec<crate::SemanticsNode>, synth: &mut u64) {
        // Accessibility combinators (Merge / Exclude / Block) shape the walk.
        match self.semantics_flag_of(id) {
            // The subtree is invisible to a screen reader.
            Some(SemanticsFlag::Exclude) => return,
            // Collapse the whole subtree into one node (labels joined).
            Some(SemanticsFlag::Merge) => {
                if let Some(merged) = self.merged_semantics(id, synth) {
                    out.push(merged);
                }
                return;
            }
            // Describe the subtree's first node (the trigger), or stand in for it.
            Some(SemanticsFlag::Describe) => {
                let desc = self.nodes[id]
                    .object
                    .as_deref()
                    .and_then(|o| o.semantics_description())
                    .map(str::to_owned);
                let before = out.len();
                self.collect_semantics_children(id, out, synth);
                if let Some(desc) = desc.filter(|d| !d.is_empty()) {
                    if let Some(first) = out.get_mut(before) {
                        if first.props.description.is_none() {
                            first.props.description = Some(desc);
                        }
                    } else {
                        let node = &self.nodes[id];
                        out.push(crate::SemanticsNode {
                            id: node.source.unwrap_or_else(|| Self::synth_id(synth)),
                            props: crate::SemanticsProps::new(crate::SemanticsRole::Label, "")
                                .description(desc),
                            bounds: self.absolute_rect(id),
                        });
                    }
                }
                return;
            }
            // Block is handled by the PARENT's child loop below; here it's ordinary.
            _ => {}
        }

        let node = &self.nodes[id];
        if let Some(props) = &node.semantics {
            let nid = node.source.unwrap_or_else(|| Self::synth_id(synth));
            out.push(crate::SemanticsNode { id: nid, props: props.clone(), bounds: self.absolute_rect(id) });
        }
        self.collect_semantics_children(id, out, synth);
    }

    fn collect_semantics_children(&self, id: RenderId, out: &mut Vec<crate::SemanticsNode>, synth: &mut u64) {
        // A `Block` child drops the semantics of everything collected from EARLIER
        // siblings in this parent (lower layers) — the modal-barrier behavior.
        let after_self = out.len();
        for &child in &self.nodes[id].children {
            if self.semantics_flag_of(child) == Some(SemanticsFlag::Block) {
                out.truncate(after_self);
            }
            self.collect_semantics(child, out, synth);
        }
    }

    /// Collapse a subtree's semantics into a single [`Group`](crate::SemanticsRole::Group)
    /// node — labels joined in paint order, first value/checked kept, disabled if any is.
    fn merged_semantics(&self, id: RenderId, synth: &mut u64) -> Option<crate::SemanticsNode> {
        let mut labels: Vec<String> = Vec::new();
        let mut value: Option<String> = None;
        let mut checked: Option<bool> = None;
        let mut disabled = false;
        self.gather_semantics(id, &mut labels, &mut value, &mut checked, &mut disabled);
        if labels.is_empty() && value.is_none() {
            return None;
        }
        let node = &self.nodes[id];
        let nid = node.source.unwrap_or_else(|| Self::synth_id(synth));
        Some(crate::SemanticsNode {
            id: nid,
            props: crate::SemanticsProps {
                role: crate::SemanticsRole::Group,
                label: labels.join(" "),
                value,
                checked,
                disabled,
                description: None,
            },
            bounds: self.absolute_rect(id),
        })
    }

    fn gather_semantics(
        &self,
        id: RenderId,
        labels: &mut Vec<String>,
        value: &mut Option<String>,
        checked: &mut Option<bool>,
        disabled: &mut bool,
    ) {
        // A nested Exclude inside a Merge still hides its subtree.
        if self.semantics_flag_of(id) == Some(SemanticsFlag::Exclude) {
            return;
        }
        let node = &self.nodes[id];
        if let Some(p) = &node.semantics {
            if !p.label.is_empty() {
                labels.push(p.label.clone());
            }
            if value.is_none() {
                *value = p.value.clone();
            }
            if checked.is_none() {
                *checked = p.checked;
            }
            if p.disabled {
                *disabled = true;
            }
        }
        for &child in &node.children {
            self.gather_semantics(child, labels, value, checked, disabled);
        }
    }

    /// The element id that created a node, if tagged.
    pub fn source_of(&self, id: RenderId) -> Option<u64> {
        self.nodes.get(id).and_then(|n| n.source)
    }

    /// The first node tagged with `source` (element ids are unique per node).
    pub fn find_by_source(&self, source: u64) -> Option<RenderId> {
        self.nodes.iter().find(|(_, n)| n.source == Some(source)).map(|(id, _)| id)
    }

    /// A node's absolute (window-space) top-left, accumulated up the tree.
    pub fn absolute_offset(&self, id: RenderId) -> Offset {
        let mut acc = Offset::ZERO;
        let mut cur = Some(id);
        while let Some(c) = cur {
            let node = &self.nodes[c];
            acc += node.offset;
            cur = node.parent;
        }
        acc
    }

    /// A node's window-space bounding rect with every ancestor's transform applied (a
    /// `FittedBox` scale, a `Transform`…) — the same mapping [`hit_test`](Self::hit_test)
    /// inverts, so a rect published from here agrees with where the pointer lands.
    pub fn absolute_rect(&self, id: RenderId) -> Rect {
        self.rect_in(id, self.frame_of(id))
    }

    /// [`absolute_rect`](Self::absolute_rect) for many nodes of one laid-out tree: what they share of the way up is
    /// walked once. `frames` is only good until the next layout.
    pub fn absolute_rect_with(&self, id: RenderId, frames: &mut Frames) -> Rect {
        let mut cur = Some(id);
        let mut above = Affine::IDENTITY;
        frames.way.clear();
        while let Some(c) = cur {
            if let Some(f) = frames.known.get(&c) {
                above = *f;
                break;
            }
            frames.way.push(c);
            cur = self.nodes[c].parent;
        }
        while let Some(c) = frames.way.pop() {
            above *= local_frame(&self.nodes[c]);
            frames.known.insert(c, above);
        }
        self.rect_in(id, above)
    }

    fn rect_in(&self, id: RenderId, frame: Affine) -> Rect {
        let size = self.nodes[id].size;
        let corners = [(0.0, 0.0), (size.width, 0.0), (0.0, size.height), (size.width, size.height)]
            .map(|(x, y)| frame * kurbo::Point::new(x, y));
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in corners {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Rect::new(x0, y0, x1, y1)
    }

    /// A node's local space in the window's, every transform on the way applied.
    fn frame_of(&self, id: RenderId) -> Affine {
        let mut frame = Affine::IDENTITY;
        let mut cur = Some(id);
        while let Some(c) = cur {
            let node = &self.nodes[c];
            frame = local_frame(node) * frame;
            cur = node.parent;
        }
        frame
    }

    /// Mark `id` (and, transitively, the path to the root) as needing layout.
    ///
    /// A production framework would stop at the nearest *relayout boundary*; v0
    /// keeps it simple and dirties up to the root, which is correct if less optimal.
    /// Mark every live node for layout and paint, and every repaint boundary dirty — the
    /// font set changed (a system-font scan merged), so every shaped text may differ.
    pub fn mark_all_needs_layout(&mut self) {
        for node in self.nodes.values_mut() {
            node.layer_valid.set(false);
            node.needs_layout = true;
            node.needs_paint = true;
        }
    }

    pub fn mark_needs_layout(&mut self, id: RenderId) {
        let mut cur = Some(id);
        while let Some(c) = cur {
            // Stale ids reach here (scroll springs / animations can outlive the
            // node they drive by a frame) — a dirty-mark on a dead node is a
            // no-op, never a panic.
            let Some(node) = self.nodes.get_mut(c) else { return };
            node.layer_valid.set(false);
            if node.needs_layout {
                // Ancestors above an already-dirty node are dirty too; stop early. Their
                // retained layers may have been re-recorded since (a parent that skipped
                // laying this node out still painted), so keep invalidating those.
                node.needs_paint = true;
                let parent = node.parent;
                if let Some(p) = parent {
                    self.invalidate_layers(p);
                }
                break;
            }
            node.needs_layout = true;
            node.needs_paint = true;
            cur = node.parent;
        }
    }

    /// Mark `id` as needing paint: every retained layer on the path to the root is
    /// invalidated. An enclosing boundary's layer holds the inner boundary's fragment by
    /// `Arc`, so it must be re-recorded too (cheaply: its clean child boundaries re-append).
    pub fn mark_needs_paint(&mut self, id: RenderId) {
        let mut cur = Some(id);
        while let Some(c) = cur {
            let Some(node) = self.nodes.get_mut(c) else { return };
            node.needs_paint = true;
            node.layer_valid.set(false);
            cur = node.parent;
        }
    }

    /// Drop the retained layers of `id` and its ancestors.
    fn invalidate_layers(&self, id: RenderId) {
        let mut cur = Some(id);
        while let Some(c) = cur {
            let Some(node) = self.nodes.get(c) else { return };
            node.layer_valid.set(false);
            cur = node.parent;
        }
    }

    /// Whether `id` currently holds a valid retained layer (tests / diagnostics).
    pub fn has_valid_layer(&self, id: RenderId) -> bool {
        self.nodes.get(id).is_some_and(|n| n.layer_valid.get() && n.layer.borrow().is_some())
    }

    /// The retained layer's op list address, if `id` is a recorded repaint boundary
    /// (tests / diagnostics: the same address frame to frame means the same fragment).
    pub fn layer_ptr(&self, id: RenderId) -> Option<usize> {
        self.nodes.get(id)?.layer.borrow().as_ref().map(|(s, ..)| s.ops().as_ptr() as usize)
    }

    /// Re-position a scroll viewport's (single, clipped) content child without a
    /// layout pass — the paint-time half of "scrolling is paint, not layout".
    /// The child keeps its laid-out size; only its offset inside the clipping
    /// viewport moves, which is exactly what paint and hit-testing read.
    pub fn set_scrolled_child_offset(&mut self, viewport: RenderId, offset: Offset) {
        let Some(&child) = self.nodes.get(viewport).and_then(|n| n.children.first()) else {
            return;
        };
        if let Some(node) = self.nodes.get_mut(child) {
            node.offset = offset;
        }
        self.invalidate_layers(viewport);
    }

    /// Run a layout pass from the root under `root_constraints`.
    ///
    /// Skips entirely when the tree is clean (`root.needs_layout == false`, which
    /// — because `mark_needs_layout` propagates to the root — means NO node needs
    /// layout) AND the window size is unchanged. This makes idle/paint-only frames
    /// (a blinking caret, a hover fade) free instead of re-laying-out the whole
    /// tree, which for a large document was tens of ms every frame. A structural
    /// change or resize clears the skip because it dirties the root or changes the
    /// constraints.
    pub fn layout(&mut self, text: &mut TextEnv, root_constraints: BoxConstraints) {
        let Some(root) = self.root else { return };
        let woken = std::mem::take(&mut *self.scroll_wake.borrow_mut());
        for id in woken {
            self.mark_needs_layout(id);
        }
        if !self.nodes[root].needs_layout && self.last_constraints == Some(root_constraints) {
            // A scroll moves targets without a layout.
            self.place_followers();
            return;
        }
        self.nodes[root].layer_valid.set(false);
        let mut object = self.nodes[root].object.take().expect("root object present");
        let size = {
            let mut cx = LayoutCx { tree: self, current: root, text };
            object.layout(&mut cx, root_constraints)
        };
        let node = &mut self.nodes[root];
        node.object = Some(object);
        node.size = sanitize_size(size, root_constraints);
        node.offset = Offset::ZERO;
        node.needs_layout = false;
        self.last_constraints = Some(root_constraints);
        self.recompute_paint_rects(root);
        self.place_followers();
    }

    /// Put every follower beside the target of its link.
    fn place_followers(&mut self) {
        if self.followers.is_empty() {
            return;
        }
        let mut followers = std::mem::take(&mut self.followers);
        followers.retain(|id| self.nodes.contains_key(*id));
        // A follower can hold the target of another one: again until none moves, which takes one round per follower at most.
        for _ in 0..followers.len() {
            let mut moved = false;
            for &id in &followers {
                moved |= self.place_follower(id);
            }
            if !moved {
                break;
            }
        }
        self.followers = followers;
    }

    /// Put the follower `id` beside its target; whether that moved it.
    fn place_follower(&mut self, id: RenderId) -> bool {
        let node = &self.nodes[id];
        let Some(follower) = node.object.as_deref().and_then(|o| o.downcast_ref::<RenderLinkFollower>())
        else {
            return false;
        };
        // The target may be gone, may have another link by now, or lie inside the follower itself.
        let target = follower.link.target().filter(|t| {
            let same = |o: &dyn RenderObject| {
                o.downcast_ref::<RenderLinkTarget>().is_some_and(|t| t.link == follower.link)
            };
            self.nodes.get(*t).and_then(|n| n.object.as_deref()).is_some_and(same) && !self.is_within(*t, id)
        });
        let placed = target.and_then(|t| {
            let mut at = Affine::translate((node.offset.x, node.offset.y))
                * node.layout_transform.unwrap_or(Affine::IDENTITY);
            // What it stays inside of: the first box around it that is larger than it. A box that only wraps it (a key, a
            // semantics node) is no room.
            let hugs = |p: RenderId| {
                let (a, b) = (self.nodes[p].size, node.size);
                (a.width - b.width).abs() < 0.01 && (a.height - b.height).abs() < 0.01
            };
            let mut room = node.parent;
            while let Some(p) = room.filter(|p| hugs(*p)) {
                let Some(up) = self.nodes[p].parent else { break };
                let own = &self.nodes[p];
                at = Affine::translate((own.offset.x, own.offset.y))
                    * node_transform(own).unwrap_or(Affine::IDENTITY)
                    * at;
                room = Some(up);
            }
            let room = match room {
                Some(p) => (self.frame_of(p), self.nodes[p].size),
                None => (Affine::IDENTITY, node.size),
            };
            follower.place((self.frame_of(t), self.nodes[t].size), room, at, node.size)
        });
        let near =
            |a: Affine, b: Affine| a.as_coeffs().iter().zip(b.as_coeffs()).all(|(x, y)| (x - y).abs() < 1e-6);
        let same = match (follower.placed, placed) {
            (Some(a), Some(b)) => near(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if same {
            return false;
        }
        if let Some(f) = self.object_mut(id).downcast_mut::<RenderLinkFollower>() {
            f.placed = placed;
        }
        self.mark_needs_paint(id);
        // What the nodes around it may paint reaches to its new place.
        let mut up = self.nodes[id].parent;
        while let Some(p) = up {
            self.nodes[p].paint_rect = self.reach_of(p);
            up = self.nodes[p].parent;
        }
        true
    }

    /// Whether `id` is `ancestor` or lies in its subtree.
    fn is_within(&self, id: RenderId, ancestor: RenderId) -> bool {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.nodes[c].parent;
        }
        false
    }

    /// Recompute every node's subtree paint rect (bottom-up) after a layout pass:
    /// own `paint_bounds` ∪ each child's paint rect at its offset (transform-aware),
    /// capped at clipping nodes. O(n), but only runs when layout actually ran.
    fn recompute_paint_rects(&mut self, id: RenderId) -> Rect {
        for child in self.nodes[id].children.clone() {
            self.recompute_paint_rects(child);
        }
        let reach = self.reach_of(id);
        self.nodes[id].paint_rect = reach;
        reach
    }

    /// What `id` and its subtree may paint, from the paint rects of its children.
    fn reach_of(&self, id: RenderId) -> Rect {
        let node = &self.nodes[id];
        let (mut acc, clips) = match node.object.as_deref() {
            Some(o) => (o.paint_bounds(node.size), o.clips_children()),
            None => (Rect::from_origin_size((0.0, 0.0), node.size), false),
        };
        if clips {
            return acc; // children paint inside this node's own bounds anyway
        }
        for &child in &node.children {
            let cnode = &self.nodes[child];
            let r = match node_transform(cnode) {
                Some(t) => t.transform_rect_bbox(cnode.paint_rect),
                None => cnode.paint_rect,
            };
            let off = cnode.offset;
            acc = acc.union(Rect::new(r.x0 + off.x, r.y0 + off.y, r.x1 + off.x, r.y1 + off.y));
        }
        acc
    }

    /// Paint the whole tree into `scene` starting from the root at the origin.
    /// The visible window (viewport culling) starts as the root's own rect.
    ///
    /// `text` gives paint-time shaping access (P5.2): a huge text field
    /// materializes only the lines that scroll into view. Returns the nodes that
    /// requested a **corrective relayout** (a lazy measurement changed a size the
    /// last layout pass estimated) — the caller marks them dirty and schedules
    /// one more frame, the ListView estimate-then-measure pattern.
    pub fn paint(&self, text: &mut TextEnv, scene: &mut crate::paint::Scene) -> SmallVec<[RenderId; 2]> {
        let Some(root) = self.root else { return SmallVec::new() };
        let relayout = std::cell::RefCell::new(SmallVec::new());
        let volatile = std::cell::Cell::new(false);
        let visible = Rect::from_origin_size((0.0, 0.0), self.nodes[root].size);
        let mut cx = PaintCx {
            scene: crate::paint::Painter::new(scene),
            text,
            tree: self,
            current: root,
            visible,
            relayout: &relayout,
            volatile: &volatile,
            origin: Offset::ZERO,
            line_scale: None,
        };
        cx.paint_child(root, Offset::ZERO);
        relayout.into_inner()
    }

    /// Return the render nodes under `point` (window coordinates), ordered from
    /// the root down to the deepest hit. All Pebbles render objects are box-shaped,
    /// so hit testing is a generic rectangle walk rather than a per-object method.
    pub fn hit_test(&self, point: Offset) -> Vec<RenderId> {
        let mut hits = Vec::new();
        let mut path = Vec::new();
        // Set to the ancestor chain (ending at the barrier) of the topmost
        // `AbsorbPointer` under `point`, if any — it replaces `hits`, dropping the
        // barrier's subtree and everything painted behind it at this point.
        let mut absorbed: Option<Vec<RenderId>> = None;
        if let Some(root) = self.root {
            self.hit_test_node(
                root,
                point,
                crate::paint::Projective::from_affine(Affine::IDENTITY),
                &mut hits,
                &mut path,
                &mut absorbed,
            );
        }
        absorbed.unwrap_or(hits)
    }

    /// [`hit_test`](Self::hit_test) for hover and the cursor: without what is painted behind the topmost
    /// [`HitBehavior::BlockHover`] node under `point` (its ancestors stay).
    pub fn hover_test(&self, point: Offset) -> Vec<RenderId> {
        let hits = self.hit_test(point);
        let blocks = |id: &RenderId| {
            self.nodes[*id].object.as_deref().is_some_and(|o| o.hit_behavior() == HitBehavior::BlockHover)
        };
        let Some(at) = hits.iter().rposition(blocks) else { return hits };
        let mut above = Vec::new();
        let mut up = self.nodes[hits[at]].parent;
        while let Some(id) = up {
            above.push(id);
            up = self.nodes[id].parent;
        }
        hits.iter().enumerate().filter(|(i, id)| *i >= at || above.contains(id)).map(|(_, id)| *id).collect()
    }

    /// `to_window` maps this node's parent's local space to window space. We carry a
    /// full affine (not just an offset) so a transformed ancestor inverts correctly:
    /// the window `point` is mapped into each node's own local space before the
    /// rectangle test. For untransformed trees this is exactly the old offset walk.
    ///
    /// `path` is the ancestor chain currently on the recursion stack; `absorbed`
    /// captures it (plus self) when an [`HitBehavior::Absorb`] node is reached, so
    /// the topmost absorber wins (it is written last in paint order).
    fn hit_test_node(
        &self,
        id: RenderId,
        point: Offset,
        to_window: crate::paint::Projective,
        out: &mut Vec<RenderId>,
        path: &mut Vec<RenderId>,
        absorbed: &mut Option<Vec<RenderId>>,
    ) {
        let node = &self.nodes[id];
        // This node's local frame, then its transform (parent-applied ∘ own).
        use crate::paint::Projective;
        let mut local_t = Affine::translate((node.offset.x, node.offset.y));
        if let Some(t) = node_transform(node) {
            local_t *= t;
        }
        let mut frame = Projective::from_affine(local_t).then(&to_window);
        // A perspective node (09 §10.7, L66) maps its subtree through its projection.
        if let Some(h) = node.object.as_deref().and_then(|o| o.projection(node.size)) {
            frame = h.then(&frame);
        }
        // Degenerate transforms and points behind the camera hit nothing.
        let Some(local) = frame.inverse().and_then(|inv| inv.map_point(point.to_point())) else { return };
        if !Rect::from_origin_size((0.0, 0.0), node.size).contains(local) {
            return;
        }
        let behavior = node.object.as_deref().map(|o| o.hit_behavior()).unwrap_or_default();
        if behavior == HitBehavior::Ignore {
            return; // self + subtree transparent to the pointer
        }
        out.push(id);
        path.push(id);
        if behavior == HitBehavior::Absorb {
            *absorbed = Some(path.clone()); // ancestors + self; subtree skipped
            path.pop();
            return;
        }
        for &child in &node.children {
            self.hit_test_node(child, point, frame, out, path, absorbed);
        }
        path.pop();
    }
}

/// Strict rect overlap — an empty or exactly-touching intersection is a miss.
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// Whether an affine is a pure translation (identity linear part).
fn is_translation(t: Affine) -> bool {
    let c = t.as_coeffs();
    c[0] == 1.0 && c[1] == 0.0 && c[2] == 0.0 && c[3] == 1.0
}

/// A node's place in its parent's space, its transform applied.
fn local_frame(node: &RenderNode) -> Affine {
    let at = Affine::translate((node.offset.x, node.offset.y));
    node_transform(node).map_or(at, |t| at * t)
}

/// What is known of a tree's window-space frames, for [`RenderTree::absolute_rect_with`].
#[derive(Default)]
pub struct Frames {
    known: std::collections::HashMap<RenderId, Affine>,
    way: Vec<RenderId>,
}

/// The affine to apply to a node's subtree in its own local space: the parent-set
/// [`RenderNode::layout_transform`] composed with the object's own
/// [`RenderObject::transform`]. `None` (the common case) means an ordinary box.
fn node_transform(node: &RenderNode) -> Option<Affine> {
    let own = node.object.as_deref().and_then(|o| o.transform(node.size));
    match (node.layout_transform, own) {
        (None, own) => own,
        (Some(lt), None) => Some(lt),
        (Some(lt), Some(own)) => Some(lt * own),
    }
}

// The traversal contexts (LayoutCx / IntrinsicCx / PaintCx) live in a child module so
// they retain access to this module's internals; re-exported so `crate::tree::PaintCx`
// etc. resolve unchanged.
mod cx;
pub use cx::{IntrinsicCx, LayoutCx, PaintCx};

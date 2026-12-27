//! Tree building: widget inflation, reconciliation (update-in-place vs replace),
//! unmount/dispose, and the element → render-tree projection. The other half of the
//! [`Ui`] impl.

#[allow(clippy::wildcard_imports)]
use super::*;

impl Ui {
    // ----- inflation -------------------------------------------------------

    pub(super) fn inflate(&mut self, parent: Option<ElementId>, mut widget: AnyWidget) -> ElementId {
        let depth = parent.map(|p| self.elements[p].depth + 1).unwrap_or(0);
        match category(&*widget) {
            Category::Function => {
                let (_, render) = widget.as_component().unwrap();
                let id = self.elements.insert(ElementNode {
                    parent,
                    widget,
                    kind: ElementKind::Function,
                    children: Vec::new(),
                    render_id: None,
                    depth,
                });
                // Run the component with reactive tracking on this element, and keep
                // the guard alive while its child reconciles — render-time contexts
                // (theme overrides, focus scopes) must stay visible to the subtree.
                let prof = crate::rebuild_profile::enter();
                let child = {
                    let guard = crate::reactive::begin_component(id);
                    let out = guarded_render(&render);
                    let child = out.map(|w| self.inflate(Some(id), w));
                    crate::reactive::end_component(guard);
                    child
                };
                if prof.is_some() {
                    let w = &self.elements[id].widget;
                    let fid = w.as_any().downcast_ref::<crate::component::Component>().map(|c| c.site);
                    crate::rebuild_profile::exit(prof, w.debug_name(), fid);
                }
                if let Some(child) = child {
                    self.elements[id].children.push(child);
                }
                id
            }
            Category::Render => {
                let render_object = widget.as_render().unwrap().create_render_object();
                let render_id = self.render.insert(render_object);
                let child_widgets = widget.as_render_mut().unwrap().take_children();
                let id = self.elements.insert(ElementNode {
                    parent,
                    widget,
                    kind: ElementKind::Render,
                    children: Vec::new(),
                    render_id: Some(render_id),
                    depth,
                });
                // Tag the render node with its element id for stable gesture identity.
                self.render.set_source(render_id, id.data().as_ffi());
                let mut children = Vec::with_capacity(child_widgets.len());
                for cw in child_widgets {
                    children.push(self.inflate(Some(id), cw));
                }
                self.elements[id].children = children;
                id
            }
            Category::ParentData => {
                let child_widget = widget.as_parent_data_mut().unwrap().take_child();
                let id = self.elements.insert(ElementNode {
                    parent,
                    widget,
                    kind: ElementKind::ParentData,
                    children: Vec::new(),
                    render_id: None,
                    depth,
                });
                if let Some(cw) = child_widget {
                    let child = self.inflate(Some(id), cw);
                    self.elements[id].children.push(child);
                }
                id
            }
        }
    }

    // ----- reconciliation --------------------------------------------------

    /// The core reconcile primitive: given the (optional) existing element and the
    /// (optional) new widget for one slot, return the resulting element id.
    fn update_child(
        &mut self,
        parent: ElementId,
        old: Option<ElementId>,
        new_widget: Option<AnyWidget>,
    ) -> Option<ElementId> {
        match (old, new_widget) {
            (None, None) => None,
            (Some(old), None) => {
                self.unmount(old);
                None
            }
            (None, Some(w)) => Some(self.inflate(Some(parent), w)),
            (Some(old), Some(w)) => {
                if self.can_update(old, &*w) {
                    self.update(old, w);
                    Some(old)
                } else {
                    self.unmount(old);
                    Some(self.inflate(Some(parent), w))
                }
            }
        }
    }

    /// Two widgets are compatible (element reused) iff same concrete type + key —
    /// and, for function components, the same component function.
    fn can_update(&self, old: ElementId, new_widget: &dyn Widget) -> bool {
        let existing = &self.elements[old].widget;
        let same_type =
            (existing.as_any() as &dyn Any).type_id() == (new_widget.as_any() as &dyn Any).type_id();
        if !same_type || existing.key() != new_widget.key() {
            return false;
        }
        match (existing.as_component(), new_widget.as_component()) {
            (Some((a, _)), Some((b, _))) => a == b,
            _ => true,
        }
    }

    fn update(&mut self, id: ElementId, mut new_widget: AnyWidget) {
        match category(&*new_widget) {
            Category::Function => {
                let (_, render) = new_widget.as_component().unwrap();
                // Same-instance bailout (Flutter's `identical(oldWidget, newWidget)`,
                // React's same-element bailout): a parent that hands back the very
                // same component instance (a cloned `Component` shares its render
                // closure, and with it its props) describes no new configuration, so
                // the existing subtree stands and the body is NOT re-run. Re-run
                // anyway when this element is itself dirty (its own signals fired) or
                // when any render-time context it can see changed (a re-rendered
                // ancestor provider). A dirty element that was moved out of
                // `self.dirty` by `rebuild_if_dirty` is still re-rendered by that loop.
                let same_instance = self.elements[id]
                    .widget
                    .as_component()
                    .is_some_and(|(_, old_render)| Rc::ptr_eq(&old_render, &render))
                    || matches!(
                        (
                            self.elements[id].widget.as_any().downcast_ref::<crate::component::Component>(),
                            new_widget.as_any().downcast_ref::<crate::component::Component>(),
                        ),
                        (Some(a), Some(b)) if a.same_props(b)
                    );
                if same_instance
                    && !self.dirty.contains(&id)
                    && crate::reactive::contexts_unchanged_since_render(id)
                {
                    return;
                }
                self.elements[id].widget = new_widget;
                let old_child = self.elements[id].children.first().copied();
                // Keep the component guard alive across the child reconcile so the
                // render-time contexts this component provides cover its subtree.
                let prof = crate::rebuild_profile::enter();
                let new_child = {
                    let guard = crate::reactive::begin_component(id);
                    let out = guarded_render(&render);
                    let child = self.update_child(id, old_child, out);
                    crate::reactive::end_component(guard);
                    child
                };
                if prof.is_some() {
                    let w = &self.elements[id].widget;
                    let fid = w.as_any().downcast_ref::<crate::component::Component>().map(|c| c.site);
                    crate::rebuild_profile::exit(prof, w.debug_name(), fid);
                }
                self.elements[id].children = new_child.into_iter().collect();
            }
            Category::Render => {
                let child_widgets = new_widget.as_render_mut().unwrap().take_children();
                if let Some(rid) = self.elements[id].render_id {
                    new_widget.as_render().unwrap().update_render_object(self.render.object_mut(rid));
                    // Flutter's setters mark: the new configuration may change layout or
                    // paint. (The render-tree projection no longer dirties unchanged nodes.)
                    self.render.mark_needs_layout(rid);
                }
                self.elements[id].widget = new_widget;
                self.reconcile_children(id, child_widgets);
            }
            Category::ParentData => {
                let child_widget = new_widget.as_parent_data_mut().unwrap().take_child();
                self.elements[id].widget = new_widget;
                self.parent_data_updated.push(id);
                let old_child = self.elements[id].children.first().copied();
                let new_child = self.update_child(id, old_child, child_widget);
                self.elements[id].children = new_child.into_iter().collect();
            }
        }
    }

    /// Reconcile a render element's child list against `new_widgets`.
    ///
    /// Children **without keys** match by position (the common, cheap case — kept
    /// byte-for-byte). When any child (old or new) carries a [`Key`](crate::key::Key),
    /// keyed children match by key **across positions** instead: an inserted,
    /// removed, or reordered keyed child keeps its element (and all its state and
    /// animations) instead of being rebuilt in place. This is what `keyed(..)`,
    /// `AnimatedList`, and reorderable lists rely on.
    fn reconcile_children(&mut self, parent: ElementId, new_widgets: Vec<AnyWidget>) {
        let old_children = self.elements[parent].children.clone();

        // Fast path: no keys anywhere → position matching (unchanged behavior).
        let keyed = new_widgets.iter().any(|w| w.key().is_some())
            || old_children.iter().any(|&c| self.elements[c].widget.key().is_some());
        if !keyed {
            let mut incoming: Vec<Option<AnyWidget>> = new_widgets.into_iter().map(Some).collect();
            let count = old_children.len().max(incoming.len());
            let mut result = Vec::with_capacity(count);
            for i in 0..count {
                let old = old_children.get(i).copied();
                let new_widget = incoming.get_mut(i).and_then(|slot| slot.take());
                if let Some(el) = self.update_child(parent, old, new_widget) {
                    result.push(el);
                }
            }
            self.elements[parent].children = result;
            return;
        }

        // Keyed path: index old children by key; unkeyed old fall back to position.
        let mut old_by_key: std::collections::HashMap<crate::key::Key, ElementId> =
            std::collections::HashMap::new();
        let mut old_unkeyed: std::collections::VecDeque<ElementId> = std::collections::VecDeque::new();
        // Siblings sharing a key (an app bug, e.g. two rows keyed by the same id): the
        // first stays in the map, the rest wait here in order. Overwriting the map
        // entry instead left the earlier element in no list at all — never reused,
        // never unmounted — an orphan whose parent is later freed under it.
        let mut old_dup_keys: Vec<(crate::key::Key, ElementId)> = Vec::new();
        for &old in &old_children {
            match self.elements[old].widget.key() {
                Some(k) => match old_by_key.entry(k) {
                    std::collections::hash_map::Entry::Vacant(e) => {
                        e.insert(old);
                    }
                    std::collections::hash_map::Entry::Occupied(e) => {
                        old_dup_keys.push((e.key().clone(), old))
                    }
                },
                None => old_unkeyed.push_back(old),
            }
        }
        let mut result = Vec::with_capacity(new_widgets.len());
        for w in new_widgets {
            // A keyed widget reuses the old element with the SAME key (anywhere);
            // an unkeyed one takes the next positional unkeyed old. Duplicate keys
            // match their old duplicates in order.
            let matched = match w.key() {
                Some(k) => old_by_key.remove(&k).or_else(|| {
                    let i = old_dup_keys.iter().position(|(d, _)| *d == k)?;
                    Some(old_dup_keys.remove(i).1)
                }),
                None => old_unkeyed.pop_front(),
            };
            if let Some(el) = self.update_child(parent, matched, Some(w)) {
                result.push(el);
            }
        }
        // Anything not reused (a removed key, or surplus unkeyed) is unmounted.
        for (_k, old) in old_by_key.drain() {
            self.update_child(parent, Some(old), None);
        }
        for old in old_unkeyed.drain(..).chain(old_dup_keys.into_iter().map(|(_, old)| old)) {
            self.update_child(parent, Some(old), None);
        }
        self.elements[parent].children = result;
    }

    pub(super) fn rebuild_element(&mut self, id: ElementId) {
        // Only function components are ever marked dirty (via their reactive signals);
        // render/parent-data elements are reconciled top-down by their parent's rebuild.
        debug_assert!(
            matches!(self.elements[id].kind, ElementKind::Function),
            "a dirty element must be a function component"
        );
        let (_, render) =
            self.elements[id].widget.as_component().expect("a dirty element must be a function component");
        let old_child = self.elements[id].children.first().copied();
        // Restore the ancestors' render-time contexts before rendering. A top-down
        // build has them on the stack (from each ancestor's live render); an
        // INDEPENDENT re-render (this component's own signal fired) does not — without
        // this, `consume_context` (theme overrides, focus scopes) would resolve to the
        // global fallback, e.g. a Material/Tailwind button reverting to the default on
        // hover. Ancestors are pushed outermost→innermost so the innermost wins.
        let ancestors = self.ancestor_chain(id);
        let pushed = crate::reactive::push_ancestor_contexts(&ancestors);
        // Guard spans the child reconcile (render-time contexts stay visible to the
        // subtree — same discipline as `update`/`inflate`).
        let t0 = crate::rebuild_profile::enabled().then(std::time::Instant::now);
        let prof = crate::rebuild_profile::enter();
        let new_child = {
            let guard = crate::reactive::begin_component(id);
            let out = guarded_render(&render);
            let child = self.update_child(id, old_child, out);
            crate::reactive::end_component(guard);
            child
        };
        if let Some(t0) = t0 {
            let w = &self.elements[id].widget;
            let fid = w.as_any().downcast_ref::<crate::component::Component>().map(|c| c.site);
            crate::rebuild_profile::record(w.debug_name(), fid, t0.elapsed());
            crate::rebuild_profile::exit(prof, w.debug_name(), fid);
        }
        crate::reactive::pop_pushed_contexts(pushed);
        self.elements[id].children = new_child.into_iter().collect();
    }

    /// This element's ancestors, OUTERMOST→innermost (root first, immediate parent
    /// last), excluding the element itself — the order [`push_ancestor_contexts`]
    /// expects.
    /// Stops at a freed ancestor (a guard: an element must never outlive its parent).
    fn ancestor_chain(&self, id: ElementId) -> Vec<ElementId> {
        let mut chain = Vec::new();
        let mut cur = self.elements.get(id).and_then(|n| n.parent);
        while let Some(p) = cur {
            let Some(node) = self.elements.get(p) else { break };
            chain.push(p);
            cur = node.parent;
        }
        chain.reverse();
        chain
    }

    /// Tear down this window's whole tree: unmount every element — running component
    /// cleanups (animation loops, timeouts, focus/scroll registrations) — and free its
    /// signals from the shared runtime. The shell calls this when the OS window
    /// closes. Without it the closed window's components stay alive in the shared
    /// runtime: any `create_loop` in them pins the frame loop at full rate forever,
    /// and every open/close cycle leaks the whole tree.
    pub fn dispose(&mut self) {
        self.make_current();
        if let Some(root) = self.root.take() {
            self.unmount(root);
        }
        // Drop any re-render requests already queued for this window — nothing will
        // ever drain them again.
        let _ = crate::reactive::take_pending_components(self.ui_id);
        self.dirty.clear();
        self.hovered.clear();
        self.scrollbar_drag = None;
        self.scrollbar_hover = None;
        self.viewport_hover = None;
        self.scroll_anim.clear();
        crate::task::retarget_closed_window(self.ui_id);
    }

    /// Tolerant of a half-built tree: a render panic can leave a parent listing a child
    /// that was already removed (or a subtree already torn down). Teardown must never
    /// index a missing element — it runs from `dispose` in `Drop` during unwinding,
    /// where a second panic aborts the process ("panic in a destructor during cleanup").
    fn unmount(&mut self, id: ElementId) {
        let Some(node) = self.elements.get_mut(id) else {
            return;
        };
        let children = std::mem::take(&mut node.children);
        for child in children {
            self.unmount(child);
        }
        if let ElementKind::Function = &self.elements[id].kind {
            crate::reactive::dispose_component(id);
            crate::focus::unregister(id);
        }
        if let Some(rid) = self.elements[id].render_id {
            self.render.remove_node(rid);
        }
        self.dirty.retain(|&d| d != id);
        self.elements.remove(id);
    }

    // ----- render-tree projection -----------------------------------------

    /// Re-project the element tree onto the render tree: every render element's
    /// render node gets, as its children, the nearest render descendants of its
    /// child elements — skipping component/stateful elements that own no render
    /// object. O(n) per build; simple and correct.
    pub(super) fn sync_render(&mut self, el: ElementId) {
        if let Some(rid) = self.elements[el].render_id {
            let kids = self.render_children_of(el);
            self.render.set_children(rid, kids);
        }
        for child in self.elements[el].children.clone() {
            self.sync_render(child);
        }
    }

    fn render_children_of(&self, el: ElementId) -> Vec<RenderId> {
        let mut out = Vec::new();
        for &child in &self.elements[el].children {
            if let Some(rid) = self.elements[child].render_id {
                out.push(rid);
            } else {
                out.extend(self.render_children_of(child));
            }
        }
        out
    }

    /// The label of the `Semantics` widget around `el` that describes the same render node, if any: a list without a
    /// name of its own takes the name of the group it fills (Flutter merges the two as well).
    fn label_around(&self, el: ElementId) -> Option<String> {
        let mut at = self.elements[el].parent?;
        while self.elements[at].render_id.is_none() {
            if let Some(pd) = self.elements[at].widget.as_parent_data()
                && let Ok(props) = pd.parent_data().downcast::<pebbles_render::SemanticsProps>()
                && !props.label.is_empty()
            {
                return Some(props.label);
            }
            at = self.elements[at].parent?;
        }
        None
    }

    /// Walk the element tree; for each `ParentData` element, attach its parent data
    /// to its nearest render descendant — the render node that is a direct child of
    /// the enclosing flex/stack, where that container reads it during layout.
    pub(super) fn apply_parent_data(&mut self, el: ElementId) {
        if let Some(pd) = self.elements[el].widget.as_parent_data() {
            let data = pd.parent_data();
            if let Some(rid) = self.render_children_of(el).first().copied() {
                if self.parent_data_updated.contains(&el) {
                    self.render.mark_needs_layout(rid);
                }
                // A `Semantics` widget rides the same parent-data channel but routes to
                // the node's accessibility slot instead of its layout parent-data.
                match data.downcast::<pebbles_render::SemanticsProps>() {
                    Ok(mut props) => {
                        if props.label.is_empty()
                            && let Some(label) = self.label_around(el)
                        {
                            props.label = label;
                        }
                        self.render.set_semantics(rid, *props);
                    }
                    Err(data) => self.render.set_parent_data(rid, data),
                }
            }
        }
        for child in self.elements[el].children.clone() {
            self.apply_parent_data(child);
        }
    }
}

/// Run a component's `render` under a panic boundary. On a caught panic, route it to
/// the nearest enclosing `error_boundary` (which then re-renders to its fallback) and
/// produce NO child this frame; with no boundary in scope, re-raise it — so a panic
/// with no boundary behaves exactly as before — unless the app installed a
/// [`set_render_panic_handler`](crate::set_render_panic_handler), which then gets the
/// message and the component renders nothing (the app stays alive). The panic is still reported through the
/// process panic hook. (Under `panic = "abort"` there is nothing to catch; the boundary
/// is a no-op, as with any `catch_unwind`.)
fn guarded_render(render: &Rc<dyn Fn() -> AnyWidget>) -> Option<AnyWidget> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render())) {
        Ok(out) => Some(out),
        Err(payload) => {
            if crate::reactive::trip_nearest_error_boundary()
                || crate::reactive::handle_uncaught_render_panic(&*payload)
            {
                None
            } else {
                std::panic::resume_unwind(payload);
            }
        }
    }
}

#[cfg(test)]
mod same_instance_bailout {
    //! A parent that re-renders but hands back the SAME child component instance must
    //! not re-run the child (Flutter identical-widget / React same-element bailout);
    //! new props, a dirty child, or a changed render-time context still re-run it.
    use std::cell::Cell;

    use crate::Ui;
    use crate::component::{Component, component_props};
    use crate::reactive::{Signal, create_signal, provide_context};
    use crate::widget::{AnyWidget, IntoWidget, RenderWidget, Widget};

    #[derive(Clone)]
    struct Leaf;
    impl Widget for Leaf {
        fn debug_name(&self) -> &'static str {
            "Leaf"
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn clone_box(&self) -> AnyWidget {
            Box::new(self.clone())
        }
        fn as_render(&self) -> Option<&dyn RenderWidget> {
            Some(self)
        }
        fn as_render_mut(&mut self) -> Option<&mut dyn RenderWidget> {
            Some(self)
        }
    }
    impl RenderWidget for Leaf {
        fn create_render_object(&self) -> Box<dyn pebbles_render::RenderObject> {
            Box::new(pebbles_render::RenderBoundary::new())
        }
        fn update_render_object(&self, _object: &mut dyn pebbles_render::RenderObject) {}
    }

    thread_local! {
        static CHILD_RUNS: Cell<u32> = const { Cell::new(0) };
    }

    struct ChildProps {
        own: Signal<i32>,
        #[allow(dead_code)]
        tag: i32,
    }
    fn child(p: &ChildProps) -> Leaf {
        CHILD_RUNS.with(|c| c.set(c.get() + 1));
        let _ = p.own.get();
        Leaf
    }

    struct ParentProps {
        child: Component,
        own: Signal<i32>,
        tick: Signal<i32>,
        fresh: Signal<bool>,
        provide: Signal<bool>,
    }
    fn parent(p: &ParentProps) -> AnyWidget {
        let tick = p.tick.get();
        if p.provide.get() {
            provide_context(tick);
        }
        if p.fresh.get() {
            component_props(child, ChildProps { own: p.own, tag: tick }).into_widget()
        } else {
            p.child.clone().into_widget()
        }
    }

    fn runs() -> u32 {
        CHILD_RUNS.with(Cell::get)
    }

    #[test]
    fn same_child_instance_is_not_rerun_but_new_props_dirty_and_context_are() {
        let own = create_signal(0);
        let tick = create_signal(0);
        let fresh = create_signal(false);
        let provide = create_signal(false);
        let stored = component_props(child, ChildProps { own, tag: 0 });
        let mut ui = Ui::new();
        ui.mount_root(
            component_props(parent, ParentProps { child: stored, own, tick, fresh, provide }).into_widget(),
        );
        assert_eq!(runs(), 1, "mount runs the child once");

        // Parent re-renders, hands back the same instance: child body must not re-run.
        tick.set(1);
        assert!(ui.rebuild_if_dirty());
        assert_eq!(runs(), 1, "same instance → child skipped");
        tick.set(2);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 1, "still skipped on repeated parent rebuilds");

        // The child's own signal still re-runs it (alone, and together with the parent).
        own.set(1);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 2, "dirty child re-runs");
        own.set(2);
        tick.set(3);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 3, "dirty child re-runs exactly once even when its parent also rebuilt");

        // A changed render-time context above the child forces a re-run.
        provide.set(true);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 4, "new context value → child re-runs");
        provide.set(false);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 5, "removed context → child re-runs");

        // A fresh instance (new props) re-runs every time.
        fresh.set(true);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 6, "new instance → child re-runs");
        tick.set(4);
        ui.rebuild_if_dirty();
        assert_eq!(runs(), 7, "new instance each parent render → child re-runs each time");
    }
}

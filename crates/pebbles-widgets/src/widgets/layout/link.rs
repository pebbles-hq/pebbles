//! [`CompositedTransformTarget`] and [`CompositedTransformFollower`]: a widget that stands beside another one wherever the two are in the
//! tree, tied by a [`LayerLink`] (Flutter's widgets of the same names).

use pebbles_foundation::{Alignment, Offset};
use pebbles_render::{LayerLink, RenderLinkFollower, RenderLinkTarget, RenderObject};

use pebbles_core::widget::{AnyWidget, IntoWidget, RenderWidget};

/// What the followers of `link` stand beside.
#[derive(Clone)]
pub struct CompositedTransformTarget {
    link: LayerLink,
    child: Option<AnyWidget>,
}

/// `child` as the target of `link`: it looks and behaves as before, and the [`composited_transform_follower`]s of the same link stand
/// beside it.
pub fn composited_transform_target(link: &LayerLink, child: impl IntoWidget) -> CompositedTransformTarget {
    CompositedTransformTarget { link: link.clone(), child: Some(child.into_widget()) }
}

pebbles_core::render_widget!(CompositedTransformTarget);

impl RenderWidget for CompositedTransformTarget {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderLinkTarget { link: self.link.clone() })
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(t) = object.downcast_mut::<RenderLinkTarget>() {
            t.link = self.link.clone();
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

/// A widget that stands beside the target of its link.
#[derive(Clone)]
pub struct CompositedTransformFollower {
    link: LayerLink,
    target_anchor: Alignment,
    follower_anchor: Alignment,
    offset: Offset,
    show_when_unlinked: bool,
    keep_inside: Option<f64>,
    child: Option<AnyWidget>,
}

/// `child` beside the target of `link`: its top left corner on the target's, until the anchors and the offset say otherwise. It moves,
/// turns and scales with the target, in the same frame.
///
/// It is painted and hit where it stands, but in its own place in the tree: put it in a layer over the page (a `stack`), whose size
/// is where the pointer can reach it.
pub fn composited_transform_follower(
    link: &LayerLink,
    child: impl IntoWidget,
) -> CompositedTransformFollower {
    CompositedTransformFollower {
        link: link.clone(),
        target_anchor: Alignment::TOP_LEFT,
        follower_anchor: Alignment::TOP_LEFT,
        offset: Offset::ZERO,
        show_when_unlinked: true,
        keep_inside: None,
        child: Some(child.into_widget()),
    }
}

impl CompositedTransformFollower {
    /// The point of the target that the follower's own anchor lies on.
    pub fn target_anchor(mut self, anchor: Alignment) -> Self {
        self.target_anchor = anchor;
        self
    }
    /// The point of the follower that lies on the target's anchor.
    pub fn follower_anchor(mut self, anchor: Alignment) -> Self {
        self.follower_anchor = anchor;
        self
    }
    /// Moved by this from there, in the target's pixels.
    pub fn offset(mut self, offset: Offset) -> Self {
        self.offset = offset;
        self
    }
    /// Whether it is shown, where the layout put it, while there is no target (default `true`, as in Flutter).
    pub fn show_when_unlinked(mut self, show: bool) -> Self {
        self.show_when_unlinked = show;
        self
    }
    /// Stay `margin` away from the edges of the nearest box around it that is larger than it (the layer it is in), and go to the target's
    /// other side when there is no room on this one, as a browser places a menu (not in Flutter).
    pub fn keep_inside(mut self, margin: f64) -> Self {
        self.keep_inside = Some(margin);
        self
    }
    fn configure(&self, f: &mut RenderLinkFollower) {
        f.link = self.link.clone();
        f.target_anchor = self.target_anchor;
        f.follower_anchor = self.follower_anchor;
        f.offset = self.offset;
        f.show_when_unlinked = self.show_when_unlinked;
        f.keep_inside = self.keep_inside;
    }
}

pebbles_core::render_widget!(CompositedTransformFollower);

impl RenderWidget for CompositedTransformFollower {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        let mut f = RenderLinkFollower::new(self.link.clone());
        self.configure(&mut f);
        Box::new(f)
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(f) = object.downcast_mut::<RenderLinkFollower>() {
            self.configure(f);
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

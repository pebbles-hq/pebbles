//! Compositing widgets: [`Opacity`] and [`ClipRRect`].

use pebbles_render::{BorderRadius, CornerShape, RenderClipRRect, RenderObject, RenderOpacity};

use pebbles_core::widget::{AnyWidget, RenderWidget};

/// Fades its child by a uniform alpha in `0.0..=1.0`.
#[derive(Clone)]
pub struct Opacity {
    pub opacity: f32,
    child: Option<AnyWidget>,
}

impl Opacity {
    pub fn new(opacity: f32, child: impl pebbles_core::IntoWidget) -> Self {
        Opacity { opacity: opacity.clamp(0.0, 1.0), child: Some(child.into_widget()) }
    }
}

pebbles_core::render_widget!(Opacity);

impl RenderWidget for Opacity {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(RenderOpacity::new(self.opacity))
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(r) = object.downcast_mut::<RenderOpacity>() {
            r.opacity = self.opacity;
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

/// Clips its child to a rounded rectangle.
#[derive(Clone)]
pub struct ClipRRect {
    pub radius: BorderRadius,
    pub corner_shape: CornerShape,
    child: Option<AnyWidget>,
}

impl ClipRRect {
    pub fn new(radius: BorderRadius, child: impl pebbles_core::IntoWidget) -> Self {
        ClipRRect { radius, corner_shape: CornerShape::Round, child: Some(child.into_widget()) }
    }
    /// Smooth, cut, scooped or notched corners, for a child inside a box that has them.
    pub fn corner_shape(mut self, shape: CornerShape) -> Self {
        self.corner_shape = shape;
        self
    }
}

pebbles_core::render_widget!(ClipRRect);

impl RenderWidget for ClipRRect {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        let mut r = RenderClipRRect::new(self.radius);
        r.corner_shape = self.corner_shape;
        Box::new(r)
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(r) = object.downcast_mut::<RenderClipRRect>() {
            r.radius = self.radius;
            r.corner_shape = self.corner_shape;
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

/// A repaint boundary: the child subtree encodes into a retained scene fragment,
/// re-encoded only when something inside it changes — clean frames re-APPEND the
/// fragment at the current offset instead of re-encoding glyphs and paths.
/// Virtualized list items get one automatically; wrap expensive static subtrees
/// manually when profiling shows re-encode cost.
#[derive(Clone)]
pub struct RepaintBoundary {
    child: Option<AnyWidget>,
}

/// Wrap `child` in a [`RepaintBoundary`].
pub fn repaint_boundary(child: impl pebbles_core::IntoWidget) -> RepaintBoundary {
    RepaintBoundary { child: Some(child.into_widget()) }
}

pebbles_core::render_widget!(RepaintBoundary);

impl RenderWidget for RepaintBoundary {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(pebbles_render::RenderBoundary::new())
    }
    fn update_render_object(&self, _object: &mut dyn RenderObject) {}
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

// ---------------------------------------------------------------------------
// Lowercase constructor fns (D10)
// ---------------------------------------------------------------------------

/// Render `child` at `opacity` (0.0 transparent … 1.0 opaque).
pub fn opacity(opacity: f32, child: impl pebbles_core::IntoWidget) -> Opacity {
    Opacity::new(opacity, child)
}

/// Clip `child` to a rounded rectangle of `radius`.
pub fn clip_rrect(radius: BorderRadius, child: impl pebbles_core::IntoWidget) -> ClipRRect {
    ClipRRect::new(radius, child)
}

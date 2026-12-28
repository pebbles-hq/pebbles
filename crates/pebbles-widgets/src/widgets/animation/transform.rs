//! [`Transform`] — rotate, scale, translate or skew a child (paint + hit-test),
//! around a configurable origin. Flutter's `Transform`.

use pebbles_foundation::Alignment;
use pebbles_render::{Affine, RenderObject, RenderTransform};

use pebbles_core::widget::{AnyWidget, IntoWidget, RenderWidget};

/// Applies an affine [`transform`] to its child.
#[derive(Clone)]
pub struct Transform {
    matrix: Affine,
    alignment: Alignment,
    /// A column-major `Matrix4` (perspective allowed), when built with [`Transform::matrix4`].
    matrix4: Option<[f64; 16]>,
    /// See [`Transform::zoom`].
    line_scale: Option<f64>,
    child: Option<AnyWidget>,
}

/// Transform `child` by an arbitrary affine matrix (origin defaults to the center).
pub fn transform(matrix: Affine, child: impl IntoWidget) -> Transform {
    Transform {
        matrix,
        alignment: Alignment::CENTER,
        matrix4: None,
        line_scale: None,
        child: Some(child.into_widget()),
    }
}

impl Transform {
    /// Transform by a Flutter-style column-major `Matrix4` — perspective included (09 §10.7):
    /// painted through a projected layer and hit-tested through its inverse.
    pub fn matrix4(m: [f64; 16], child: impl IntoWidget) -> Self {
        Transform {
            matrix: Affine::IDENTITY,
            alignment: Alignment::CENTER,
            matrix4: Some(m),
            line_scale: None,
            child: Some(child.into_widget()),
        }
    }
    /// Rotate `radians` clockwise around the origin.
    pub fn rotate(radians: f64, child: impl IntoWidget) -> Self {
        transform(Affine::rotate(radians), child)
    }
    /// Uniformly scale by `factor`.
    pub fn scale(factor: f64, child: impl IntoWidget) -> Self {
        transform(Affine::scale(factor), child)
    }
    /// Show `child` zoomed by `factor`, as a browser's page zoom or a design tool does: like [`scale`](Self::scale), but borders are whole
    /// device pixels wide and never thinner than one. Scaled down they would fade away. Layout stays as it is.
    pub fn zoom(factor: f64, child: impl IntoWidget) -> Self {
        let line_scale = Some(factor * crate::widgets::device_pixel_ratio());
        Transform { line_scale, ..Self::scale(factor, child) }
    }
    /// Scale by `sx`/`sy` independently.
    pub fn scale_xy(sx: f64, sy: f64, child: impl IntoWidget) -> Self {
        transform(Affine::scale_non_uniform(sx, sy), child)
    }
    /// Translate by `dx`/`dy` at paint time (does not affect layout).
    pub fn translate(dx: f64, dy: f64, child: impl IntoWidget) -> Self {
        transform(Affine::translate((dx, dy)), child)
    }
    /// The origin the transform pivots around (`-1..1` per axis; default center).
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl Transform {
    fn object(&self) -> RenderTransform {
        let t = match self.matrix4 {
            Some(m) => RenderTransform::matrix4(m, self.alignment),
            None => RenderTransform::new(self.matrix, self.alignment),
        };
        RenderTransform { line_scale: self.line_scale, ..t }
    }
}

pebbles_core::render_widget!(Transform);

impl RenderWidget for Transform {
    fn create_render_object(&self) -> Box<dyn RenderObject> {
        Box::new(self.object())
    }
    fn update_render_object(&self, object: &mut dyn RenderObject) {
        if let Some(t) = object.downcast_mut::<RenderTransform>() {
            *t = self.object();
        }
    }
    fn take_children(&mut self) -> Vec<AnyWidget> {
        self.child.take().into_iter().collect()
    }
}

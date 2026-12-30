//! # pebbles-render
//!
//! The render layer: the tree of [`RenderObject`]s that actually performs layout
//! and painting. It sits between the widget layer (which builds and reconciles it)
//! and the GPU shell (which rasterizes the backend-neutral [`Scene`] it paints into —
//! a recorded display list consumed by whichever backend the build selects).
//!
//! ## The box layout protocol
//! Layout follows Flutter's model exactly: a parent passes each child
//! [`BoxConstraints`]; the child returns a [`Size`](pebbles_foundation::Size) that
//! satisfies them; the parent positions the child. See [`RenderObject::layout`].
//!
//! ## The trees are arenas
//! All render objects live in a single [`RenderTree`] arena keyed by generational
//! [`RenderId`]s, traversed through [`LayoutCx`] / [`PaintCx`]. See [`tree`] for why.

#[doc(hidden)]
pub mod __fuzz;
pub mod constraints;
mod corner;
pub mod decoration;
pub mod direction;
pub mod fonts;
pub mod inspect;
mod lerp;
pub mod object;
pub mod objects;
pub mod paint;
pub mod scroll_metrics;
pub mod stats;
pub mod text;
pub mod text_edit;
pub mod tree;

/// Whether `PEBBLES_SCROLL_DEBUG=1` is set: logs every wheel / touchpad scroll (delta
/// kind, phase, offset before/after, max extent), every programmatic scroll jump and every
/// scroll-view mount to stderr — capture it when a scroll misbehaves.
pub fn scroll_debug() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PEBBLES_SCROLL_DEBUG").is_ok_and(|v| !v.is_empty() && v != "0"))
}

pub use constraints::BoxConstraints;
pub use corner::CornerShape;
pub use decoration::{
    Background, BackgroundPaint, BlendMode, Border, BorderRadius, BorderSide, BorderStyle, BoxDecoration,
    BoxShadow, BoxShape, DecorationImage, Gradient, GradientPaint, Image, ImageFit, ImageRepeat, TileMode,
    image_from_rgba8,
};
pub use direction::{set_text_direction, text_direction};
pub use inspect::{InspectNode, format_chain, inspect_at};
// (Image = peniko ImageBrush)
pub use fonts::{
    BUILTIN_FAMILIES, DEFAULT_FAMILY, available_families, builtin_families, builtin_fonts, font_family_names,
    has_family, is_builtin, register_runtime_font, register_user_font,
};
pub use lerp::Lerp;
pub use object::{HitBehavior, RenderObject, SemanticsFlag};
pub use objects::{
    Canvas, Cursor, FlexParentData, FontFeature, FontStyle, FontVariation, FontWeight, IconData, IconKind,
    IconPrim, LayerLink, ParagraphStyle, Placeholder, PlaceholderAlignment, PointerButton, PointerEvent,
    PointerScrollEvent, PointerSignalCallback, RefreshState, RenderAlign, RenderAnimatedSize,
    RenderAspectRatio, RenderBackdropFilter, RenderBaseline, RenderBoundary, RenderCanvas, RenderClipOval,
    RenderClipPath, RenderClipRRect, RenderColorFilter, RenderColoredBox, RenderConstrainedBox,
    RenderContentProbe, RenderCustomMultiChild, RenderCustomSingleChild, RenderDecoratedBox, RenderFittedBox,
    RenderFlex, RenderFlow, RenderFractionalTranslation, RenderFractionallySizedBox, RenderIcon,
    RenderImageFilter, RenderIntrinsicHeight, RenderIntrinsicWidth, RenderLimitedBox, RenderLinkFollower,
    RenderLinkTarget, RenderList, RenderMeasureProbe, RenderOffstage, RenderOpacity, RenderOverflowBar,
    RenderOverflowBox, RenderPadding, RenderParagraph, RenderPointerBarrier, RenderPointerListener,
    RenderPositionProbe, RenderRotatedBox, RenderScroll, RenderSemanticsBoundary, RenderShaderMask,
    RenderSizedOverflowBox, RenderSpinner, RenderStack, RenderTable, RenderTextField, RenderTransform,
    RenderView, RenderWrap, ScrollEvent, ScrollHandle, ScrollMetrics, ScrollNotification, ScrollPhysics,
    ScrollUnit, ScrollbarPolicy, ScrollbarStyle, SemanticsNode, SemanticsProps, SemanticsRole, SizeChange,
    SizeFn, StackFit, StackParentData, StrutStyle, TableColumnWidth, TapCallback, TextDecoration,
    TextDecorationStyle, TextFieldStyle, TextShadow, TextSpanStyle, TextStroke, TextStyle, set_icon_override,
    tabler,
};
pub use text::{SystemFonts, TextCensus, TextEnv, TextLayout, measure_text, monospace_cell};
pub use tree::{Frames, IntrinsicCx, LayoutCx, PaintCx, RenderId, RenderNode, RenderTree};

/// Re-export the active backend's retained scene type the paint layer targets.
pub use crate::paint::Scene;
/// Re-export the image filters of `ImageFiltered` / `BackdropFilter` (09 §10).
pub use crate::paint::display_list::{BlurEdge, LayerEffect};
/// Re-export the 2D affine transform used by [`RenderTransform`].
pub use kurbo::Affine;
/// Re-export the Bézier path type used by `ClipPath` clip delegates.
pub use kurbo::BezPath;

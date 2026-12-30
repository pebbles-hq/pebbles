//! The built-in render objects. Each corresponds to one low-level layout or paint
//! behavior; the widget layer composes them into the familiar widget catalog.

mod animated_size;
mod aspect;
mod basic;
mod boundary;
mod canvas;
pub(crate) mod decorated;
mod effects;
mod effects_extra;
mod fitted;
mod flex;
mod fractional;
mod icon;
mod intrinsic;
mod layout_extra;
mod link;
mod list;
mod measure;
mod overflow;
mod overflow_bar;
mod paragraph;
mod pointer;
mod scroll;
mod semantics;
mod spinner;
mod stack;
mod text_field;
mod text_style;
mod transform;
mod view;
mod wrap;

#[cfg(debug_assertions)]
#[cfg(debug_assertions)]
pub use crate::text::{layout_count, reset_layout_count, reset_shape_count, shape_count};
pub use animated_size::{RenderAnimatedSize, SizeChange};
pub use aspect::RenderAspectRatio;
pub use basic::{
    RenderAlign, RenderColoredBox, RenderConstrainedBox, RenderPadding, RenderPointerBarrier,
    RenderSemanticsBoundary,
};
pub use boundary::RenderBoundary;
pub use canvas::{Canvas, RenderCanvas};
pub use decorated::RenderDecoratedBox;
pub use effects::{RenderClipRRect, RenderOpacity};
pub use effects_extra::{
    RenderBackdropFilter, RenderClipOval, RenderClipPath, RenderColorFilter, RenderImageFilter,
    RenderShaderMask,
};
pub use fitted::RenderFittedBox;
pub use flex::{FlexParentData, RenderFlex};
pub use fractional::RenderFractionallySizedBox;
pub use icon::{IconData, IconKind, IconPrim, RenderIcon, path_cache_stats, set_icon_override, tabler};
pub use intrinsic::{RenderIntrinsicHeight, RenderIntrinsicWidth};
pub use layout_extra::{
    RenderBaseline, RenderCustomMultiChild, RenderCustomSingleChild, RenderFlow, RenderFractionalTranslation,
    RenderOffstage, RenderRotatedBox, RenderSizedOverflowBox, RenderTable, SizeFn, TableColumnWidth,
};
pub use link::{LayerLink, RenderLinkFollower, RenderLinkTarget};
pub use list::RenderList;
pub use measure::{RenderContentProbe, RenderMeasureProbe, RenderPositionProbe};
pub use overflow::{RenderLimitedBox, RenderOverflowBox};
pub use overflow_bar::RenderOverflowBar;
pub use paragraph::{
    FontFeature, FontVariation, ParagraphStyle, Placeholder, PlaceholderAlignment, RenderParagraph,
    StrutStyle, TextDecorationStyle, TextShadow, TextSpanStyle, TextStroke,
};
pub use pointer::{
    Cursor, PointerButton, PointerEvent, PointerScrollEvent, PointerSignalCallback, RenderPointerListener,
    ScrollUnit, TapCallback,
};
pub use scroll::{
    RefreshState, RenderScroll, ScrollEvent, ScrollHandle, ScrollMetrics, ScrollNotification, ScrollPhysics,
    ScrollbarPolicy, ScrollbarStyle,
};
pub use semantics::{SemanticsNode, SemanticsProps, SemanticsRole};
pub use spinner::RenderSpinner;
pub use stack::{RenderStack, StackFit, StackParentData};
pub use text_field::{RenderTextField, TextFieldStyle};
pub use text_style::{FontStyle, FontWeight, TextDecoration, TextStyle};
pub use transform::RenderTransform;
pub use view::RenderView;
pub use wrap::RenderWrap;

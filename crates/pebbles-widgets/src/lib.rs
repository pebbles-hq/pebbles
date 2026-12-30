//! # pebbles-widgets
//!
//! The catalog layer — the Flutter-inspired widgets and components
//! developers actually compose. The runtime that builds and reconciles them lives
//! in [`pebbles_core`] (re-exported through the `pebbles` umbrella's prelude).
//!
//! * The primitives in [`widgets`] — `Text`, `Row`, `Column`, `Container`,
//!   `GestureDetector`, `Padding`, `Align`/`center`, `SizedBox`, `Stack`, …
//! * The higher-level set in [`components`] — buttons, toggles, tabs, tables,
//!   navigation chrome, surfaces — built from those primitives.
//! * The design system: [`Theme`]/[`Colors`] tokens and the general [`Style`] system.

//! ### Crate layout
//!
//! Five groups, each a directory:
//!
//! * [`widgets`] — the Flutter-style primitives (each backed by a render object)
//! * [`components`] — the component catalog, by role (input / display /
//!   layout / navigation)
//! * `design` — the look: theme tokens, the style system, modifiers, fonts,
//!   text direction
//! * `services` — the ambient layers above the tree: overlays, dialogs, sheets,
//!   toasts, the global menu
//! * `platform` — OS surfaces: secondary windows, the native menu bar
//!
//! `design`, `services` and `platform` group for navigation only — every module
//! inside them is re-exported here, so the public paths remain flat
//! (`pebbles_widgets::theme`, `pebbles_widgets::overlay`, …).

pub mod components;
pub mod side;
pub mod widgets;

mod design;
mod platform;
mod services;

// The grouped modules, re-exported flat so the public API is unchanged by the
// internal organization.
#[cfg(feature = "image-view")]
pub use components::display::image_view;
pub use design::{fonts, modifiers, style, text_direction, theme, widget_state};
pub use platform::{native_menu, window, window_chrome};
pub use services::{dialog, dialog_window, global_menu, overlay, sheet, toast};

pub use dialog::{AlertDialog, Dialog, DialogId, alert_dialog, close_dialog, dialog};
pub use dialog_window::{
    ButtonRole, ChoiceWindow, ConfirmWindow, DialogIcon, DialogWindow, Done, MessageWindow, ProgressHandle,
    ProgressWindow, PromptWindow, ShowIn, choice_window, confirm_window, dialog_window,
    forget_remembered_answer, message_window, progress_window, prompt_window, remembered_answers,
    set_remembered_answers,
};
pub use fonts::{builtins, families, has, is_builtin};
pub use global_menu::{
    block_context_menu, global_menu_on, is_global_menu_enabled, on_context_menu, reset_global_menu,
    set_global_menu, set_global_menu_enabled, set_global_menu_style, set_global_menu_width,
    show_here as show_global_menu_here,
};
pub use window::{
    Blocks, ExitResponse, MAIN_WINDOW, MonitorInfo, Placement, Window, WindowButtons, WindowId, WindowKind,
    answer, close_window, confirm_exit, focus_window, minimize_window, monitors, on_exit_requested,
    set_monitors, set_window_maximized, set_window_position, set_window_resizable, set_window_title,
    this_window, window,
};
// `window::set_window_size` (OS resize) is intentionally NOT re-exported at the crate
// root to avoid colliding with `overlay::set_window_size` (popover sizing); reach it as
// `window::set_window_size`.
#[cfg(feature = "image-view")]
pub use image_view::{ImageView, evict_image, use_image};
pub use modifiers::ModifierExt;
pub use native_menu::{MenuBar, NativeEntry, NativeMenu, menu, menu_bar};
pub use overlay::{OverlayHost, hide_overlay, hide_passive, show_overlay, show_passive, show_passive_flip};
pub use sheet::{Sheet, SheetId, close_sheet, sheet};
pub use side::Side;
pub use style::{Style, StyleExt, style, styled, styles};
#[cfg(feature = "image-view")]
pub use style::{image_from_bytes, image_from_path};
pub use text_direction::{set_text_direction, text_direction};
pub use theme::{
    Brightness, Colors, ControlMetrics, ControlSize, DesignLanguage, SizeScale, Theme, ThemeMode,
    action_cursor, design, platform_brightness, set_design, set_theme, set_theme_mode, set_themes, theme,
    theme_mode, theme_override, toggle_theme,
};
pub use toast::{Toast, ToastId, ToastVariant, dismiss_toast, toast};
pub use widget_state::{WidgetState, WidgetStateProperty, WidgetStates};
pub use widgets::{
    Align, AnimatedContainer, AnimatedGrid, AnimatedList, AspectRatio, CanvasWidget, ClipRRect, ColoredBox,
    Column, ConstrainedBox, Container, DecoratedBox, DefaultTextStyle, EditableText, Expanded, FittedBox,
    Flexible, FractionallySizedBox, GestureDetector, GridView, IntrinsicHeight, IntrinsicWidth, Keyed,
    LimitedBox, ListView, Opacity, OverflowBox, Padding, Positioned, RepaintBoundary, RichText, Row,
    ScrollController, ScrollEvent, ScrollExt, ScrollMetrics, ScrollNotification, ScrollbarPolicy,
    ScrollbarStyle, SelectionGroup, Semantics, SemanticsBoundary, SemanticsExt, SemanticsProps,
    SemanticsRole, Shrinkable, SingleChildScrollView, SizedBox, Spinner, Stack, Text, TextSpan, Transform,
    View, Wrap, align, animated_container, animated_default_text_style, animated_grid, animated_list,
    aspect_ratio, block_semantics, canvas, center, clip_rrect, colored_box, column, constrained_box,
    container, default_text_style, describe_semantics, editable, exclude_semantics, expanded, fitted_box,
    flexible, focus_scope, fractionally_sized_box, gap_h, gap_w, gesture_detector, intrinsic_height,
    intrinsic_width, keyed, limited_box, list_view, merge_semantics, opacity, overflow_box, padding,
    positioned, repaint_boundary, row, scroll_view, selection_group, semantics, shrinkable, sized_box,
    spacer, span, spinner, stack, text, text_rich, text_signal, transform, use_scroll_controller,
    use_scroll_restoration, widget_span, wrap,
};
pub use widgets::{
    AnimatedAlign, AnimatedCrossFade, AnimatedOpacity, AnimatedPadding, AnimatedPositioned, AnimatedRotation,
    AnimatedScale, AnimatedSlide, AnimatedSwitcher, DecoratedBoxTransition, Dismissible, FadeTransition,
    PositionedTransition, RotationTransition, ScaleTransition, SizeTransition, SlideTransition,
    animated_align, animated_cross_fade, animated_opacity, animated_padding, animated_positioned,
    animated_rotation, animated_scale, animated_slide, animated_switcher, decorated_box_transition,
    dismissible, fade_transition, positioned_transition, rotation_transition, scale_transition,
    size_transition, slide_transition,
};
// `ExtentProbe`/`extent_probe` live in `widgets/` like every other widget; re-exported
// here so the crate root stays the single flat surface (`pebbles_widgets::ExtentProbe`).
pub use widgets::{ExtentProbe, PositionProbe, extent_probe, position_probe};
// async builder (Flutter's StreamBuilder, over the reactive Channel)
pub use widgets::{StreamBuilder, stream_builder};
// control flow (SolidJS-style For / Suspense / ErrorBoundary)
pub use widgets::{error_boundary, for_each, suspense};
// drag & drop / pointer control (Flutter's Draggable / DragTarget / Ignore/AbsorbPointer
// / ReorderableListView / InteractiveViewer)
pub use widgets::file_drop;
pub use widgets::{
    DragTarget, Draggable, FileDropTarget, InteractiveViewer, PointerControl, ReorderableListView,
    absorb_pointer, cancel_drag, census_drag_targets, drag_in_progress, drag_pointer, drag_pointer_tracked,
    drag_target, draggable, end_drag, file_drop_target, ignore_pointer, interactive_viewer,
    long_press_draggable, reorderable_list_view, start_drag, update_drag,
};
// sizes and numbers that go to a new value over time; a row that becomes a column; squared paper
pub use widgets::{
    AnimatedFractionallySizedBox, AnimatedSize, GridPaper, OverflowBar, TweenAnimationBuilder,
    animated_fractionally_sized_box, animated_size, grid_paper, overflow_bar, tween_animation_builder,
};

// painting & effects (siblings of clip_rrect / opacity)
pub use widgets::{
    BackdropFilter, ClipOval, ClipPath, ColorFiltered, ImageFiltered, ShaderMask, backdrop_filter, clip_oval,
    clip_path, clip_rect, color_filtered, image_filtered, shader_mask,
};
// window metrics + mobile widgets (Flutter's MediaQuery / SafeArea / OrientationBuilder /
// PopScope / SystemChrome). The `set_*` metrics are driven by the mobile shell.
pub use widgets::{
    Breakpoint, MediaQueryData, Orientation, OrientationBuilder, PopScope, SafeArea, SystemUiOverlayStyle,
    back_is_blocked, breakpoint, device_pixel_ratio, dispatch_back, drop_window_metrics, media_query,
    orientation_builder, pop_scope, safe_area, set_device_pixel_ratio, set_safe_area_padding,
    set_system_ui_overlay_style, set_text_scale, set_view_insets, system_ui_overlay_style,
};
// layout (the long-tail Flutter layout widgets)
pub use widgets::{
    Baseline, CustomMultiChildLayout, CustomSingleChildLayout, Flow, FractionalTranslation, LayoutBuilder,
    LayoutTable, ListBody, Offstage, RotatedBox, SizedOverflowBox, TableColumnWidth, Visibility, baseline,
    custom_multi_child_layout, custom_single_child_layout, flow, fractional_translation, indexed_stack,
    layout_builder, layout_table, list_body, offstage, rotated_box, sized_overflow_box, unconstrained_box,
    visibility,
};
pub use widgets::{
    CompositedTransformFollower, CompositedTransformTarget, composited_transform_follower,
    composited_transform_target,
};
// The immediate-mode drawing surface (H2) a `canvas(..)` painter receives.
pub use pebbles_render::Canvas;

pub use components::*;

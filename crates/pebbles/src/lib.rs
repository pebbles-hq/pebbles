//! # Pebbles
//!
//! A GUI framework for Rust: a Flutter-inspired widget model with SolidJS-style
//! fine-grained reactivity.
//!
//! Pebbles pairs **Flutter's widget model** for building UI with **Solid's signals**
//! for state. It keeps Flutter's three-tree architecture — **Widget → Element →
//! RenderObject** — and box layout protocol (constraints down, sizes up, parent sets
//! position), but state is a `create_signal` you read and write directly: reading a
//! signal inside a component subscribes it, writing re-renders only the components
//! that read it. No `StatefulWidget`, no `setState`, no `Rc<RefCell>` dance.
//!
//! A component is a plain function; local state is a signal; a handler is a closure:
//!
//! ```ignore
//! use pebbles::prelude::*;
//!
//! fn counter() -> Element {
//!     let count = create_signal(0);
//!     center(column(children![
//!         text(format!("{}", count.get())).size(48.0),
//!         button("+").on_pressed(move || count.update(|c| *c += 1)),
//!     ]))
//!     .into_widget()
//! }
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     App::new(component(counter)).title("Counter").run()
//! }
//! ```
//!
//! Global state (shared across the whole app, even across windows) is the *same*
//! `create_signal` primitive created at app scope — that's the Solid model. This
//! umbrella crate re-exports the layered crates and offers a [`prelude`] with
//! everything you need.

/// Every Pebbles hook in one indexed place (also flat in [`prelude`]).
pub mod hooks;

pub use pebbles_core as core;
pub use pebbles_foundation as foundation;
pub use pebbles_render as render;
pub use pebbles_shell as shell;
pub use pebbles_widgets as widgets;

/// The cross-platform entry-point attribute — `#[pebbles::main]` (see the macro
/// docs). Re-exported at the crate root so the path form resolves.
pub use pebbles_macros::main;

/// Everything you need to build a Pebbles app, in one glob import.
pub mod prelude {
    // foundation
    pub use pebbles_foundation::{
        Alignment, Axis, BoxFit, Color, CrossAxisAlignment, EdgeInsets, FlexFit, MainAxisAlignment,
        MainAxisSize, Offset, Rect, Size, TextAlign, TextBaseline, TextDirection, VerticalDirection,
        WrapAlignment, palette,
    };
    // Compile-time platform detection: `platform::is_web()`, `Platform::current()`, etc.
    // Branch before calling a platform-specific API (see PLATFORMS.md).
    pub use pebbles_foundation::platform::{self, Platform};

    // render-level styling primitives (for advanced/custom decoration) + events
    pub use pebbles_render::{
        Affine, Background, BackgroundPaint, BezPath, BlendMode, Border, BorderRadius, BorderSide,
        BorderStyle, BoxConstraints, BoxDecoration, BoxShadow, BoxShape, CornerShape, Cursor,
        DecorationImage, FontFeature, FontStyle, FontVariation, FontWeight, Gradient, IconData, IconKind,
        IconPrim, Image, ImageFit, ImageRepeat, Lerp, PointerButton, PointerEvent, RefreshState,
        ScrollPhysics, StackFit, TextDecoration, TextDecorationStyle, TextShadow, TextStroke, TextStyle,
        TileMode, image_from_rgba8, set_icon_override, tabler,
    };

    // runtime (pebbles-core): reactivity (SolidJS-style) + function components + focus
    pub use pebbles_core::{
        Channel, Component, Curve, Element, FocusNode, KeyInput, Motion, Port, Resource, ScopeTag, Signal,
        Spring, Store, Transition, action, action_event, animate_spring, animate_to, animate_to_with,
        animated, animated_spring, animated_with, channel, component, component_memo, component_props,
        consume_context, create_effect, create_focus, create_focus_scope, create_memo, create_resource,
        create_shortcut, create_shortcut_if, create_shortcut_if_of, create_signal, create_store,
        create_timeout, ports, prefers_reduced_motion, provide_context, set_prefers_reduced_motion, spawn,
        spawn_after, transition, untrack, use_bounds, use_size,
    };
    // shortcut key vocabulary + wasm-safe timers (siblings of create_shortcut / create_timeout,
    // which were in the prelude while their companion types/fns were not).
    pub use pebbles_core::{Key, Mods, Shortcut, ShortcutKey, clear_timeout, set_timeout};
    // raw key events (Flutter's KeyEvent / Focus.onKeyEvent) — `FocusNode::on_key_event`.
    pub use pebbles_core::keyboard::NamedKey;
    pub use pebbles_core::{KeyEvent, KeyEventKind, KeyEventResult, LogicalKey, PhysicalKey};
    // The rest of the hook surface (was reachable only via `pebbles::core::…`).
    pub use pebbles_core::{
        Blink, ErrorBoundaryHandle, RootDisposer, create_blink, create_cleanup, create_loop,
        create_loop_while, create_memo_with, create_root, create_root_signal, create_selector,
        create_unique_id, on, on_defer, on_mount,
    };
    #[cfg(all(feature = "tokio", not(target_family = "wasm")))]
    pub use pebbles_core::{create_resource_future, spawn_future};
    // router runtime — the imperative navigation API (`router::navigate`, `router::path`,
    // `router::add_guard`, …) behind the route_view / link / outlet widgets. Exposed as a
    // module rather than flattened, since its verbs (path/query/title/replace) are generic.
    // Was reachable only as `pebbles::core::router::…`.
    pub use pebbles_core::router;

    // runtime (pebbles-core): the widget contract + reconciler handles
    pub use pebbles_core::{
        AnyWidget, Callback, ElementId, IntoChildren, IntoWidget, ParentDataWidget, RenderWidget, Ui, Widget,
    };

    // font discovery: bundled families + everything installed on the host
    pub use pebbles_widgets::{builtins, families, has, is_builtin};

    // theming + the general style system (RN/CSS-like, apply anywhere), incl. the
    // design languages (Default / Material / Tailwind) applied across the whole catalog
    pub use pebbles_widgets::{
        Brightness, Colors, ControlMetrics, ControlSize, DesignLanguage, ModifierExt, SizeScale, Style,
        StyleExt, Theme, ThemeMode, WidgetState, WidgetStateProperty, WidgetStates, design,
        platform_brightness, set_design, set_text_direction, set_theme, set_theme_mode, set_themes, style,
        styled, styles, text_direction, theme, theme_mode, theme_override, toggle_theme,
    };
    #[cfg(feature = "image-view")]
    pub use pebbles_widgets::{ImageView, evict_image, image_from_bytes, image_from_path, use_image};

    // accessibility semantics (screen-reader roles/labels/state)
    pub use pebbles_widgets::{
        Semantics, SemanticsBoundary, SemanticsExt, SemanticsProps, SemanticsRole, block_semantics,
        exclude_semantics, merge_semantics, semantics,
    };

    // async builder (Flutter's StreamBuilder, over the reactive Channel)
    pub use pebbles_widgets::{StreamBuilder, stream_builder};

    // control flow (SolidJS-style For / Suspense / ErrorBoundary)
    pub use pebbles_widgets::{error_boundary, for_each, suspense};

    // shared text-selection group (drag-select spanning several selectable_text widgets)
    pub use pebbles_widgets::{SelectionGroup, selection_group};

    // the global overlay layer (dropdowns / menus / popovers) + the passive layer
    // (tooltips / hover cards) + toasts
    pub use pebbles_widgets::{
        OverlayHost, Toast, ToastId, ToastVariant, dismiss_toast, hide_overlay, hide_passive, show_overlay,
        show_passive, show_passive_flip, toast,
    };

    // the global right-click menu (the fallback when nothing claims a right-click)
    pub use pebbles_widgets::{
        block_context_menu, global_menu_on, is_global_menu_enabled, on_context_menu, reset_global_menu,
        set_global_menu, set_global_menu_enabled, set_global_menu_style, set_global_menu_width,
        show_global_menu_here,
    };

    // modal dialogs (main-window overlay) + the AlertDialog preset + Sheet/Drawer
    pub use pebbles_widgets::{
        AlertDialog, Dialog, DialogId, Sheet, SheetId, Side, alert_dialog, close_dialog, close_sheet, dialog,
        sheet,
    };

    // ready-made dialogs: a window on the desktop, in the page or a sheet elsewhere
    pub use pebbles_widgets::{
        ButtonRole, ChoiceWindow, ConfirmWindow, DialogIcon, DialogWindow, Done, MessageWindow,
        ProgressHandle, ProgressWindow, PromptWindow, ShowIn, choice_window, confirm_window, dialog_window,
        forget_remembered_answer, message_window, progress_window, prompt_window, remembered_answers,
        set_remembered_answers,
    };

    // secondary OS windows (share the runtime; talk via signals / Channel) + monitors
    pub use pebbles_widgets::{
        Blocks, MAIN_WINDOW, MonitorInfo, Placement, Window, WindowButtons, WindowId, WindowKind, answer,
        close_window, focus_window, minimize_window, monitors, set_window_maximized, set_window_position,
        set_window_resizable, set_window_title, this_window, window,
    };

    // motion & transitions (Flutter's animation widget family)
    pub use pebbles_widgets::{
        AnimatedAlign, AnimatedCrossFade, AnimatedOpacity, AnimatedPadding, AnimatedPositioned,
        AnimatedRotation, AnimatedScale, AnimatedSlide, AnimatedSwitcher, DecoratedBoxTransition,
        Dismissible, FadeTransition, PositionedTransition, RotationTransition, ScaleTransition,
        SizeTransition, SlideTransition, animated_align, animated_cross_fade, animated_opacity,
        animated_padding, animated_positioned, animated_rotation, animated_scale, animated_slide,
        animated_switcher, decorated_box_transition, dismissible, fade_transition, positioned_transition,
        rotation_transition, scale_transition, size_transition, slide_transition,
    };

    // sizes and numbers that go to a new value over time
    pub use pebbles_widgets::{
        AnimatedFractionallySizedBox, AnimatedSize, TweenAnimationBuilder, animated_fractionally_sized_box,
        animated_size, tween_animation_builder,
    };
    // a row that becomes a column when it doesn't fit; squared paper over a design
    pub use pebbles_widgets::{GridPaper, OverflowBar, grid_paper, overflow_bar};

    // drag & drop / pointer control (Flutter's Draggable / DragTarget / Ignore/AbsorbPointer
    // / ReorderableListView / InteractiveViewer)
    pub use pebbles_widgets::{
        DragTarget, Draggable, FileDropTarget, InteractiveViewer, PointerControl, ReorderableListView,
        absorb_pointer, cancel_drag, drag_in_progress, drag_pointer, drag_pointer_tracked, drag_target,
        draggable, end_drag, file_drop, file_drop_target, ignore_pointer, interactive_viewer,
        long_press_draggable, reorderable_list_view, start_drag, update_drag,
    };

    // painting & effects (siblings of clip_rrect / opacity)
    pub use pebbles_render::{BlurEdge, LayerEffect};
    pub use pebbles_widgets::{
        BackdropFilter, ClipOval, ClipPath, ColorFiltered, ImageFiltered, ShaderMask, backdrop_filter,
        clip_oval, clip_path, clip_rect, color_filtered, image_filtered, shader_mask,
    };

    // window metrics + mobile widgets (Flutter's MediaQuery / SafeArea / OrientationBuilder /
    // PopScope / SystemChrome); the `set_*` metrics are driven by the mobile shell.
    pub use pebbles_widgets::{
        Breakpoint, MediaQueryData, Orientation, OrientationBuilder, PopScope, SafeArea,
        SystemUiOverlayStyle, back_is_blocked, breakpoint, device_pixel_ratio, dispatch_back,
        drop_window_metrics, media_query, orientation_builder, pop_scope, safe_area, set_device_pixel_ratio,
        set_safe_area_padding, set_system_ui_overlay_style, set_text_scale, set_view_insets,
        system_ui_overlay_style,
    };

    // a widget that follows another one (Flutter's CompositedTransformTarget / Follower)
    pub use pebbles_render::LayerLink;
    pub use pebbles_widgets::{
        CompositedTransformFollower, CompositedTransformTarget, composited_transform_follower,
        composited_transform_target,
    };

    // layout (the long-tail Flutter layout widgets)
    pub use pebbles_widgets::{
        Baseline, CustomMultiChildLayout, CustomSingleChildLayout, Flow, FractionalTranslation,
        LayoutBuilder, LayoutTable, ListBody, Offstage, RotatedBox, SizedOverflowBox, TableColumnWidth,
        Visibility, baseline, custom_multi_child_layout, custom_single_child_layout, flow,
        fractional_translation, indexed_stack, layout_builder, layout_table, list_body, offstage,
        rotated_box, sized_overflow_box, unconstrained_box, visibility,
    };
    // laid-out-extent probe (read a subtree's measured size for a sibling)
    pub use pebbles_widgets::{ExtentProbe, extent_probe};

    // widgets: layout primitives + constructors
    pub use pebbles_widgets::{
        Align, AnimatedContainer, AnimatedGrid, AnimatedList, AspectRatio, Canvas, CanvasWidget, ClipRRect,
        ColoredBox, Column, ConstrainedBox, Container, DecoratedBox, DefaultTextStyle, EditableText,
        Expanded, FittedBox, Flexible, FractionallySizedBox, GestureDetector, GridView, IntrinsicHeight,
        IntrinsicWidth, Keyed, LimitedBox, ListView, Opacity, OverflowBox, Padding, Positioned,
        RepaintBoundary, RichText, Row, ScrollController, ScrollEvent, ScrollExt, ScrollMetrics,
        ScrollNotification, ScrollbarPolicy, ScrollbarStyle, SingleChildScrollView, SizedBox, Spinner, Stack,
        Text, TextSpan, Transform, View, Wrap, align, animated_container, animated_default_text_style,
        animated_grid, animated_list, aspect_ratio, canvas, center, clip_rrect, colored_box, column,
        constrained_box, container, default_text_style, editable, expanded, fitted_box, flexible,
        focus_scope, fractionally_sized_box, gap_h, gap_w, gesture_detector, intrinsic_height,
        intrinsic_width, keyed, limited_box, list_view, opacity, overflow_box, padding, positioned,
        repaint_boundary, row, scroll_view, sized_box, spacer, span, spinner, stack, text, text_rich,
        text_signal, transform, use_carousel_controller, use_scroll_controller, use_scroll_restoration, wrap,
    };

    // the component catalog
    pub use pebbles_widgets::components::*;

    // B3 native OS menu bar spec (attached via `App::menu`; needs the `native-menus`
    // feature to take effect — the in-window `menubar(..)` is the default form)
    pub use pebbles_widgets::{MenuBar, NativeEntry, NativeMenu, menu, menu_bar};

    // widget-impl macros (pebbles-core)
    pub use pebbles_core::{children, parent_data_widget, render_widget};

    // the #[component] authoring macro (F1). Shares the name with the `component(fn)`
    // helper above — they live in different namespaces (attribute macro vs fn).
    pub use pebbles_macros::component;

    // the app runner + B4 global hotkeys (graceful Err without the `global-hotkeys`
    // feature)
    pub use pebbles_shell::{App, HotkeyId, register_global_hotkey, unregister_global_hotkey};
}

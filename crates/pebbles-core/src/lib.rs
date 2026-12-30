//! # pebbles-core
//!
//! The runtime layer — the framework engine every widget is built on, with **no**
//! catalog of its own. It owns four things:
//!
//! * **Reactivity** — the Solid-style [`Signal`]/[`create_memo`]/[`create_effect`]/
//!   [`create_store`] primitives. State is a signal you read and write directly;
//!   reads inside a component subscribe, writes re-render only the readers.
//! * **The widget contract** — [`Widget`], the [`component`](fn@component)/[`component_props`]
//!   function-component adapter (the primary way to author UI), the [`RenderWidget`]/
//!   [`ParentDataWidget`] render layer, and the [`IntoWidget`]/[`AnyWidget`] boxing
//!   layer.
//! * **The reconciling engine** — [`Ui`], the element arena keyed by [`ElementId`]
//!   that turns a widget tree into a [`pebbles_render`] tree each frame, plus the
//!   [`focus`] system and the [`Callback`] handle.
//! * **Navigation** — the imperative [`router`] runtime (history, guards, query
//!   parameters, title and scroll restoration) that the route widgets one layer up
//!   are built on.
//!
//! The widget catalog lives one layer up in `pebbles-widgets`; the GPU/windowing
//! shell lives in `pebbles-shell`. This crate depends only on `pebbles-foundation`
//! and `pebbles-render`.

pub mod animation;
pub mod bounds;
pub mod clipboard;
pub mod component;
pub mod context;
pub mod element;
pub mod rebuild_profile;
// Input concern grouped under `input/`; re-exported to the crate root so
// `pebbles_core::focus`, `::keyboard`, `::key`, `::scroll`, `::shortcuts` are
// unchanged public paths.
mod input;
pub use input::{focus, key, keyboard, pan, scroll, shortcuts};

pub mod ipc;
/// Re-export the diagnostic log — it lives in `pebbles-foundation` (the lowest
/// crate) so every layer, including the render engine below core, can log to one
/// stream. `pebbles_core::log` stays a valid path.
pub use pebbles_foundation::log;
pub mod reactive;
// `reactive_stats` keeps its flat public path (the shell reads it as
// `pebbles_core::reactive_stats`); it now lives inside the reactive module.
pub use reactive::stats as reactive_stats;
pub mod router;
pub mod task;
pub mod widget;

pub use animation::{
    Blink, Curve, Spring, StepPos, Transition, animate_spring, animate_to, animate_to_with, animated,
    animated_spring, animated_with, clear_timeout, create_blink, create_loop, create_loop_while,
    create_timeout, has_timeout, prefers_reduced_motion, set_prefers_reduced_motion, set_timeout, transition,
};
pub use bounds::{use_bounds, use_size};
pub use component::{Component, Element, component, component_memo, component_props};
pub use context::{Callback, IntoCallback, action, action_event};
pub use element::{ElementId, Ui};
pub use focus::{FocusNode, ScopeTag, create_focus, create_focus_scope, editor_is_focused, registered_nodes};
pub use ipc::{Channel, Port, channel, ports};
pub use key::Key;
pub use keyboard::{KeyEvent, KeyEventKind, KeyEventResult, KeyInput, LogicalKey, Motion, PhysicalKey};
pub use reactive::{
    ErrorBoundaryHandle, RootDisposer, Signal, Store, clear_render_panic_handler, consume_context,
    create_cleanup, create_effect, create_memo, create_memo_with, create_root, create_root_signal,
    create_selector, create_signal, create_signal_with, create_store, create_unique_id, on, on_defer,
    on_mount, owner_id, provide_context, set_render_panic_handler, untrack,
};
pub use shortcuts::{
    Mods, Shortcut, ShortcutKey, create_shortcut, create_shortcut_if, create_shortcut_if_of,
};
#[cfg(target_family = "wasm")]
pub use task::spawn_local_future;
pub use task::{Resource, create_resource, spawn, spawn_after};
#[cfg(all(feature = "tokio", not(target_family = "wasm")))]
pub use task::{create_resource_future, spawn_future};
pub use widget::{AnyWidget, IntoChildren, IntoWidget, ParentDataWidget, RenderWidget, Widget};

// Debug-only census accessors (lifecycle soak tripwire — performance-standards.md E6c).
#[cfg(debug_assertions)]
pub use animation::{census_loops, census_timeouts};
#[cfg(debug_assertions)]
pub use focus::census_registrations;
#[cfg(debug_assertions)]
pub use reactive::{census_cleanups, census_memos, census_pending, census_signals, census_subscriptions};
#[cfg(debug_assertions)]
pub use scroll::census_handlers;

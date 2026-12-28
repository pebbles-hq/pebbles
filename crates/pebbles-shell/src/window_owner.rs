//! What a window that belongs to another one asks of the system (`pebbles_widgets::window::Window::owner`): to stay over its owner, to
//! have no entry of its own in the taskbar, to be framed as the dialog or tool window it is. winit has a call for it on Windows and macOS;
//! on Linux the shell says it itself.
//!
//! | | over its owner | not in the taskbar | dialog / tool | blocks its owner |
//! |---|---|---|---|---|
//! | Windows | owned window | yes | the frame's buttons | the owner is disabled |
//! | macOS | child window (it moves with its owner) | windows have no entry there | the frame's buttons | by Pebbles |
//! | X11 | `WM_TRANSIENT_FOR` | `_NET_WM_STATE_SKIP_TASKBAR` | `_NET_WM_WINDOW_TYPE` | `_NET_WM_STATE_MODAL`, by Pebbles |
//! | Wayland | `xdg_toplevel.set_parent` | the compositor's rule for windows with a parent | the same | by Pebbles |
//!
//! "By Pebbles": the blocked window drops the input it gets and brings the blocking one to the front (see `Runner::blocked_event`).

use pebbles_widgets::window::{Blocks, WindowKind, WindowSpec};
use winit::window::{Window, WindowAttributes, WindowButtons, WindowLevel};

/// The part that is asked for when the window is made.
pub(crate) fn attributes(
    mut attrs: WindowAttributes,
    spec: &WindowSpec,
    owner: Option<&Window>,
) -> WindowAttributes {
    let mut buttons = WindowButtons::empty();
    buttons.set(WindowButtons::MINIMIZE, spec.buttons.minimize);
    buttons.set(WindowButtons::MAXIMIZE, spec.buttons.maximize);
    buttons.set(WindowButtons::CLOSE, spec.buttons.close);
    attrs = attrs.with_enabled_buttons(buttons);
    if spec.on_top {
        attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows as _;
        use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
        if let Some(Ok(RawWindowHandle::Win32(h))) = owner.map(|o| o.window_handle().map(|h| h.as_raw())) {
            attrs = attrs.with_owner_window(h.hwnd.get());
        }
        attrs = attrs.with_skip_taskbar(!spec.in_taskbar);
    }
    #[cfg(target_os = "macos")]
    if let Some(Ok(h)) = owner.map(|o| winit::raw_window_handle::HasWindowHandle::window_handle(o)) {
        // SAFETY: the owner's handle is valid: it is an open window of this app, on this (the main) thread.
        attrs = unsafe { attrs.with_parent_window(Some(h.as_raw())) };
    }
    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ))]
    {
        use winit::platform::x11::{WindowAttributesExtX11 as _, WindowType};
        let kind = match spec.kind {
            WindowKind::Normal => None,
            WindowKind::Dialog => Some(WindowType::Dialog),
            WindowKind::Tool => Some(WindowType::Utility),
        };
        if let Some(kind) = kind {
            attrs = attrs.with_x11_window_type(vec![kind]);
        }
        // X11 window managers read who a window belongs to when it is shown: it is shown by `adopt`.
        if needs_adopting(spec) {
            attrs = attrs.with_visible(false);
        }
    }
    let _ = (owner, Blocks::Nothing, WindowKind::Normal);
    attrs
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
fn needs_adopting(spec: &WindowSpec) -> bool {
    spec.owner.is_some() || !spec.in_taskbar || spec.buttons != pebbles_widgets::window::WindowButtons::ALL
}

/// The part that is asked for once the window is there.
pub(crate) fn adopt(window: &Window, spec: &WindowSpec, owner: Option<&Window>) {
    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ))]
    if needs_adopting(spec) {
        linux::adopt(window, spec, owner);
        window.set_visible(true);
    }
    let _ = (window, spec, owner);
}

/// Let the system stop (`false`) or take up again (`true`) the input of `window`, where it can.
pub(crate) fn set_usable(window: &Window, usable: bool) {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows as _;
        window.set_enable(usable);
    }
    let _ = (window, usable);
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
mod linux {
    use pebbles_widgets::window::{Blocks, WindowButtons, WindowSpec};
    use raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle, RawWindowHandle};
    use winit::window::Window;

    pub(super) fn adopt(window: &Window, spec: &WindowSpec, owner: Option<&Window>) {
        let id = |w: &Window| match w.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => u32::try_from(h.window).ok(),
            Ok(RawWindowHandle::Xcb(h)) => Some(h.window.get()),
            _ => None,
        };
        if let Some(window) = id(window) {
            let done = x11(window, owner.and_then(id), spec);
            if let Err(e) = done {
                pebbles_core::log::warn(
                    pebbles_core::log::Cat::General,
                    format!("the window manager was not told whose window {window} is: {e}"),
                );
            }
        } else if let Some(owner) = owner {
            wayland(window, owner);
        }
    }

    /// Before the window is shown: whose it is, and its first state.
    fn x11(window: u32, owner: Option<u32>, spec: &WindowSpec) -> Result<(), Box<dyn std::error::Error>> {
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
        use x11rb::wrapper::ConnectionExt as _;
        // A connection of its own: properties belong to the server, whoever sets them.
        let (conn, _) = x11rb::connect(None)?;
        if let Some(owner) = owner {
            conn.change_property32(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_TRANSIENT_FOR,
                AtomEnum::WINDOW,
                &[owner],
            )?;
        }
        let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> {
            Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
        };
        let mut states = Vec::new();
        if spec.blocks != Blocks::Nothing {
            states.push(atom("_NET_WM_STATE_MODAL")?);
        }
        if !spec.in_taskbar {
            states.push(atom("_NET_WM_STATE_SKIP_TASKBAR")?);
            states.push(atom("_NET_WM_STATE_SKIP_PAGER")?);
        }
        if !states.is_empty() {
            let state = atom("_NET_WM_STATE")?;
            // To what is there already (always on top, maximized).
            conn.change_property32(PropMode::APPEND, window, state, AtomEnum::ATOM, &states)?;
        }
        // The frame's buttons: Motif's hints, which window managers still go by (winit has no other way for them on X11).
        if spec.decorations && spec.buttons != WindowButtons::ALL {
            const RESIZE: u32 = 1 << 1;
            const MOVE: u32 = 1 << 2;
            const MINIMIZE: u32 = 1 << 3;
            const MAXIMIZE: u32 = 1 << 4;
            const CLOSE: u32 = 1 << 5;
            // The frame, its handles, title and menu; then the buttons.
            const FRAME: u32 = (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4);
            let b = spec.buttons;
            let on = |yes: bool, bit: u32| if yes { bit } else { 0 };
            let functions = MOVE
                | on(spec.resizable, RESIZE)
                | on(b.minimize, MINIMIZE)
                | on(b.maximize, MAXIMIZE)
                | on(b.close, CLOSE);
            let shown = FRAME | on(b.minimize, 1 << 5) | on(b.maximize, 1 << 6);
            let hints = atom("_MOTIF_WM_HINTS")?;
            // Which fields count (functions and decorations), then functions, decorations, input mode, status.
            conn.change_property32(PropMode::REPLACE, window, hints, hints, &[0b11, functions, shown, 0, 0])?;
        }
        // The server has it before the window is shown over winit's own connection.
        conn.sync()?;
        Ok(())
    }

    fn wayland(window: &Window, owner: &Window) {
        use wayland_backend::client::{Backend, ObjectId};
        use wayland_client::{Connection, Proxy as _};
        use wayland_protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;
        use winit::platform::wayland::WindowExtWayland as _;
        let Ok(RawDisplayHandle::Wayland(display)) = window.display_handle().map(|d| d.as_raw()) else {
            return;
        };
        let (Some(own), Some(parent)) = (window.xdg_toplevel(), owner.xdg_toplevel()) else { return };
        // SAFETY: winit's display outlives both windows, and this backend doesn't close it (it is foreign).
        let conn = Connection::from_backend(unsafe {
            Backend::from_foreign_display(display.display.as_ptr().cast())
        });
        let toplevel = |ptr: std::ptr::NonNull<std::ffi::c_void>| {
            // SAFETY: `xdg_toplevel()` gives the live proxy of an open window, of this interface.
            let id = unsafe { ObjectId::from_ptr(XdgToplevel::interface(), ptr.as_ptr().cast()) }.ok()?;
            XdgToplevel::from_id(&conn, id).ok()
        };
        if let (Some(own), Some(parent)) = (toplevel(own), toplevel(parent)) {
            own.set_parent(Some(&parent));
            let _ = conn.flush();
        }
    }
}

//! Secondary OS windows (F5): open/close/command pumping, per-window event
//! handling, all sharing the GPU context and the reactive runtime with the main
//! window.

use super::lifecycle::Lifecycle;
#[allow(clippy::wildcard_imports)]
use super::*;

thread_local! {
    /// Last router title pushed to the OS window, so the per-frame poll only calls
    /// `set_title` on an actual change.
    static TITLE_APPLIED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

impl Runner {
    /// Create/close secondary windows requested by app code this turn.
    pub(super) fn pump_windows(&mut self, event_loop: &ActiveEventLoop) {
        // (web) The first ones wait until there is a GPU to draw them with.
        if cfg!(target_family = "wasm") && self.sink.is_none() {
            return;
        }
        for spec in pebbles_widgets::window::take_open_requests() {
            self.open_window(event_loop, spec);
        }
        for id in pebbles_widgets::window::take_close_requests() {
            if id == pebbles_widgets::window::MAIN_WINDOW {
                // `confirm_exit()`: a programmatic exit, past the exit handler.
                event_loop.exit();
                continue;
            }
            if let Some(wid) = self.window_by_id.get(&id).copied() {
                self.close_secondary(wid);
            } else {
                // Never brought up (or already gone): still report it closed.
                pebbles_widgets::window::window_closed(id);
            }
        }
        // Runtime window changes (set_title / maximize / minimize / move / …).
        let mut handed_off = false;
        for cmd in pebbles_widgets::window::take_window_commands() {
            use pebbles_widgets::window::WindowCommand::*;
            let main = self.active.as_ref().map(|a| &a.window);
            // MAIN_WINDOW (0) addresses the app's main window; other ids the secondaries.
            let target = |id| {
                if id == pebbles_widgets::window::MAIN_WINDOW {
                    main
                } else {
                    self.window_by_id.get(&id).and_then(|wid| self.windows.get(wid)).map(|w| &w.window)
                }
            };
            let is_main = |id| id == pebbles_widgets::window::MAIN_WINDOW;
            match cmd {
                SetTitle(id, t) => {
                    if let Some(w) = target(id) {
                        #[cfg(target_family = "wasm")]
                        crate::web_window::set_title(w, &t);
                        w.set_title(&t);
                    }
                }
                SetResizable(id, r) => {
                    if let Some(w) = target(id) {
                        w.set_resizable(r);
                    }
                }
                SetMaximized(id, m) => {
                    if let Some(w) = target(id) {
                        w.set_maximized(m);
                    }
                }
                ToggleMaximized(id) => {
                    if let Some(w) = target(id) {
                        w.set_maximized(!w.is_maximized());
                    }
                }
                Minimize(id) => {
                    if let Some(w) = target(id) {
                        w.set_minimized(true);
                    }
                }
                SetPosition(id, x, y) => {
                    if let Some(w) = target(id) {
                        #[cfg(target_family = "wasm")]
                        if crate::web_window::set_position(w, x, y) {
                            continue;
                        }
                        w.set_outer_position(winit::dpi::LogicalPosition::new(x, y));
                    }
                }
                SetSize(id, width, height) => {
                    if let Some(w) = target(id) {
                        #[cfg(target_family = "wasm")]
                        if crate::web_window::set_size(w, (width, height)) {
                            continue;
                        }
                        let _ = w.request_inner_size(LogicalSize::new(width, height));
                    }
                }
                Focus(id) => {
                    if let Some(w) = target(id) {
                        bring_forward(w);
                    }
                }
                SetFullscreen(id, on) => {
                    if let Some(win) = target(id) {
                        win.set_fullscreen(on.then(|| winit::window::Fullscreen::Borderless(None)));
                    }
                }
                SetOnTop(id, on) => {
                    if let Some(w) = target(id) {
                        let level = winit::window::WindowLevel::AlwaysOnTop;
                        w.set_window_level(if on { level } else { winit::window::WindowLevel::Normal });
                    }
                }
                RequestAttention(id) => {
                    if let Some(w) = target(id) {
                        w.request_user_attention(Some(winit::window::UserAttentionType::Informational));
                    }
                }
                SetDecorations(id, on) => {
                    if let Some(w) = target(id) {
                        w.set_decorations(on);
                    }
                }
                DragMove(id) => {
                    if let Some(w) = target(id) {
                        let _ = w.drag_window();
                        handed_off |= is_main(id);
                    }
                }
                DragResize(id, edge) => {
                    if let Some(w) = target(id) {
                        let _ = w.drag_resize_window(resize_direction(edge));
                        handed_off |= is_main(id);
                    }
                }
                ShowWindowMenu(id, x, y) => {
                    if let Some(w) = target(id) {
                        w.show_window_menu(winit::dpi::LogicalPosition::new(x, y));
                    }
                }
                StartFileDrag(id, paths) => {
                    #[cfg(any(
                        target_os = "linux",
                        target_os = "freebsd",
                        target_os = "openbsd",
                        target_os = "netbsd",
                        target_os = "dragonfly"
                    ))]
                    if let Some(w) = target(id)
                        && crate::os_drag::start(w, paths)
                    {
                        // The system drag owns the pointer now; its release won't reach us.
                        handed_off = true;
                    }
                    #[cfg(not(any(
                        target_os = "linux",
                        target_os = "freebsd",
                        target_os = "openbsd",
                        target_os = "netbsd",
                        target_os = "dragonfly"
                    )))]
                    let _ = (id, paths);
                }
            }
        }
        // The window manager now owns the press (move/resize grab) and usually swallows
        // the release: forget the press so the next one starts clean.
        if handed_off {
            self.forget_press();
        }

        // Apply the router's per-route title (`router::set_title`) to the MAIN window
        // (`self.active`) — the previous lookup searched `self.windows`, the *secondary*
        // map, which never holds the main window, so the title never applied. Poll-and-diff
        // so we only touch it on a real change. On desktop winit sets the OS title; on web
        // winit's `set_title` writes the canvas `alt`, not the tab title, so we set
        // `document.title` directly instead.
        let title = pebbles_core::router::title();
        let changed = TITLE_APPLIED.with(|last| {
            let mut last = last.borrow_mut();
            if *last != title {
                *last = title.clone();
                true
            } else {
                false
            }
        });
        if changed && let Some(t) = &title {
            #[cfg(not(target_family = "wasm"))]
            if let Some(active) = self.active.as_ref() {
                active.window.set_title(t);
            }
            #[cfg(target_family = "wasm")]
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                doc.set_title(t);
            }
        }
    }

    /// Bring a secondary window up. On the web it is a window of the browser, or a panel in the page (`web_window.rs`).
    pub(super) fn open_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        spec: pebbles_widgets::window::WindowSpec,
    ) {
        let owner = spec.owner.and_then(|o| self.window_of(o)).cloned();
        // Its tree comes first: a window that fits its content asks it how large to be. A fresh Ui is a fresh window_id in the shared
        // runtime; its root is wrapped in an OverlayHost, so it has its own popover/menu/dialog layer (those signals are per window).
        let mut ui = Ui::new();
        ui.make_current(); // so lazily-created per-window overlay signals key to this window
        pebbles_widgets::window::set_window_ui(spec.id, ui.window_id());
        // The first build sees the metrics of the screen it most likely opens on, and its size.
        let near = owner.as_ref().or(self.active.as_ref().map(|a| &a.window));
        pebbles_widgets::overlay::set_window_size(f64::from(spec.width), f64::from(spec.height));
        if let Some(near) = near {
            pebbles_widgets::set_device_pixel_ratio(near.scale_factor());
        }
        ui.mount_root(spec.mount_root());
        let mut size = (spec.width, spec.height);
        if spec.fit_content {
            ui.rebuild_if_dirty();
            ui.layout(&mut self.text, pebbles_foundation::Size::new(f64::from(size.0), f64::from(size.1)));
            size = pebbles_widgets::window::take_content_size(spec.id).unwrap_or(size);
            if let Some(least) = spec.min_size {
                size = (size.0.max(least.0), size.1.max(least.1));
            }
        }
        #[cfg(target_family = "wasm")]
        let host = {
            // Where the page is on the screen, for a place beside or over it.
            if let Some(b) = near.and_then(|w| crate::web_window::bounds(w)) {
                pebbles_widgets::window::set_window_bounds(spec.owner.unwrap_or_default(), b);
            }
            let Some(host) = crate::web_window::open(&spec, size, spec.place(size)) else {
                open_failed(&spec, &mut ui);
                return;
            };
            host
        };
        #[cfg(target_family = "wasm")]
        let attrs = {
            use winit::platform::web::WindowAttributesExtWebSys as _;
            WindowAttributes::default().with_title(spec.title.clone()).with_canvas(Some(host.canvas()))
        };
        #[cfg(not(target_family = "wasm"))]
        let attrs = self.window_attributes(&spec, size, owner.as_deref());
        // A secondary window failing must NOT take down the app (the main window is fine) —
        // log and skip opening it, unlike the fatal main-window path.
        let window = match event_loop.create_window(attrs) {
            Ok(w) => {
                #[cfg(any(
                    target_os = "linux",
                    target_os = "freebsd",
                    target_os = "openbsd",
                    target_os = "netbsd",
                    target_os = "dragonfly"
                ))]
                crate::os_drag::window_created(&w);
                Arc::new(w)
            }
            Err(e) => {
                pebbles_core::log::warn(
                    pebbles_core::log::Cat::General,
                    format!("could not open a secondary window: {e}"),
                );
                open_failed(&spec, &mut ui);
                return;
            }
        };
        #[cfg(not(target_family = "wasm"))]
        crate::window_owner::adopt(&window, &spec, owner.as_deref());
        #[cfg(target_family = "wasm")]
        if let Some(proxy) = &self.proxy {
            host.attach(&window, spec.id, proxy);
        }
        window.set_ime_allowed(true); // enable IME composition on secondary windows too
        let physical = metrics(&window).1;
        // 08 §17.5: the surface is created here (the UI thread) and adopted by the sink.
        let Some(sink) = self.sink.as_mut() else {
            open_failed(&spec, &mut ui);
            return;
        };
        let size = (physical.width.max(1), physical.height.max(1));
        let added = sink
            .instance()
            .create_surface(Arc::clone(&window))
            .map_err(|e| e.to_string())
            .and_then(|surface| sink.add_window(window.id(), surface, size));
        if let Err(e) = added {
            pebbles_core::log::warn(
                pebbles_core::log::Cat::General,
                format!("could not create a GPU surface for a secondary window: {e}"),
            );
            open_failed(&spec, &mut ui);
            return;
        }
        // This window's real metrics.
        ui.make_current();
        let (scale, phys) = metrics(&window);
        if let Some(l) = lifecycle::logical_size((phys.width, phys.height), scale) {
            pebbles_widgets::overlay::set_window_size(l.width, l.height);
            pebbles_widgets::set_device_pixel_ratio(scale);
        }
        let wid = window.id();
        publish_bounds(spec.id, &window);
        publish_state(spec.id, &window);
        redraw::request(&window);
        self.window_by_id.insert(spec.id, wid);
        self.windows.insert(
            wid,
            WindowRuntime {
                id: spec.id,
                window,
                pacer: Pacer::default(),
                frame_id: 0,
                resize_sync: ResizeSync::default(),
                ui,
                background: spec.background,
                cursor: Offset::ZERO,
                armed_tap: None,
                pan: pebbles_core::pan::PanGesture::default(),
                current_cursor: Cursor::Default,
                on_close: spec.on_close,
                occlusion: frame::Occlusion::default(),
                buttons: 0,
                move_target: None,
                click_count: 0,
                last_click: None,
                last_tap_target: None,
                secondary_down_handled: false,
                last_frame_t: None,
            },
        );
        self.sync_blocked();
    }

    #[cfg(not(target_family = "wasm"))]
    fn window_attributes(
        &self,
        spec: &pebbles_widgets::window::WindowSpec,
        size: (u32, u32),
        owner: Option<&Window>,
    ) -> WindowAttributes {
        let mut attrs = WindowAttributes::default()
            .with_title(spec.title.clone())
            .with_inner_size(LogicalSize::new(size.0, size.1))
            .with_resizable(spec.resizable)
            .with_maximized(spec.maximized)
            .with_decorations(spec.decorations);
        if let Some((w, h)) = spec.min_size {
            attrs = attrs.with_min_inner_size(LogicalSize::new(w, h));
        }
        if let Some((w, h)) = spec.max_size {
            attrs = attrs.with_max_inner_size(LogicalSize::new(w, h));
        }
        if let Some((x, y)) = spec.place(size) {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(x, y));
        }
        if let Some(icon) = &spec.icon
            && let Ok(i) = winit::window::Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height)
        {
            attrs = attrs.with_window_icon(Some(i));
        }
        attrs = with_app_id(attrs, self.app_id.as_deref());
        crate::window_owner::attributes(attrs, spec, owner)
    }

    /// (web) What `web_window` reports about one of its windows.
    #[cfg(target_family = "wasm")]
    pub(super) fn web_window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        wid: WindowId,
        event: crate::web_window::WebWindowEvent,
    ) {
        use crate::web_window::WebWindowEvent as E;
        if let Some(w) = self.windows.get(&wid) {
            publish_bounds(w.id, &w.window);
        }
        match event {
            E::Frame => self.secondary_event(wid, WindowEvent::RedrawRequested),
            E::Resized => {
                let size = self.windows.get(&wid).map(|w| metrics(&w.window).1);
                if let Some(size) = size {
                    self.secondary_event(wid, WindowEvent::Resized(size));
                }
            }
            E::Shown(shown) => {
                if let Some(w) = self.windows.get_mut(&wid) {
                    w.ui.make_current();
                    secondary_lifecycle(w, Lifecycle::Occluded(!shown));
                }
            }
            E::Closed => self.close_secondary(wid),
        }
        self.pump_windows(event_loop);
    }

    /// The open window with this id, the main one included.
    pub(super) fn window_of(&self, id: u64) -> Option<&Arc<Window>> {
        if id == pebbles_widgets::window::MAIN_WINDOW {
            self.active.as_ref().map(|a| &a.window)
        } else {
            self.window_by_id.get(&id).and_then(|wid| self.windows.get(wid)).map(|w| &w.window)
        }
    }

    /// Tell the system which windows can be used, after one that blocks others opened or closed.
    fn sync_blocked(&self) {
        // The page in a browser has no system window to switch off: `blocked_event` does it alone.
        #[cfg(not(target_family = "wasm"))]
        let main = self.active.as_ref().map(|a| (pebbles_widgets::window::MAIN_WINDOW, &a.window));
        #[cfg(not(target_family = "wasm"))]
        for (id, w) in main.into_iter().chain(self.windows.values().map(|w| (w.id, &w.window))) {
            crate::window_owner::set_usable(w, pebbles_widgets::window::blocked_by(id).is_none());
        }
    }

    /// Whether `event` is input for the window `id` while another window blocks it: then it goes no further, and a press or an attempt to
    /// close it brings the blocking window to the front.
    pub(super) fn blocked_event(&self, id: u64, event: &WindowEvent) -> bool {
        let pressed = match event {
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::Touch(t) => t.phase == winit::event::TouchPhase::Started,
            WindowEvent::CloseRequested => true,
            WindowEvent::KeyboardInput { .. }
            | WindowEvent::Ime(_)
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::PinchGesture { .. }
            | WindowEvent::PanGesture { .. }
            | WindowEvent::HoveredFile(_)
            | WindowEvent::DroppedFile(_) => false,
            _ => return false,
        };
        let Some(by) = pebbles_widgets::window::blocked_by(id) else { return false };
        if pressed && let Some(w) = self.window_of(by) {
            bring_forward(w);
            w.request_user_attention(Some(winit::window::UserAttentionType::Informational));
        }
        true
    }

    /// Handle a window event addressed to a secondary window.
    pub(super) fn secondary_event(&mut self, window_id: WindowId, event: WindowEvent) {
        if self.windows.get(&window_id).is_some_and(|w| self.blocked_event(w.id, &event)) {
            return;
        }
        if matches!(event, WindowEvent::CloseRequested)
            && let Some(id) = self.windows.get(&window_id).map(|w| w.id)
            && pebbles_widgets::window::close_requested(id)
        {
            self.close_secondary(window_id);
            return;
        }
        // (web) winit looks at the main page for this; `web_window` knows it.
        #[cfg(target_family = "wasm")]
        if matches!(event, WindowEvent::Occluded(_)) && crate::web_window::is(window_id) {
            return;
        }
        let Some(mut w) = self.windows.remove(&window_id) else { return };
        // Route window-scoped globals (overlay/dialog signals) to THIS window while we
        // handle its input — event handlers don't otherwise set the current window.
        w.ui.make_current();
        if input::uses_window(&event) {
            pebbles_core::focus::window_used(w.ui.window_id());
        }
        if input::is_user_input(&event) {
            w.pacer.note_input();
        }
        if let Some(repaint) = file_drop_event(&event, w.cursor) {
            if repaint {
                redraw::request(&w.window);
            }
            self.windows.insert(window_id, w);
            return;
        }
        match event {
            // Vetoed / deferred by the window's `on_close_requested` handler.
            WindowEvent::CloseRequested => redraw::request(&w.window),
            // P12: the main window's size / scale / occlusion / focus rules, for this window.
            WindowEvent::Resized(size) => {
                secondary_lifecycle(&mut w, Lifecycle::Resized(size.width, size.height));
                publish_bounds(w.id, &w.window);
                publish_state(w.id, &w.window);
            }
            WindowEvent::Moved(_) => publish_bounds(w.id, &w.window),
            // The OS light/dark setting changed (ThemeMode::System follows it).
            WindowEvent::ThemeChanged(t) => {
                pebbles_widgets::theme::set_platform_brightness(platform_brightness(Some(t)));
                redraw::request(&w.window);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                secondary_lifecycle(&mut w, Lifecycle::ScaleFactorChanged)
            }
            WindowEvent::Occluded(occluded) => secondary_lifecycle(&mut w, Lifecycle::Occluded(occluded)),
            WindowEvent::Focused(focused) => {
                secondary_lifecycle(&mut w, Lifecycle::Focused(focused));
                publish_state(w.id, &w.window);
            }
            WindowEvent::CursorLeft { .. } if w.buttons == 0 => {
                if w.ui.dispatch_hover(input::NOWHERE) {
                    redraw::request(&w.window);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = w.window.scale_factor();
                let prev = w.cursor;
                w.cursor = Offset::new(position.x / scale, position.y / scale);
                if pebbles_widgets::file_drop::move_to(w.cursor) {
                    redraw::request(&w.window);
                }
                // A scrollbar drag captures the pointer (as on the main window).
                if w.ui.scrollbar_dragging() {
                    if w.ui.update_scrollbar_drag(w.cursor) {
                        redraw::request(&w.window);
                    }
                    self.windows.insert(window_id, w);
                    return;
                }
                if let Some(t) = w.move_target
                    && w.ui.dispatch_pointer_move(t, w.cursor, prev, w.buttons)
                {
                    redraw::request(&w.window);
                }
                if w.ui.dispatch_hover(w.cursor) {
                    redraw::request(&w.window);
                }
                let content = w.ui.content_drag_active();
                let cursor = w.cursor;
                let step = w.pan.moved(&mut w.ui, cursor);
                let mut moved = step.handled;
                // Past the slop the press is a drag: the release must not click.
                if step.crossed_slop
                    && let Some(a) = w.armed_tap.take()
                {
                    moved |= w.ui.dispatch_tap_cancel(a);
                }
                if content {
                    moved |= w.ui.update_content_drag(cursor);
                }
                if moved {
                    redraw::request(&w.window);
                }
                sync_window_cursor(&mut w);
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                let signal = scroll_signal(delta, w.window.scale_factor(), w.cursor);
                log_wheel(&delta, phase, w.window.scale_factor(), &signal);
                // Pointer signal first; then C6: secondary windows follow the popover
                // on wheel (was main-only).
                if w.ui.dispatch_pointer_signal(w.cursor, signal)
                    || wheel_with_overlay(&mut w.ui, w.cursor, signal.delta)
                {
                    redraw::request(&w.window);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if secondary_pointer(&mut w, button, state) {
                    redraw::request(&w.window);
                }
                if state == ElementState::Released {
                    sync_window_cursor(&mut w);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.shift_down = modifiers.state().shift_key();
                self.ctrl_down = modifiers.state().control_key();
                self.alt_down = modifiers.state().alt_key();
                self.meta_down = modifiers.state().super_key();
                pebbles_core::keyboard::set_modifiers(
                    self.shift_down,
                    self.ctrl_down,
                    self.alt_down,
                    self.meta_down,
                );
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let mods = pebbles_core::Mods {
                    shift: self.shift_down,
                    ctrl: self.ctrl_down,
                    alt: self.alt_down,
                    meta: self.meta_down,
                };
                let raw = to_key_event(&event, mods);
                if event.state == ElementState::Released {
                    // Releases reach only the focused widget's raw handler.
                    if w.ui.dispatch_key_event(&raw) == pebbles_core::KeyEventResult::Handled {
                        redraw::request(&w.window);
                    }
                } else if event.state == ElementState::Pressed
                    && route_key_press(&mut w.ui, &event, mods, w.cursor).is_some()
                {
                    redraw::request(&w.window);
                }
            }
            WindowEvent::Ime(ime) => {
                let handled = match ime {
                    Ime::Preedit(text, _cursor) => w.ui.dispatch_key(KeyInput::Preedit(text)),
                    Ime::Commit(text) => w.ui.dispatch_key(KeyInput::Insert(text)),
                    Ime::Enabled | Ime::Disabled => false,
                };
                if handled {
                    redraw::request(&w.window);
                }
            }
            WindowEvent::RedrawRequested => self.render_window(&mut w),
            _ => {}
        }
        self.windows.insert(window_id, w);
    }

    /// Close secondary window `wid` now (programmatic close / app exit): its `on_close`
    /// runs, its tree leaves the shared runtime, its per-window state is dropped.
    fn close_secondary(&mut self, wid: WindowId) {
        // What belongs to it goes first (Windows would destroy it without asking anyone).
        let owned = self.windows.get(&wid).map(|w| pebbles_widgets::window::owned_windows(w.id));
        for id in owned.unwrap_or_default() {
            match self.window_by_id.get(&id).copied() {
                Some(wid) => self.close_secondary(wid),
                None => pebbles_widgets::window::window_closed(id),
            }
        }
        let Some(mut w) = self.windows.remove(&wid) else { return };
        self.window_by_id.remove(&w.id);
        let owner = pebbles_widgets::window::window_owner(w.id);
        let blocked = pebbles_widgets::window::blocked_by(owner.unwrap_or_default()) == Some(w.id);
        teardown(&mut w);
        // The owner can be used again before the window is gone, or the system would bring another app to the front.
        self.sync_blocked();
        self.release_window(w.window);
        if blocked && let Some(owner) = owner.and_then(|o| self.window_of(o)) {
            bring_forward(owner);
        }
    }

    /// Close every secondary window (the app is exiting).
    pub(super) fn close_all_secondaries(&mut self) {
        let ids: Vec<WindowId> = self.windows.keys().copied().collect();
        for wid in ids {
            self.close_secondary(wid);
        }
    }

    /// 08 §17.5 close: the surface (it holds a window clone) goes before the window (T2). If the
    /// render thread does not acknowledge in time, the window is kept until shutdown.
    fn release_window(&mut self, window: Arc<Window>) {
        redraw::forget(window.id());
        let released = self.sink.as_mut().is_none_or(|sink| sink.remove_window(window.id()));
        #[cfg(target_family = "wasm")]
        {
            crate::web_window::close(window.id());
            // The click that closed it may still be in one of its listeners.
            let window = Arc::clone(&window);
            wasm_bindgen_futures::spawn_local(async move { drop(window) });
        }
        if !released {
            self.retired_windows.push(window);
        }
    }
}

/// [`Runner::sync_cursor`] for a secondary window.
/// A lifecycle event on a secondary window (the caller made its `Ui` current).
fn secondary_lifecycle(w: &mut WindowRuntime, event: Lifecycle) {
    let fx = lifecycle::apply(&mut w.occlusion, &mut w.resize_sync, w.frame_id, event);
    if fx.hide_overlay {
        pebbles_widgets::overlay::hide_overlay();
    }
    if fx.redraw {
        redraw::request(&w.window);
    }
}

fn sync_window_cursor(w: &mut WindowRuntime) {
    let captured = w.pan.active_target().is_some() || w.ui.content_drag_active();
    if let Some(want) = cursor_update(w.current_cursor, w.ui.cursor_at(w.cursor), captured) {
        w.current_cursor = want;
        w.window.set_cursor(to_winit_cursor(want));
    }
}

/// Our resize edge as winit's direction.
fn resize_direction(edge: pebbles_widgets::window::ResizeEdge) -> winit::window::ResizeDirection {
    use pebbles_widgets::window::ResizeEdge as E;
    use winit::window::ResizeDirection as D;
    match edge {
        E::North => D::North,
        E::South => D::South,
        E::East => D::East,
        E::West => D::West,
        E::NorthEast => D::NorthEast,
        E::NorthWest => D::NorthWest,
        E::SouthEast => D::SouthEast,
        E::SouthWest => D::SouthWest,
    }
}

/// Everything a closing secondary window releases, in order: `on_close` (bounds are still
/// readable there), the tree's disposal (cleanups stop its loops/timers; window ids are
/// never reused, so skipping this leaks the tree and keeps every window redrawing), the
/// per-window overlay/dialog/sheet/toast state, then the open flag / bounds / handler.
fn teardown(w: &mut WindowRuntime) {
    w.ui.make_current();
    if let Some(f) = w.on_close.take() {
        f();
    }
    w.ui.dispose();
    pebbles_widgets::window::drop_window_state(w.ui.window_id());
    pebbles_widgets::window::window_closed(w.id);
}

/// A window that never came up still "closes", so app state waiting on it resets.
fn open_failed(spec: &pebbles_widgets::window::WindowSpec, ui: &mut Ui) {
    ui.make_current();
    if let Some(f) = &spec.on_close {
        f();
    }
    ui.dispose();
    pebbles_widgets::window::drop_window_state(ui.window_id());
    pebbles_widgets::window::window_closed(spec.id);
}

/// Publish a window's position + inner size (logical px) for apps to save.
#[cfg(not(target_family = "wasm"))]
fn publish_bounds(id: u64, window: &Window) {
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(scale);
    let pos = window.outer_position().map(|p| p.to_logical::<f64>(scale)).unwrap_or_default();
    if size.width < 1.0 || size.height < 1.0 {
        return; // minimised: keep the last real size
    }
    pebbles_widgets::window::set_window_bounds(
        id,
        pebbles_widgets::window::WindowBounds {
            x: pos.x.round() as i32,
            y: pos.y.round() as i32,
            width: size.width.round() as u32,
            height: size.height.round() as u32,
        },
    );
}
#[cfg(target_family = "wasm")]
fn publish_bounds(id: u64, window: &Window) {
    if let Some(b) = crate::web_window::bounds(window) {
        pebbles_widgets::window::set_window_bounds(id, b);
    }
}

/// The pixel ratio of `window` and its size in pixels.
pub(super) fn metrics(window: &Window) -> (f64, winit::dpi::PhysicalSize<u32>) {
    #[cfg(target_family = "wasm")]
    if let Some(known) = crate::web_window::metrics(window) {
        return known;
    }
    (window.scale_factor(), window.inner_size())
}

/// To the front, with the keyboard.
fn bring_forward(window: &Window) {
    #[cfg(target_family = "wasm")]
    crate::web_window::focus(window);
    #[cfg(not(target_family = "wasm"))]
    window.focus_window();
}

/// Publish a secondary window's maximised / full-screen / minimised / focused state
/// (`window::window_state(id)`), as the main window does — app-drawn title bars read it.
fn publish_state(id: u64, w: &Window) {
    pebbles_widgets::window::set_window_state(
        id,
        pebbles_widgets::window::WindowState {
            maximized: w.is_maximized(),
            fullscreen: w.fullscreen().is_some(),
            minimized: w.is_minimized().unwrap_or(false),
            focused: w.has_focus(),
        },
    );
}

/// A mouse button on a secondary window, with the main window's semantics: raw button
/// listeners for every button, scrollbar grabs, pan / content drag, tap / double /
/// triple tap, secondary (context-menu) and tertiary taps.
fn secondary_pointer(w: &mut WindowRuntime, button: MouseButton, state: ElementState) -> bool {
    let cursor = w.cursor;
    let pressed = state == ElementState::Pressed;
    if button == MouseButton::Left && pressed && !w.ui.over_scrollbar(cursor) {
        pebbles_core::focus::set_focus(None);
    }
    // Any press dismisses a tooltip / hover card (as in the main window).
    if pressed && pebbles_widgets::overlay::passive_is_open() {
        pebbles_widgets::hide_passive();
    }
    let raw = pointer_button(button).is_some_and(|b| {
        let bit = pebbles_render::PointerEvent::bit(b);
        if pressed {
            if w.buttons == 0 {
                w.move_target = w.ui.pointer_move_target_at(cursor);
            }
            w.buttons |= bit;
            w.ui.dispatch_button_down(cursor, b, w.buttons)
        } else {
            w.buttons &= !bit;
            if w.buttons == 0 {
                w.move_target = None;
            }
            w.ui.dispatch_button_up(cursor, b, w.buttons)
        }
    });
    let gesture = match (button, state) {
        (MouseButton::Left, ElementState::Pressed) if w.ui.begin_scrollbar_drag(cursor) => true,
        (MouseButton::Left, ElementState::Pressed) => {
            w.armed_tap = w.ui.tap_target_at(cursor);
            let claimed = w.ui.begin_content_drag(cursor);
            let target = if claimed { None } else { w.ui.pan_target_at(cursor) };
            w.pan.press(target, cursor, pebbles_core::pan::MOUSE_PAN_SLOP);
            w.ui.dispatch_pointer_down(cursor) || claimed
        }
        (MouseButton::Left, ElementState::Released) => {
            w.ui.end_scrollbar_drag();
            let drag_ended = w.ui.end_content_drag(cursor);
            w.pan.release(&mut w.ui, cursor);
            let up = w.ui.dispatch_pointer_up(cursor);
            let up_target = w.ui.tap_target_at(cursor);
            let armed = w.armed_tap.take();
            let tapped = if up_target.is_some() && up_target == armed {
                let now = Instant::now();
                let within = w.last_tap_target == up_target
                    && w.last_click.is_some_and(|t| now.duration_since(t) <= DOUBLE_CLICK);
                w.click_count = if within { (w.click_count % 3) + 1 } else { 1 };
                w.last_click = Some(now);
                w.last_tap_target = up_target;
                let multi = match w.click_count {
                    3 => w.ui.dispatch_triple_tap(cursor),
                    2 => w.ui.dispatch_double_tap(cursor),
                    _ => false,
                };
                multi || w.ui.dispatch_tap(cursor)
            } else if let Some(a) = armed {
                w.ui.dispatch_tap_cancel(a)
            } else {
                false
            };
            up || tapped || drag_ended
        }
        (MouseButton::Right, ElementState::Pressed) => {
            w.secondary_down_handled = w.ui.dispatch_secondary_tap_down(cursor);
            w.secondary_down_handled
        }
        (MouseButton::Right, ElementState::Released) => {
            let up = w.ui.dispatch_secondary_tap_up(cursor);
            let tap = w.ui.dispatch_secondary_tap(cursor);
            up || tap
        }
        (MouseButton::Middle, ElementState::Pressed) => w.ui.dispatch_tertiary_down(cursor),
        (MouseButton::Middle, ElementState::Released) => w.ui.dispatch_tertiary_up(cursor),
        _ => false,
    };
    gesture || raw
}

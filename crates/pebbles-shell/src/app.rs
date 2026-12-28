//! The desktop app runner: the public [`App`] builder. The winit
//! [`ApplicationHandler`](winit::application::ApplicationHandler) engine that
//! drives it lives in the private [`runner`] child module.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Color, TextDirection};
use pebbles_widgets::MenuBar;
use winit::event_loop::EventLoop;

pub(crate) mod runner;

use runner::{PebblesUserEvent, Runner};

/// Query the platform's "reduce motion" accessibility preference at startup.
///
/// - **Any platform**: the `PEBBLES_REDUCED_MOTION` env var (`1`/`true`/`yes`/`on`) forces
///   it — handy for tests, kiosks, and headless captures.
/// - **Web**: the real `(prefers-reduced-motion: reduce)` media query.
/// - **Linux (GNOME)**: `org.gnome.desktop.interface enable-animations = false`.
/// - **macOS / Windows**: **not detected natively — always `false` unless the env var is set.**
///   The OS values live behind FFI that needs a platform crate this shell does not depend on:
///   macOS `NSWorkspace.accessibilityDisplayShouldReduceMotion` (objc2/AppKit) and Windows
///   `SystemParametersInfo(SPI_GETCLIENTAREAANIMATION)` (windows-sys). We deliberately avoid
///   pulling either heavy dep in just for a startup boolean; apps that need it on those two
///   platforms should set `PEBBLES_REDUCED_MOTION`. Wiring the native queries is a follow-up.
fn detect_reduced_motion() -> bool {
    // Cache the result: the Linux path forks a `gsettings` subprocess, so a repeat call
    // (a second window, a re-run) is free rather than paying the fork/dbus round-trip
    // again. The preference is read once at startup and treated as stable for the run.
    use std::sync::OnceLock;
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(detect_reduced_motion_uncached)
}

fn detect_reduced_motion_uncached() -> bool {
    if let Ok(v) = std::env::var("PEBBLES_REDUCED_MOTION") {
        return matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
    }
    #[cfg(target_family = "wasm")]
    {
        return web_sys::window()
            .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
            .map(|m| m.matches())
            .unwrap_or(false);
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout).trim() == "false";
        }
    }
    // The wasm/Linux arms above `return` early, making this fall-through unreachable on those
    // targets; on macOS/Windows (no native query) it IS the answer. One `false` serves both.
    #[allow(unreachable_code)]
    false
}

/// A Pebbles desktop application. Configure it fluently, then [`run`](App::run).
///
/// ```no_run
/// use pebbles_shell::App;
/// use pebbles_widgets::text;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     App::new(text("Counter"))
///         .title("Counter")
///         .size(480, 320)
///         .run()
/// }
/// ```
pub struct App {
    title: String,
    background: Option<Color>,
    size: (u32, u32),
    min_size: Option<(u32, u32)>,
    max_size: Option<(u32, u32)>,
    position: Option<(i32, i32)>,
    resizable: bool,
    maximized: bool,
    decorations: bool,
    root: Option<pebbles_core::AnyWidget>,
    /// B3 native menu bar spec. Consumed by the shell only when the `native-menus`
    /// feature is on; retained (unused) otherwise so app code compiles either way.
    menu: Option<MenuBar>,
    /// D2 global text direction, applied at mount (default LTR).
    text_direction: TextDirection,
    /// Web-only: enable the hidden-input IME bridge (CJK composition + mobile soft
    /// keyboard). Off by default; no effect off wasm (read only in the wasm runner).
    #[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
    web_ime: bool,
    perf_overlay: bool,
    /// Main-window icon (RGBA8 + dimensions), applied at window creation. `None` = OS default.
    /// Mirrors the secondary-window `WindowSpec::icon`. Windows taskbar/titlebar + Linux;
    /// macOS takes its icon from the `.app` bundle, not this call.
    icon: Option<pebbles_widgets::window::WindowIcon>,
    /// Desktop app id (reverse-DNS, e.g. `org.example.Counter`): the Wayland `app_id` and
    /// X11 `WM_CLASS`, which docks match against the installed `.desktop` file. `None`
    /// falls back to `$PEBBLES_APP_ID` (set by `pebbles bundle` launchers), then winit's
    /// default (the executable name).
    app_id: Option<String>,
}

impl App {
    /// Create an app with `root` as its top-level widget. The root is wrapped in an
    /// [`OverlayHost`](pebbles_widgets::OverlayHost) so dropdowns/menus/popovers can
    /// paint above everything.
    pub fn new(root: impl IntoWidget) -> Self {
        App {
            title: "Pebbles".to_owned(),
            background: None,
            size: (800, 600),
            min_size: None,
            max_size: None,
            position: None,
            resizable: true,
            maximized: false,
            decorations: true,
            root: Some(pebbles_widgets::OverlayHost::wrap(root).into_widget()),
            menu: None,
            text_direction: TextDirection::Ltr,
            web_ime: false,
            perf_overlay: false,
            icon: None,
            app_id: None,
        }
    }

    /// The desktop app id (reverse-DNS, e.g. `org.example.Counter`) — on Linux the
    /// Wayland `app_id` and X11 `WM_CLASS`, so the dock/taskbar matches the window to the
    /// `<app_id>.desktop` file (GTK's `application_id` / Flutter Linux's `APPLICATION_ID`).
    /// No effect on other platforms. Defaults to `$PEBBLES_APP_ID`, which the
    /// `pebbles bundle` launcher sets from `pebbles.toml`.
    pub fn app_id(mut self, id: impl Into<String>) -> Self {
        self.app_id = Some(id.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// The window background color (default: the theme's, which it follows).
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width, height);
        self
    }

    /// The smallest the user can resize the window to (logical px).
    pub fn min_size(mut self, width: u32, height: u32) -> Self {
        self.min_size = Some((width, height));
        self
    }

    /// The largest the user can resize the window to (logical px).
    pub fn max_size(mut self, width: u32, height: u32) -> Self {
        self.max_size = Some((width, height));
        self
    }

    /// The window's initial top-left position (logical px).
    pub fn position(mut self, x: i32, y: i32) -> Self {
        self.position = Some((x, y));
        self
    }

    /// Whether the user can resize the window (default `true`).
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Open the window maximized.
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// Whether the OS draws the title bar / borders (default `true`).
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Attach a native OS menu bar (B3) — macOS global menu / Windows window menu.
    /// Built from [`menu_bar`](pebbles_widgets::menu_bar); only takes effect when the
    /// `native-menus` feature is enabled (otherwise the spec is retained but unused,
    /// and the in-window [`menubar`](pebbles_widgets::components::menubar) stays the
    /// cross-platform form).
    ///
    /// # Platform support
    /// **macOS and Windows only.** On Linux, web, and mobile there is no native OS
    /// menu bar — use the cross-platform in-window
    /// [`menubar`](pebbles_widgets::components::menubar) instead. See `PLATFORMS.md`.
    ///
    /// ```no_run
    /// use pebbles_shell::App;
    /// use pebbles_widgets::{menu, menu_bar, menu_item, text};
    /// let app = App::new(text("root")).menu(menu_bar([
    ///     menu("File", [menu_item("Quit").shortcut("Mod+Q").into()]),
    /// ]));
    /// ```
    pub fn menu(mut self, bar: MenuBar) -> Self {
        self.menu = Some(bar);
        self
    }

    /// Set the global text direction (D2). `Rtl` reverses Row child order + mirrors
    /// Start/End alignment, and sets paragraphs' bidi base direction. Applied at mount;
    /// toggle at runtime with [`pebbles_widgets::set_text_direction`].
    pub fn text_direction(mut self, dir: TextDirection) -> Self {
        self.text_direction = dir;
        self
    }

    /// Enable the **web IME bridge** (opt-in, web-only): a hidden `<input>` that
    /// captures CJK/dead-key composition and raises the mobile soft keyboard, then
    /// forwards it to the focused text editor. winit can't do IME on a `<canvas>`
    /// (winit#4424), so this is the standard workaround. Off by default — plain
    /// physical-keyboard typing on desktop browsers works without it. No effect off
    /// wasm.
    pub fn web_ime(mut self, on: bool) -> Self {
        self.web_ime = on;
        self
    }

    /// Draw the on-screen **performance overlay** in every window (Flutter's
    /// `PerformanceOverlay`): a 240×96 panel at the top-right with the last 120 frame times as
    /// bars (renderer CPU time, plus GPU time with `PEBBLES_GPU_TIMING=1`), a 16.7 ms line, and a
    /// line of counters (draw calls, masks rasterized, Tier A/B/C draws, damage %, retained
    /// ops). Off by default; `PEBBLES_PERF_OVERLAY=1` turns it on without a code change. It is
    /// never part of a capture or golden.
    pub fn perf_overlay(mut self, on: bool) -> Self {
        self.perf_overlay = on;
        self
    }

    /// Set the main window's icon from raw RGBA8 pixels (`width * height * 4` bytes, row-major).
    /// Applied at window creation, mirroring the secondary-window icon in
    /// [`pebbles_widgets::window`](mod@pebbles_widgets::window). Shown in the Windows taskbar/titlebar and
    /// by most Linux window managers; **macOS** takes its icon from the `.app` bundle, not here.
    /// A malformed buffer (length ≠ `width * height * 4`) is ignored (the OS default is kept).
    pub fn icon(mut self, rgba: impl Into<Vec<u8>>, width: u32, height: u32) -> Self {
        self.icon = Some(pebbles_widgets::window::WindowIcon { rgba: rgba.into(), width, height });
        self
    }

    /// Register a user-supplied font (F4), repeatable. `bytes` is `'static` (embed with
    /// `include_bytes!` or leak an `Arc`) so it outlives every window's font collection.
    /// Every window then resolves the font's family via `style().font_family("…")`.
    /// Registered globally at call time, so call this before [`run`](App::run).
    pub fn font(self, bytes: &'static [u8]) -> Self {
        pebbles_render::register_user_font(bytes);
        self
    }

    /// Open the window and run the event loop until the window closes.
    ///
    /// One entry point, two runtimes. On **desktop** this blocks in
    /// [`run_app`](EventLoop::run_app) until the window closes. On **web** the
    /// browser owns the loop, so it hands the runner to winit's
    /// `spawn_app` and
    /// returns immediately — the app keeps running under the browser's animation
    /// frames. App code (`App::new(root).run()`) is identical on both.
    pub fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        use pebbles_core::log;
        // 10 §12.1 (M23): the startup clock for "first frame presented".
        let started_at = web_time::Instant::now();

        // Web: send Rust panics to the browser console with a readable message +
        // stack (otherwise a panic is an opaque wasm "unreachable").
        #[cfg(target_family = "wasm")]
        console_error_panic_hook::set_once();

        log::init();
        // S56: wgpu/naga `log` records (validation layers, hal errors) into the same log.
        pebbles_gpu::install_log_bridge();

        // Reduced-motion: query the platform once at startup so widgets can default their
        // entry/transition animations off (`prefers_reduced_motion()`), honoring the user's
        // OS accessibility setting without every app wiring it by hand.
        pebbles_core::set_prefers_reduced_motion(detect_reduced_motion());

        // Desktop: a panic anywhere in the UI dumps the whole event log first, so we
        // always see what the UI was doing in the run-up to the crash — then the
        // normal panic message/backtrace. (On web the console hook above covers it.)
        #[cfg(not(target_family = "wasm"))]
        {
            let prev = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                log::error(log::Cat::General, format!("PANIC: {info}"));
                log::dump("panic");
                prev(info);
            }));
        }

        log::info(log::Cat::General, "pebbles app starting");
        if log::dev_mode() {
            log::info(
                log::Cat::General,
                "dev mode — devtools: Mod+Shift+I inspect widget · Mod+Shift+D dump render tree + logs",
            );
        }

        // Web: hand the runner to winit's `spawn_app` (the browser owns the loop);
        // the proxy delivers the async GPU bring-up back in.
        #[cfg(target_family = "wasm")]
        {
            let event_loop = EventLoop::<PebblesUserEvent>::with_user_event().build()?;
            let mut runner = Runner::new(self);
            runner.set_started_at(started_at);
            runner.set_proxy(event_loop.create_proxy());
            use winit::platform::web::EventLoopExtWebSys;
            event_loop.spawn_app(runner);
            Ok(())
        }

        // Android: build the event loop from the AndroidApp that `android_main`
        // stashed (see `#[pebbles::main]`); otherwise it's the desktop path (blocking
        // `run_app`, synchronous surface).
        #[cfg(all(not(target_family = "wasm"), target_os = "android"))]
        {
            use winit::platform::android::EventLoopBuilderExtAndroid;
            let event_loop = EventLoop::<PebblesUserEvent>::with_user_event()
                .with_android_app(crate::android_entry::android_app())
                .build()?;
            let mut runner = Runner::new(self);
            runner.set_started_at(started_at);
            event_loop.run_app(&mut runner)?;
            log::info(log::Cat::General, "pebbles app exited cleanly");
            Ok(())
        }

        // Desktop (Linux/macOS/Windows): block in `run_app` until the window closes.
        #[cfg(all(not(target_family = "wasm"), not(target_os = "android")))]
        {
            let event_loop = EventLoop::<PebblesUserEvent>::with_user_event().build()?;
            let mut runner = Runner::new(self);
            runner.set_started_at(started_at);
            // P11: the device-lost waker sends through this proxy.
            runner.set_proxy(event_loop.create_proxy());
            event_loop.run_app(&mut runner)?;
            log::info(log::Cat::General, "pebbles app exited cleanly");
            Ok(())
        }
    }
}

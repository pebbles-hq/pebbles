//! Secondary windows in a browser: a window of the browser's own, drawn by the same program.
//!
//! The window is opened empty (`window.open`), and a `<canvas>` made by the main page is moved into it. The canvas stays an object of
//! the main page, so winit's listeners, the GPU device and the shared signals serve it like any other window. Three things winit takes
//! from the main page do not hold there, and come from here instead: animation frames (the main page gets none while it is covered or
//! in a background tab), the size with the pixel ratio (the windows may be on different screens), and whether the window can be seen.
//!
//! A browser opens windows only as an answer to a click or key, and can be told not to at all. Then the content is shown in the page:
//! a panel over it with a title bar to move and close it by.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use pebbles_widgets::window::{Blocks, WindowBounds, WindowSpec};
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use web_sys::{Element, Event, EventTarget, HtmlCanvasElement, HtmlElement};
use winit::dpi::PhysicalSize;
use winit::event_loop::EventLoopProxy;
use winit::window::{Window, WindowId};

use crate::app::runner::PebblesUserEvent;

/// What a window tells the event loop about itself.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WebWindowEvent {
    /// Its animation frame: draw.
    Frame,
    /// Its size or pixel ratio changed.
    Resized,
    /// It came into sight (`true`) or went out of it.
    Shown(bool),
    /// The user closed it.
    Closed,
}

/// How high the title bar of a panel is.
const BAR: f64 = 32.0;

type Listener = Closure<dyn FnMut(Event)>;

/// Where the canvas is.
#[derive(Clone)]
enum Place {
    /// In a window of the browser.
    Own(web_sys::Window),
    /// In the page, in this panel.
    Page(HtmlElement),
}

pub(crate) struct Host {
    place: Place,
    canvas: HtmlCanvasElement,
    /// The size asked for, until the browser knows one.
    asked: (u32, u32),
    /// We close it ourselves: ask nobody.
    closing: Rc<Cell<bool>>,
    /// The animation frame it waits for.
    waiting: Rc<Cell<Option<i32>>>,
    on_frame: Option<Closure<dyn FnMut(f64)>>,
    listeners: Vec<(EventTarget, &'static str, Listener)>,
}

thread_local! {
    static HOSTS: RefCell<HashMap<WindowId, Host>> = RefCell::new(HashMap::new());
    /// Closes every window when the page goes away.
    static LEAVE: RefCell<Option<Listener>> = const { RefCell::new(None) };
    /// The panel that was used last is the highest.
    static HEIGHT: Cell<u32> = const { Cell::new(1000) };
}

fn page() -> Option<web_sys::Window> {
    web_sys::window()
}

fn number(value: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>) -> f64 {
    value.ok().and_then(|v| v.as_f64()).unwrap_or_default()
}

/// Where the content of `win` is on the screen, in CSS pixels. The browser tells the outer rectangle; its frame is the same on both sides
/// and everything else is on top.
fn bounds_of(win: &web_sys::Window) -> WindowBounds {
    let (w, h) = (number(win.inner_width()), number(win.inner_height()));
    let side = ((number(win.outer_width().map(Into::into)) - w) / 2.0).max(0.0);
    let top = (number(win.outer_height().map(Into::into)) - h - side).max(0.0);
    WindowBounds {
        x: (number(win.screen_x().map(Into::into)) + side).round() as i32,
        y: (number(win.screen_y().map(Into::into)) + top).round() as i32,
        width: w.round() as u32,
        height: h.round() as u32,
    }
}

/// The part of the screen a window can be on. Browsers tell a page about one screen, the one it is on.
pub(crate) fn screen() -> Option<pebbles_widgets::MonitorInfo> {
    let win = page()?;
    let screen = win.screen().ok()?;
    let scale = win.device_pixel_ratio();
    let get = |name: &str| number(js_sys::Reflect::get(&screen, &name.into())) * scale;
    Some(pebbles_widgets::MonitorInfo {
        name: "screen".into(),
        position: (get("availLeft") as i32, get("availTop") as i32),
        size: (get("availWidth") as u32, get("availHeight") as u32),
        scale,
        primary: true,
    })
}

/// Make the content of `win` `size` large: a page can only ask for the size with the frame.
fn fit(win: &web_sys::Window, size: (u32, u32)) {
    let outer = |outer: f64, inner: f64| (outer - inner).max(0.0) as i32;
    let dx = outer(number(win.outer_width().map(Into::into)), number(win.inner_width()));
    let dy = outer(number(win.outer_height().map(Into::into)), number(win.inner_height()));
    let _ = win.resize_to(size.0 as i32 + dx, size.1 as i32 + dy);
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Open the place for a window of `size` at `at`: a window of the browser, or a panel in the page when it lets us open none.
pub(crate) fn open(spec: &WindowSpec, size: (u32, u32), at: Option<(i32, i32)>) -> Option<Host> {
    let page = page()?;
    // Made by the page, whatever it is moved into: the types of its objects are the page's.
    let canvas: HtmlCanvasElement = page.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    let own = open_own(&page, &canvas, spec, size, at);
    let place = own.or_else(|| {
        pebbles_core::log::warn(
            pebbles_core::log::Cat::General,
            format!("the browser opened no window for {:?}: it is shown in the page", spec.title),
        );
        open_in_page(&page, &canvas, spec, size, at)
    })?;
    if LEAVE.with(|l| l.borrow().is_none()) {
        let leave = Listener::new(|_: Event| {
            HOSTS.with(|h| {
                for host in h.borrow().values() {
                    host.shut();
                }
            });
        });
        let _ = page.add_event_listener_with_callback("pagehide", leave.as_ref().unchecked_ref());
        LEAVE.with(|l| *l.borrow_mut() = Some(leave));
    }
    Some(Host {
        place,
        canvas,
        asked: size,
        closing: Rc::default(),
        waiting: Rc::default(),
        on_frame: None,
        listeners: Vec::new(),
    })
}

fn open_own(
    page: &web_sys::Window,
    canvas: &HtmlCanvasElement,
    spec: &WindowSpec,
    size: (u32, u32),
    at: Option<(i32, i32)>,
) -> Option<Place> {
    let mut features = format!("popup=yes,width={},height={}", size.0, size.1);
    if let Some((x, y)) = at {
        features += &format!(",left={x},top={y}");
    }
    let win = page.open_with_url_and_target_and_features("", "_blank", &features).ok()??;
    if win.closed().unwrap_or(true) {
        return None;
    }
    let doc: web_sys::HtmlDocument = win.document()?.unchecked_into();
    // Written, not only filled in: a browser may still replace the empty page a window begins with. Then it stays.
    doc.open().ok()?;
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>{}</title><style>html,body{{margin:0;height:100%;overflow:hidden}}</style><body>",
        escaped(&spec.title)
    );
    doc.write(&js_sys::Array::of1(&html.as_str().into())).ok()?;
    doc.close().ok()?;
    doc.body()?.append_child(canvas).ok()?;
    Some(Place::Own(win))
}

fn open_in_page(
    page: &web_sys::Window,
    canvas: &HtmlCanvasElement,
    spec: &WindowSpec,
    size: (u32, u32),
    at: Option<(i32, i32)>,
) -> Option<Place> {
    let doc = page.document()?;
    let panel: HtmlElement = doc.create_element("div").ok()?.dyn_into().ok()?;
    let (w, h) = (number(page.inner_width()), number(page.inner_height()));
    // The same place, as far as it is in the page.
    let bar = if spec.decorations { BAR } else { 0.0 };
    let room = (w - f64::from(size.0) - 2.0, h - f64::from(size.1) - bar - 2.0);
    let origin = bounds_of(page);
    let (left, top) = match at {
        Some((x, y)) => (f64::from(x - origin.x), f64::from(y - origin.y) - bar),
        None => (room.0 / 2.0, room.1 / 2.0),
    };
    let (left, top) = (left.min(room.0).max(0.0), top.min(room.1).max(0.0));
    let scheme = if pebbles_widgets::theme::theme().dark { "dark" } else { "light" };
    let _ = panel.set_attribute("role", "dialog");
    let _ = panel.set_attribute("aria-label", &spec.title);
    if spec.blocks != Blocks::Nothing {
        let _ = panel.set_attribute("aria-modal", "true");
    }
    let _ = panel.set_attribute(
        "style",
        &format!(
            "position:fixed;left:{left}px;top:{top}px;max-width:100vw;max-height:100vh;display:flex;flex-direction:column;\
             color-scheme:{scheme};background:Canvas;color:CanvasText;border:1px solid rgba(128,128,128,.45);border-radius:8px;\
             overflow:hidden;box-shadow:0 12px 40px rgba(0,0,0,.35)"
        ),
    );
    if spec.decorations {
        let bar = doc.create_element("div").ok()?;
        let _ = bar.set_attribute(
            "style",
            &format!(
                "display:flex;align-items:center;height:{BAR}px;flex:none;padding:0 4px 0 12px;font:600 13px system-ui,sans-serif;\
                 user-select:none;touch-action:none;cursor:default"
            ),
        );
        let title = doc.create_element("span").ok()?;
        title.set_text_content(Some(&spec.title));
        let _ = title.set_attribute(
            "style",
            "flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;pointer-events:none",
        );
        bar.append_child(&title).ok()?;
        if spec.buttons.close {
            let close = doc.create_element("button").ok()?;
            close.set_text_content(Some("\u{2715}"));
            let _ = close.set_attribute("aria-label", "Close");
            let _ = close.set_attribute(
                "style",
                "width:28px;height:24px;border:0;border-radius:4px;background:transparent;color:inherit;font:13px system-ui",
            );
            bar.append_child(&close).ok()?;
        }
        panel.append_child(&bar).ok()?;
    }
    panel.append_child(canvas).ok()?;
    doc.body()?.append_child(&panel).ok()?;
    Some(Place::Page(panel))
}

/// To the front of the panels.
fn raise(panel: &HtmlElement) {
    let z = HEIGHT.with(|h| h.replace(h.get() + 1));
    set_style(panel, "z-index", &z.to_string());
}

fn set_style(element: &Element, name: &str, value: &str) {
    if let Some(e) = element.dyn_ref::<HtmlElement>() {
        let _ = e.style().set_property(name, value);
    }
}

impl Host {
    pub(crate) fn canvas(&self) -> HtmlCanvasElement {
        self.canvas.clone()
    }

    fn window(&self) -> Option<web_sys::Window> {
        match &self.place {
            Place::Own(w) => Some(w.clone()),
            Place::Page(_) => page(),
        }
    }

    fn listen(&mut self, target: impl Into<EventTarget>, name: &'static str, f: impl FnMut(Event) + 'static) {
        let (target, f) = (target.into(), Listener::new(f));
        if target.add_event_listener_with_callback(name, f.as_ref().unchecked_ref()).is_ok() {
            self.listeners.push((target, name, f));
        }
    }

    /// The winit window exists: hear what happens to it. `id` is the one Pebbles knows it by.
    pub(crate) fn attach(mut self, window: &Window, id: u64, proxy: &EventLoopProxy<PebblesUserEvent>) {
        let wid = window.id();
        // After winit: it gives the canvas a size of its own.
        let size = match &self.place {
            Place::Own(_) => "width:100vw;height:100vh".to_string(),
            Place::Page(_) => format!(
                "width:{}px;height:{}px;max-width:100%;flex:0 1 auto;min-height:0",
                self.asked.0, self.asked.1
            ),
        };
        let _ = self
            .canvas
            .set_attribute("style", &format!("display:block;outline:none;touch-action:none;{size}"));
        let tell = {
            let proxy = proxy.clone();
            move |e| {
                let _ = proxy.send_event(PebblesUserEvent::WebWindow(wid, e));
            }
        };
        let (waiting, t) = (self.waiting.clone(), tell.clone());
        let mut opened = match &self.place {
            Place::Own(win) => Some((win.clone(), self.asked)),
            Place::Page(_) => None,
        };
        self.on_frame = Some(Closure::new(move |_| {
            waiting.set(None);
            // Some browsers count their own bars in the size that was asked for.
            if let Some((win, (w, h))) = opened.take()
                && (number(win.inner_width()) + 1.0 < f64::from(w)
                    || number(win.inner_height()) + 1.0 < f64::from(h))
            {
                fit(&win, (w, h));
            }
            t(WebWindowEvent::Frame);
        }));
        match self.place.clone() {
            Place::Own(win) => {
                let t = tell.clone();
                self.listen(win.clone(), "resize", move |_| t(WebWindowEvent::Resized));
                if let Some(doc) = win.document() {
                    let (t, d) = (tell.clone(), doc.clone());
                    self.listen(doc, "visibilitychange", move |_| t(WebWindowEvent::Shown(!d.hidden())));
                }
                let closing = self.closing.clone();
                self.listen(win.clone(), "beforeunload", move |e| {
                    // The browser asks the user itself; a page can only say that it should.
                    if !closing.get() && !pebbles_widgets::window::close_requested(id) {
                        e.prevent_default();
                    }
                });
                self.listen(win.clone(), "pagehide", move |_| tell(WebWindowEvent::Closed));
                let _ = win.focus();
            }
            Place::Page(panel) => {
                raise(&panel);
                let p = panel.clone();
                self.listen(panel.clone(), "pointerdown", move |_| raise(&p));
                if let Some(page) = page() {
                    let t = tell.clone();
                    self.listen(page, "resize", move |_| t(WebWindowEvent::Resized));
                }
                if let Some(bar) = panel.first_element_child().filter(|b| b.tag_name() == "DIV") {
                    self.move_by(&panel, &bar);
                    if let Some(close) = bar.last_element_child().filter(|b| b.tag_name() == "BUTTON") {
                        self.listen(close, "click", move |_| {
                            if pebbles_widgets::window::close_requested(id) {
                                tell(WebWindowEvent::Closed);
                            }
                        });
                    }
                }
            }
        }
        let _ = self.canvas.focus();
        HOSTS.with(|h| h.borrow_mut().insert(wid, self));
    }

    /// The panel follows the pointer that holds its title bar.
    fn move_by(&mut self, panel: &HtmlElement, bar: &Element) {
        let held: Rc<Cell<Option<(f64, f64)>>> = Rc::default();
        let point = |e: &Event| {
            let e: &web_sys::PointerEvent = e.unchecked_ref();
            (f64::from(e.client_x()), f64::from(e.client_y()))
        };
        let (h, p, b) = (held.clone(), panel.clone(), bar.clone());
        self.listen(bar.clone(), "pointerdown", move |e| {
            if e.target().is_some_and(|t| t != *b.unchecked_ref::<EventTarget>()) {
                return; // the close button
            }
            let (x, y) = point(&e);
            h.set(Some((x - f64::from(p.offset_left()), y - f64::from(p.offset_top()))));
            let _ = b.set_pointer_capture(e.unchecked_ref::<web_sys::PointerEvent>().pointer_id());
        });
        let (h, p) = (held.clone(), panel.clone());
        self.listen(bar.clone(), "pointermove", move |e| {
            let (Some((dx, dy)), Some(page)) = (h.get(), page()) else { return };
            let (x, y) = point(&e);
            // Its title bar stays in reach.
            let (w, height) = (number(page.inner_width()), number(page.inner_height()));
            let x = (x - dx).min(w - 48.0).max(48.0 - f64::from(p.offset_width()));
            let y = (y - dy).min(height - BAR).max(0.0);
            set_style(&p, "left", &format!("{x}px"));
            set_style(&p, "top", &format!("{y}px"));
        });
        for name in ["pointerup", "pointercancel"] {
            let h = held.clone();
            self.listen(bar.clone(), name, move |_| h.set(None));
        }
    }

    fn shut(&self) {
        self.closing.set(true);
        match &self.place {
            Place::Own(win) => {
                let _ = win.close();
            }
            Place::Page(panel) => panel.remove(),
        }
    }
}

/// Take the window away.
pub(crate) fn close(window: WindowId) {
    let Some(mut host) = HOSTS.with(|h| h.borrow_mut().remove(&window)) else { return };
    for (target, name, f) in &host.listeners {
        let _ = target.remove_event_listener_with_callback(name, f.as_ref().unchecked_ref());
    }
    if let (Some(frame), Some(win)) = (host.waiting.take(), host.window()) {
        let _ = win.cancel_animation_frame(frame);
    }
    host.shut();
    // This may run inside one of them.
    let (listeners, frame) = (std::mem::take(&mut host.listeners), host.on_frame.take());
    wasm_bindgen_futures::spawn_local(async move { drop((listeners, frame)) });
}

fn with<R>(window: &Window, f: impl FnOnce(&Host) -> R) -> Option<R> {
    HOSTS.with(|h| h.borrow().get(&window.id()).map(f))
}

/// Whether `window` is one of these.
pub(crate) fn is(window: WindowId) -> bool {
    HOSTS.with(|h| h.borrow().contains_key(&window))
}

/// Its pixel ratio and its size in pixels.
pub(crate) fn metrics(window: &Window) -> Option<(f64, PhysicalSize<u32>)> {
    with(window, |host| {
        let scale = host.window().map_or(1.0, |w| w.device_pixel_ratio());
        let (w, h) = (host.canvas.client_width(), host.canvas.client_height());
        let (w, h) = if w > 0 && h > 0 {
            (f64::from(w), f64::from(h))
        } else {
            (f64::from(host.asked.0), f64::from(host.asked.1))
        };
        (scale, PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32))
    })
}

/// Ask for a frame in the window's own time. `false`: it is not one of these.
pub(crate) fn request_frame(window: &Window) -> bool {
    with(window, |host| {
        if host.waiting.get().is_none()
            && let (Some(win), Some(f)) = (host.window(), &host.on_frame)
        {
            host.waiting.set(win.request_animation_frame(f.as_ref().unchecked_ref()).ok());
        }
    })
    .is_some()
}

/// The browser's window that the user is in. It lets only that one copy without a question.
pub(crate) fn in_use() -> Option<web_sys::Window> {
    let own = HOSTS.with(|h| {
        h.borrow().values().find_map(|host| match &host.place {
            Place::Own(win) if win.document().is_some_and(|d| d.has_focus().unwrap_or(false)) => {
                Some(win.clone())
            }
            _ => None,
        })
    });
    own.or_else(page)
}

/// Bring `window` to the front, the main page too.
pub(crate) fn focus(window: &Window) {
    use winit::platform::web::WindowExtWebSys as _;
    let known = with(window, |host| match &host.place {
        Place::Own(win) => {
            let _ = win.focus();
        }
        Place::Page(panel) => raise(panel),
    });
    if known.is_none()
        && let Some(page) = page()
    {
        let _ = page.focus();
    }
    if let Some(canvas) = window.canvas() {
        let _ = canvas.focus();
    }
}

pub(crate) fn set_title(window: &Window, title: &str) {
    let _ = with(window, |host| match &host.place {
        Place::Own(win) => {
            if let Some(doc) = win.document() {
                doc.set_title(title);
            }
        }
        Place::Page(panel) => {
            let _ = panel.set_attribute("aria-label", title);
            let name = panel.first_element_child().and_then(|bar| bar.first_element_child());
            if let Some(name) = name.filter(|n| n.tag_name() == "SPAN") {
                name.set_text_content(Some(title));
            }
        }
    });
}

/// Make its content `size` large. `false`: it is not one of these.
pub(crate) fn set_size(window: &Window, size: (u32, u32)) -> bool {
    with(window, |host| match &host.place {
        Place::Own(win) => fit(win, size),
        Place::Page(_) => {
            set_style(&host.canvas, "width", &format!("{}px", size.0));
            set_style(&host.canvas, "height", &format!("{}px", size.1));
        }
    })
    .is_some()
}

pub(crate) fn set_position(window: &Window, x: i32, y: i32) -> bool {
    with(window, |host| match &host.place {
        Place::Own(win) => {
            let _ = win.move_to(x, y);
        }
        Place::Page(panel) => {
            let origin = page().map(|p| bounds_of(&p)).map_or((0, 0), |b| (b.x, b.y));
            set_style(panel, "left", &format!("{}px", (x - origin.0).max(0)));
            set_style(panel, "top", &format!("{}px", (y - origin.1).max(0)));
        }
    })
    .is_some()
}

/// Where the content of `window` is on the screen, the main page's included.
pub(crate) fn bounds(window: &Window) -> Option<WindowBounds> {
    let known = with(window, |host| match &host.place {
        Place::Own(win) => Some(bounds_of(win)),
        Place::Page(_) => {
            let origin = bounds_of(&page()?);
            let r = host.canvas.get_bounding_client_rect();
            Some(WindowBounds {
                x: origin.x + r.x() as i32,
                y: origin.y + r.y() as i32,
                width: r.width() as u32,
                height: r.height() as u32,
            })
        }
    });
    match known {
        Some(b) => b,
        None => Some(bounds_of(&page()?)),
    }
    .filter(|b| b.width > 0 && b.height > 0)
}

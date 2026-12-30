# Changelog

All notable changes to Pebbles are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[SemVer](https://semver.org) once published.

## [Unreleased]

### Added: the rest of Flutter's catalogue
- `page_view` (pages that fill the box, swiped or turned by a controller) and `page_indicator` (its dots), `wheel_picker` (a value turned
  into the middle), `autocomplete` (a field that suggests as you type), `overflow_bar` (a row that becomes a column), `animated_size`,
  `animated_fractionally_sized_box`, `tween_animation_builder`, `grid_paper`. Example: `flutter_catalogue`.
- `slider`: `ticks` with `active_tick_color` and `inactive_tick_color`, `value_label` (the value over the thumb), `on_change_end`.
- `spinner(d).value(0.4)`: a ring that shows a known part and rests.
- The ready-made widgets take a style for each part, as Flutter's do: `title_style`, `description_style`, `label_style`, `value_style`,
  colours of icons, lines and markers, and a `style` for the surface: card, alert, banner, badge, avatar, skeleton, empty, stat, timeline,
  stepper, breadcrumb, toolbar, status bar, toast, field, search bar, number stepper, rating and the one-time code.

### Added
- `DecorationImage::offset`: a picture behind a box stands some px in from where its alignment puts it.
- `Lerp`: the value between two values, for numbers, colours, offsets, sizes, insets, corners, borders, shadows, gradients, transforms
  and a whole `BoxDecoration` (as Flutter's `lerp`). `motion` uses it.
- Feature `svg`: `ImageView::asset("a.svg")` and `decode_svg` draw an SVG file at the size it is shown.
- `use_image(path)` gives a picture file to a component when it is there; `evict_image` forgets one. Files are read once and kept, up to
  100 MB of pixels.

### Faster
- The place of a component on screen (`use_bounds`, `layout_builder`, tooltips) is worked out once for all that ask, not from the
  root for each; a component is found by its id without a search. With a few hundred of them this was 40 % of a frame.
- The file explorer looks into its sets and its tree instead of copying them for every row and every folder it opens.

### Fixed
- `on_pan_update` said that the pointer hadn't moved: `delta` was always zero.
- A list that starts further down than its end minus 800 px was drawn at the wrong place until something redrew it.
- A carousel's first frame drew its slides one pixel wide.

### Added: styling as in Flutter
- `TextStyle` with Flutter's settings (colour, background, size, weight, style, letter and word
  spacing, height, decoration with colour, style and thickness, family with fallbacks, shadows,
  font features and variations, `inherit`, `merge`), taken by `text`, `span`, `text_rich` and
  `default_text_style` through `.text_style(&style)`. With `FontWeight`, `FontStyle` and
  `TextDecoration`. `span` has `letter_spacing` and `line_height` too.
- A paragraph has its own `shadows` and `background` (before: only a span).
- `DecorationImage` for the picture behind a box: alignment, repeat, opacity, colour filter, centre
  slice, scale; `ImageFit` has `FitWidth`, `FitHeight` and `ScaleDown`. `.image(picture)` works as before.
- Gradients take `stops`, `tile_mode` (clamp, repeated, mirror, decal), `rotation`, `center` and, for a
  radial one, `focal`. The variants of `Gradient` have new fields; its constructors are unchanged.
- Text in a gradient: `gradient` on `TextStyle`, `text`, `span` and `text_rich` (CSS `background-clip: text`; in Flutter a
  `foreground` paint). It runs over the text's box, for a span over the box around it, and takes the lines under and
  through the text with it. A text or span with a colour of its own keeps that colour.
- `CornerShape` on `BoxDecoration` (`corner_shape`) and `clip_rrect`: corners that curve in smoothly, are cut off, scooped or
  notched, or anything between (`Superellipse`), as CSS `corner-shape` draws them. The fill, picture, gradient, line (solid,
  dashed, double) and the shadows out of and into the box follow; an animation runs through the shapes between two of them.
  Flutter has two of these as borders of their own. Example: `corner_shapes`.
- `LayerLink`, `CompositedTransformTarget` and `CompositedTransformFollower` as in Flutter: a widget that stands beside another one
  wherever the two are in the tree, in the same frame, through scrolls and scaled or turned parents. Beyond Flutter,
  `keep_inside(margin)` keeps it off the edges of the layer it is in and turns it to the target's other side when there is no room, as browsers
  place a menu.
- `BoxDecoration::outline`: a line around the box that keeps a distance from it, takes no room and lies over everything of the
  box, as a focus ring does (CSS `outline` with `outline-offset`). Its corners follow the box's; solid, dashed, dotted, double.
- Sides with a colour, width and line of their own follow round corners and meet on a slant, as in CSS. Before, they were four
  straight lines that ran past the corners; Flutter paints no such border.
- `BoxDecoration::background`: more colours, gradients and pictures over the fill, each with a blend mode.
  Example of the three: `outlines_and_sides`.
- `BorderSide` has `stroke_align` (inside, centre, outside) and `style`;
  `BorderRadius` has `circular`, `only`, `vertical` and `horizontal`.
- `ButtonStyle` with Flutter's settings for `button`, `icon_button` and `fab` through `.style(..)`:
  text style, background, foreground, overlay, shadow colour, elevation, padding, least / fixed /
  greatest size, icon colour and size, side, shape, cursor, alignment and duration. Each takes a
  plain value or one per state: `WidgetStateProperty::all(v).when(WidgetState::Hovered, w)`.
- `InputDecoration` with Flutter's settings for `text_field`, `text_area`, `select`, `combobox`,
  `multi_select`, `date_field` and `time_field` through `.decoration(..)`: a line (`InputBorder`
  none, underline, outline) for enabled, focused, error, focused error and disabled, fill per state,
  hover and focus colour, content padding, constraints, icons with their colours, prefix and suffix
  text, and the texts and styles of label, hint, helper, error and counter. The label stays above.
- `TextField::text_align`: a one-line field's text at the start, in the middle or at the end.
- `TextField::text_style`, `cursor_color`, `cursor_width`, `cursor_radius`.
- `BorderSide::lerp`.
- `BoxDecoration::elevation` and `BoxShadow::elevation`: Material's shadows, 0 to 24.

### Added: what Flutter doesn't have
- `BorderStyle` has `Dashed`, `Dotted` and `Double`, for a whole border, single sides, buttons and
  inputs, spread along each side as browsers do. `cargo run -p pebbles --example border_styles`.
- `BoxShadow::inset`: a shadow that falls into the box, under its border.
- `BoxDecoration::border_gradient`: the border in a gradient, with any width, line and corners.
  `cargo run -p pebbles --example beyond_flutter`.
- A line round letters: `stroke` on `TextStyle`, `text`, `span` and `text_rich` with a `TextStroke` (width, colour, and
  `behind` for under the letters), as CSS `-webkit-text-stroke` and `paint-order`. The text's size does not change.

### Added: `Transform::zoom`
- Shows a widget zoomed as a browser's page zoom or a design tool does: borders and outlines are whole device pixels wide and never thinner
  than one, in their full colour. `Transform::scale` stays as it is, like a CSS transform: a thin line fades with it.

### Added: an app's own light and dark themes
- `set_themes(light, dark)`: the app follows the platform between two themes of its own, as `MaterialApp(theme:, darkTheme:)` does in
  Flutter. `set_theme_mode` and `toggle_theme` choose between the same two. Before, following the platform meant Pebbles' own palettes.

### Added: ready-made dialogs
- `dialog_window(heading)`: a question answered with any type, in a window of its own: text, icon, any `content`, buttons with a role, and
  `open(|answer: Option<T>| ..)`. Enter gives the default answer (from a field and with a checkbox in focus too), Escape cancels, the buttons
  stand in the order of the system, and without a default button Enter never throws something away. `changed(..)` asks before changes are lost.
- On top of it: `message_window`, `confirm_window` (with `dont_ask_again` and `remembered_answers` to save), `prompt_window` (with
  `validate`), `choice_window` and `progress_window`.
- The same code is a window on the desktop, a dialog in the page of a browser and a sheet on a phone; `ShowIn` decides otherwise.
- `Dialog` and `Sheet`: `on_dismiss_requested`; `Dialog::close_on_outside_click`; `Sheet::fit_content`.
- Example: `dialogs`.

### Changed: the main window follows the theme
- `App` without a `background` takes the theme's and follows it. It was always white, in a dark theme too.
- Red words (an error under a field, a destructive menu entry) are readable in a dark theme: `Colors::destructive_text`.

### Added: windows that belong together
- A secondary window can belong to another one: `window(content).owner(id)`. It stays over its owner, is minimised and closed with it, and has no
  taskbar entry of its own (`in_taskbar` to change that). `kind(WindowKind::Dialog)` and `kind(WindowKind::Tool)` say what it is.
- `blocks(Blocks::Owner)` and `blocks(Blocks::App)`: nothing else can be used while it is open. The system does it where it can (Windows, and
  the window manager on X11); Pebbles does it everywhere. An attempt to use or close the blocked window brings the blocking one to the front.
- `open_for(|answer: Option<T>| ..)` with `answer(value)` in the window: ask something in a window of any look and get a typed answer.
- `placement` (over the owner, middle of the screen, at a point, beside a rectangle), `fit_content` (as large as its content, and again when the
  content changes), `always_on_top` and `set_window_on_top`, `buttons` (which ones the title bar has), `remember(name)` (opens where it was
  left; `remembered_windows` to save that), `request_window_attention`.
- `this_window()`, `window_owner`, `owned_windows`, `MAIN_WINDOW`.
- `ports::<A, B>()`: two ends of a line between two windows, each with what it sends and what it hears.
- `TestWindows` knows owners, blocking and sizes from the content, and has `click_into`.
- **On the web too**: `window(..)` opens a window of the browser, drawn by the same program, so signals, `Channel` and the GPU device are shared as
  on the desktop. When the browser opens none (no click or key, or its user forbids it), the content is a panel in the page with a title bar
  to move and close it by. What a browser doesn't let a page do is in PLATFORMS.md. The limit of the web program's size goes up by 0.8% for it.
- Example: `windows`. Checked by hand on X11, in Chrome (WebGPU and WebGL2) and in Safari's engine (WebKitGTK); not yet: Windows, macOS,
  Wayland, Firefox.

### Fixed: the keys of two file trees in one component
- Each `file_explorer` keeps its own keys (Delete, F2, arrows). Before, the last one in a component took them from the others.
  `create_shortcut_if_of` does the same for other things a component has several of.

### Fixed: a tooltip under the keyboard
- A tooltip that the pointer brought goes away at the next key press, and one still waiting does not show (`focus::on_next_key`). Before, it
  stayed over the list or menu that the arrow keys were moving through.

### Fixed: toast
- One long word (a file's path) breaks inside the card. It pushed the action and the close button out of the window.

### Fixed: windows
- `Channel::on` hears every message. Two sent within one frame were heard as one.
- Each window keeps its own keyboard focus. `autofocus` works in a window opened from another one, keys no longer go to the widget
  that had focus in the window before, and a window that is used again has its focus back.
- A key that is still held when another window comes to the front does nothing there: Enter in a question pressed the button behind it too.
- A widget does not stay hovered after the pointer has gone to another window.

### Changed: Material looks like Material 3
- With `DesignLanguage::Material` every ready-made widget takes Material 3's shape, as Flutter draws
  it: stadium buttons with a veil on hover and press, a rounder FAB, fields and menus with corner 4,
  cards 12 with elevation 1 and no line, dialogs, sheets and calendars 28, round days, outlined chips
  and segments that get a check when chosen, the wide switch with the growing thumb, heavier checkbox
  and radio lines, a filled slider thumb, a 4 px progress bar, a label-wide tab line, a pill behind the
  chosen place in a navigation, dark tooltips and snack bars. Structure, sizes and the API stay the
  same, and a theme with a radius of its own keeps it. Compact and Tailwind look as before.
- The segments of a `segmented` / `toggle_group` have one line between them, not three.
- `cargo run -p pebbles --example looks` shows the widgets in the three looks.

### Fixed
- `layout_builder` and `orientation_builder` got their size in window pixels: under a scale (a zoomed canvas, a
  `FittedBox`) it was too small or too large. They get their own units now, as in Flutter. New hook `use_size`.
- A list inside a labelled `Semantics` group erased the group's name for screen readers; it takes it now.
- A padded box asked how tall its content is counted the insets of the wrong sides: a text in a box with side
  padding was measured on fewer lines than it takes, and cut.
- A thick border had its square corners rounded off.
- `paragraph_style` dropped overline, decoration style, colour and thickness, word spacing, font
  features and variations, and the strut.
- A checkbox was round under Material, like a radio button. A chip filled the row it stood in.
- A gradient with two colours right at its start or end lost the outer one (it is what is drawn past
  the end).

### Changed — one tab design (underline strips)
- `Tabs` underline variant: the selected tab carries a 2 px accent underline on its bottom
  edge spanning the tab (was 3 px), hover / pressed tint the tab, disabled labels are dimmed.
- New `tab_strip(selected).item(label, count, on_select)` (a strip without content, with an
  optional count badge) and `tab_indicator(color)` / `TAB_INDICATOR_H` so apps draw every
  tab row (including custom editor tabs) with the same indicator.

### Fixed — secondary windows behave like the main window (multi-window audit)
- Input parity: secondary windows now get every mouse button (right-click context menus,
  middle click, raw `on_button_down/up` + captured moves), scrollbar drags and double /
  triple click; key presses go through the SAME precedence as the main window
  (`route_key_press`: Tab indent vs focus move, Shift+Alt+F format, ⌘ on macOS, scroll
  keys; the raw handler now runs before Escape-dismisses-modal, as on the main window).
- `close_window(id)` now tears the window down like the close button does (tree disposed,
  per-window overlay/dialog/toast state dropped) — it leaked the tree before.
- Quitting closes every secondary window and runs its `on_close`; a window that fails to
  come up runs `on_close` too.
- Secondary windows publish `window_state(id)` (focused / maximised) for app-drawn title
  bars, and react to OS light/dark changes.
- The window background follows the theme by default (`WindowSpec::background` is now
  `Option<Color>`, `None` = theme), so a theme switch in one window repaints the others.

### Added — window registry and geometry
`is_window_open`, `open_windows`, `close_all_windows`, `window_bounds(id)` (position + size,
kept up to date on move/resize, readable in `on_close` — for remembering window placement),
`window_root` (the tree a secondary window mounts), and in pebbles-testing `TestWindows`, a
headless secondary-window manager (open / close / focus / quit) for multi-window tests.

### Added — `TextField::focus_request(Signal<bool>)`
Take focus whenever the signal is `true` (at mount or later, even from another focused
widget), then reset it — Flutter's `FocusNode.requestFocus()` from outside the field.

### Changed — desktop cursors: the arrow over clickable controls (`Theme::action_cursor`)
A new design token, `Theme::action_cursor`, is the cursor over buttons, tabs, menu items,
explorer rows, toggles and any tappable `GestureDetector` without its own cursor. The Default
design seeds the arrow (`Cursor::Default`), as VS Code, JetBrains, GTK, macOS and Windows do;
Tailwind and Material keep the web's hand (`Cursor::Pointer`). Links keep the hand in every
design. Previously every tappable detector defaulted to the hand. `action_cursor()` reads it.

### Changed (breaking) — Default design: standard desktop sizes, one size scale, custom sizes
The Default design now matches mainstream desktop apps (VS Code, JetBrains, Zed, macOS):
13 px body/UI text (was 14), 28 px md controls, 16 px icons, and menubar triggers with 13 px
regular-weight labels and 8 px side padding (were 14 px semibold, ~10 px). A new shared
`ControlSize::{Xs, Sm, Md, Lg, Custom(ControlMetrics)}` resolves through the theme's
`SizeScale` token (`theme().sizes`; Default xs/sm/md/lg = 20/24/28/32 px tall, Tailwind
28/32/36/40, Material 32/36/40/48). Every sized component — `Button`, `IconButton`,
`Toggle`, `ToggleGroup`, `Checkbox`, `Switch`, `Radio`, `RadioGroup`, `TextField`, `Select`,
`Chip`, `Pagination` — takes `.size(..)` and is exactly the size's height, so mixed rows line
up; icon buttons are now `height`-square (they were 34 px next to ~25 px text buttons) and
pagination arrows and pages are level. `ControlSize::custom(h)` derives font / padding /
icon from any height (works down to 16 px); `ControlMetrics { height, font, padding_x, icon }`
sets them exactly. Migration: `ButtonSize` and `ToggleSize` are aliases of `ControlSize`
(existing `Sm`/`Md`/`Lg` keep compiling, but matches must cover `Xs` and `Custom`);
`IconButton::size` now takes a `ControlSize` — use `.icon_size(px)` for the glyph and
`.padding(px)` for the old shrink-wrapped box. Button heights no longer come from vertical
padding; `Theme::design(..)` now also re-seeds `font_size` and `sizes`.

### Added — client-side window decorations (custom title bars)
Apps can draw their own title bar like VS Code (`window.titleBarStyle: "custom"`) and Zed:
turn the OS frame off with `App::decorations(false)` or `window::set_window_decorations(id,
false)`, wrap the bar in `window_chrome::window_drag_area` (a drag hands the move to the
window manager via winit `drag_window` once past the pan slop, so clicks stay clicks; a
double-click calls `toggle_window_maximized`; a right-click opens the window manager's menu,
`show_window_menu`) and the window in `window_chrome::window_resize_frame` (6 px edge and
12 px corner borders with the CSS `ns/ew/nwse/nesw-resize` cursors, winit
`drag_resize_window`; none while maximised or full screen). `window::window_state(id)` is a
reactive `WindowState { maximized, fullscreen, minimized, focused }` the shell publishes, so
the maximise button can show the restore glyph. New `Cursor::{NsResize, EwResize,
NwseResize, NeswResize}`. All runtime window commands (`minimize_window`,
`set_window_maximized`, …) now address the main window too (`MAIN_WINDOW`); before, only
secondary windows were found. `WindowCommand` is `Clone + Debug + PartialEq` so tests can
assert on `take_window_commands()`.

### Fixed — test harness: stepwise pans follow the pointer like the shell
`Harness::button_down` / `pointer_move` / `button_up` now run the pan gesture (slop, then
`pan_start` / `pan_update` to the captured target wherever the pointer goes, `pan_end` on
release), with a frame between steps, so re-render-mid-drag bugs reproduce headless.

### Fixed — file explorer: keyboard focus stays in view; badges clear the scrollbar
In a scrolled explorer every handled key (arrows, Home/End, type-to-find, F2) reveals the
active row with VS Code's minimal scroll, as do `reveal_path` (auto-reveal of the active
file), the inline New File/New Folder input and rename. New `FileExplorer::scroll_into_view`.
Row content keeps a right gutter the width of the overlay scrollbar, so git/problem badges
never sit under it. `ScrollHandle` now reports the applied/painted offset immediately, so
back-to-back `ensure_visible` calls measure from the position on screen.

### Added — raw key events for focused widgets (Flutter `Focus.onKeyEvent`)
`FocusNode::on_key_event(Rc::new(|e: &KeyEvent| -> KeyEventResult))`: while focused, a widget
sees every key down / repeat / up — `LogicalKey`, `PhysicalKey` (W3C `code`), text, `Mods` —
before the shell maps it to a `KeyInput` intent or a shortcut. `Handled` consumes; `Ignored`
continues to the intent → shortcut → Tab → activation → key-scroll chain. PageUp/PageDown,
Insert, F1–F35 and bare modifiers now reach a widget. The key → intent mapping moved into
`pebbles_core::keyboard` (`intent_for`, `shortcut_key_for`, `KeyEvent::intent`), shared by
the shell and the test harness. `ShortcutKey` gains `PageUp`, `PageDown`, `Insert`.

### Added — `Shortcut::physical`: bindings by key position
`create_shortcut(Shortcut::physical("Ctrl+Shift+`"), ..)` matches the key at the W3C `code`
position (`Backquote`) whatever the layout prints there. `create_shortcut` /
`create_shortcut_if` now take `impl Into<Shortcut>`; strings stay logical (unchanged).
`shortcuts::dispatch_key_event` / `dispatch_physical`, `shortcuts::chord_event`.

### Added — `Listener`-style pointer callbacks on `GestureDetector`
`on_pointer_signal(|e: PointerScrollEvent| -> bool)` (wheel / trackpad: local position,
`delta` in logical px with Flutter's `scrollDelta` sign, `ScrollUnit::Lines`/`Pixels`; `true`
consumes, so ancestors and scroll views don't scroll), `on_button_down` / `on_button_up`
(any button), `on_pointer_move` (captured from the press, any button, no slop) and
`on_pointer_hover`. `PointerEvent` gains `buttons` (bit set; **breaking** for code that
builds `PointerEvent` literals).

### Fixed — hover callbacks reported window coordinates
`on_hover_enter` / `on_hover_exit` / `on_hover_move` received the window position in
`PointerEvent::position` (documented as local); they now get local coordinates. This also
fixes the menubar's hover-switch anchor and text link hover hit-testing inside offset text.

### Added — canvas text + text measurement
`Canvas::draw_text`, `draw_paragraph` (rich spans, wrap), `measure_text`, `monospace_cell`,
laid out like `Text`. `TextEnv::measure_text` / `monospace_cell` and the context-free
`pebbles_render::measure_text` / `monospace_cell` (bundled + `App::font` faces).

### Changed — `pebbles-testing` delivers background tasks; key chords
`Harness::frame` / `draw` (and so `tick` / `settle`) call `task::pump`, delivering finished
`spawn` / `create_resource` work; `wait_for_tasks(timeout)` waits in real time for in-flight
work without advancing the animation clock (Flutter `runAsync`). New `press("Ctrl+Shift+P")`, `key_down` /
`key_up` (raw `KeyEvent`s through the shell's key routing), `wheel`, `button_down` /
`pointer_move` / `button_up`; `scroll` now goes through the pointer signal first.

### Added — gallery "Listener & Raw Keys" page (Interaction)

### Changed (breaking) — `Checkbox::on_changed` receives the new value
`checkbox(v).on_changed(|new: bool| ..)` now gets the new value (`!v`, or `true` from the
indeterminate state), like Flutter `Checkbox.onChanged`. **Migration:** `.on_changed(move || x)`
→ `.on_changed(move |_| x)`, or keep the argument-less shape with the new `.on_tap(..)` (which
also still accepts an `action(..)` `Callback`).

### Changed — `Harness::find_text` matches rendered text (Flutter `find.text`)
`find_text` now also matches any rendered `Text` / rich-text paragraph whose full content is
exactly the query (previously only accessibility labels). New `Harness::find_all_text`.

### Added — `FileExplorer::set_load_filter` (ignore hook)
`set_load_filter(|path, is_dir| bool)` / `clear_load_filter()`: in filesystem mode, entries
for which the filter returns `false` are skipped when `open_folder` reads the root and when
folders load lazily on expand (VS Code `files.exclude`-style: `.git`, `target/`, ...).

### Fixed — pending timers no longer keep the app redrawing every frame
`animation::active()` (and `tick`'s return) no longer count pending `set_timeout` /
`create_timeout` timers; the shell sleeps until `animation::next_deadline` and draws one frame
when a timer is due. `next_deadline` now anchors not-yet-anchored timers. New
`animation::has_pending_timeouts()`. `pebbles_testing` `settle()` still waits for pending timers.

### Changed — Shift-significant editor chords; unhandled keys bubble to app shortcuts
Ctrl+P no longer maps to `KeyInput::CommandPalette` (VS Code: it is workbench Quick Open);
Ctrl+Shift+P does. Ctrl+Shift+F / Ctrl+Shift+H no longer map to `Find` / `Replace` (they are
"find/replace in files"). Those keys now reach app-level `create_shortcut` bindings.
New `FocusNode::register_editor_bubbling` / `register_code_editor_bubbling`: the handler returns
whether it handled the intent, and `false` lets the key bubble to app shortcuts (Flutter
`Shortcuts`/`Actions` semantics). `TextField` declines code-editor commands (Find, Replace,
CommandPalette, Format, ...), so app shortcuts fire while a text field is focused.

### Added — `ThemeMode`: follow the system light/dark setting
`theme::ThemeMode { System, Light, Dark }` (default `System`, like Flutter's `ThemeMode.system`).
In `System` the app follows the platform brightness the shell reads from the window at startup
and on `WindowEvent::ThemeChanged` (`theme::set_platform_brightness`), falling back to light
when the platform reports none. New: `set_theme_mode`, `theme_mode`, `platform_brightness`,
`Brightness`. `set_theme` / `toggle_theme` pin an explicit `Light` / `Dark`; `set_design` keeps
the mode. Linux: winit reports no desktop color-scheme (X11: none; Wayland: only an app-set
override), so Linux apps start light until the app picks a mode.

**Changed:** an app that never calls `set_theme` / `toggle_theme` now starts dark on a
macOS / Windows / web system set to dark. **Migration:** call `set_theme_mode(ThemeMode::Light)`
at startup to keep the previous always-light behaviour.

### Changed — design languages: `Compact` is now `Default`
`DesignLanguage::Compact` is renamed `DesignLanguage::Default` (still the default) and the
languages are ordered `Default`, `Material`, `Tailwind`. `Theme::compact()` is removed: use
`Theme::default()` (`Theme` now implements `Default`) or `Theme::light()`. **Migration:** replace
`DesignLanguage::Compact` with `DesignLanguage::Default` and `Theme::compact()` with
`Theme::default()`.

### Changed — wgpu is the default renderer (and the only one)
Pebbles renders with its own wgpu renderer (`pebbles-gpu`) on every platform, with a WebGL2
fallback on the web. The previous hybrid backend and the renderer-selection cargo features
are gone, and so is every dependency of the previous renderer and text stack.

**Migration:** apps on default features need nothing. Apps scaffolded before this change:
delete the backend lines from `[features]` (the renderer-selection entries) and depend on
`pebbles` with default features (drop `default-features = false`). The `--renderer` flag of
`pebbles run/build/create` is removed (see Removed above). `CaptureError::Backend`
is removed (it only reported the deleted capture path).

### Removed — the deprecated `--renderer` flag
`pebbles run`, `build` and `create` no longer accept `-r` / `--renderer` / `--backend`: they are
now unknown options and the command fails. The guard that rejected render-backend feature keys
in an app's `[features]` is gone too (cargo reports those itself).

**Migration:** delete the flag from scripts.

### Changed — text stack: cosmic-text
Text now shapes and lays out with cosmic-text 0.19 on every backend; carets, selection, hit-testing and keyboard motion run on Pebbles' own geometry over the new `TextLayout`.

**Changed**
- `TextEnv::new()` no longer scans system fonts (bundled + `App::font` faces only, identical on every OS); use `TextEnv::with_system_fonts` for OS fonts.
- Generic families map to bundled families everywhere: `monospace` → JetBrains Mono, `serif` → Lora, `sans-serif` / `system-ui` → Inter.
- A TAB is a space-advance tab stop (`ParagraphStyle::tab_width`, default 1 = one monospace column), not a `.notdef` box.
- A wrap-width change relayouts without reshaping; shaped words are cached across lines.
- Baselines and line tops are fractional (no longer pixel-snapped from y = −1); CRLF and U+0085 are single paragraph breaks; a grapheme cluster is one caret unit; Up/Down past the first/last line go to the text start/end; double-clicking whitespace selects the whitespace.
- The IME candidate window follows the caret of the focused text field.

**Added**
- `SystemFonts`, `TextEnv::{with_system_fonts, poll_fonts, layout_cache_len, font_generation, census}`, `TextLayout`, `TextCensus`, `text::Affinity`.
- `ParagraphStyle::tab_width`, `Text::tab_width`, `RichText::tab_width`.
- `text_edit::{caret_rect, set_ime_caret, clear_ime_caret, ime_caret}`.

**Breaking**
- The `TextEnv::fonts` / `TextEnv::layout` previous text-stack fields and `fonts::FontBlob` are removed.
- `text_edit::get` returns and `text_edit::store` takes `Rc<TextLayout>` (`text_edit::store_text` is a deprecated alias for one release).

**Migration:** code that needs OS fonts builds its `TextEnv` with `TextEnv::with_system_fonts(SystemFonts::Background)` (the runner already does; capture uses `Blocking`); code that read the previous text-stack fields or `fonts::FontBlob` uses the `TextEnv` methods listed under **Added** (`register_font` for runtime fonts).

### Added — layer effects (wgpu renderer)
wgpu renderer: blur, backdrop filter, color matrix, dilate/erode and perspective layers (`Painter::push_effect_layer`, `push_backdrop_filter`, `push_projected_layer`; `Transform::matrix4`).

### Added — image brushes (wgpu renderer)
wgpu renderer: image brushes on fills and strokes (extend, quality, alpha, brush transform), and image-brush text.

### Added — gradients (wgpu renderer)
wgpu renderer: linear, radial, two-point conical and sweep gradients with Pad/Repeat/Reflect and all interpolation color spaces (dithered like Flutter; gradient text drawn from outlines).

### Added — blend modes (wgpu renderer)
wgpu renderer: all blend modes (16 mix × 14 compose) render, incl. ColorFiltered and ShaderMask.

### Fixed — exact clips (wgpu renderer)
wgpu renderer: rounded-rect, circle, ellipse and path clips (nested) now clip exactly.

### Fixed — exact group opacity (wgpu renderer)
wgpu renderer: Opacity is exact (no double blending of overlapping children); Opacity(0) draws nothing.

### Added — `capture::OffscreenCapture`
A reusable headless renderer (one device for many frames/windows) with typed `CaptureError`s;
`capture_rgba`/`capture_png` now use it. Capture works under every render backend.

### Removed — the classic GPU-compute backend
The opt-in GPU-compute render backend is gone (its Cargo feature on every crate, its host, and
the matching `pebbles run/build/create --renderer` value). The hybrid backend stays the default
while the first-party `wgpu` renderer completes its gates. **Migration:** drop that feature and
`--renderer` value (use the default, or `--renderer wgpu` to try the new renderer); in apps
scaffolded by `pebbles create`, delete its line from `[features]`.

### Changed — bundled icon set: Lucide → Tabler (outline + filled)
The default icon set is now **Tabler Icons** (MIT), replacing Lucide. Tabler is more
complete and ships **two styles**: ~5100 **outline** glyphs at the `tabler` module root
(`tabler::CAMERA`) and ~1050 **filled** solids under `tabler::filled`
(`tabler::filled::CAMERA`) — the same `IconData` model (both 24-unit viewbox, stroke 2 /
solid). `IconKind`'s named handles now resolve to Tabler glyphs. Generated by the new
`scripts/gen-tabler.mjs` from `@tabler/icons`' node JSON; the old `lucide` module and
`gen-lucide.mjs` are removed. **Migration:** `lucide::X` → `tabler::X` (most names are
identical; a handful renamed, e.g. `TRIANGLE_ALERT`→`ALERT_TRIANGLE`,
`CHEVRONS_UP_DOWN`→`SELECTOR`, `INFO`→`INFO_CIRCLE`, `DOLLAR_SIGN`→`CURRENCY_DOLLAR`).
NOTICE updated to the Tabler MIT license. Every generated path is validated against
kurbo's SVG parser (`all_tabler_paths_parse`).

### Added — full router feature set (SolidJS Router parity, Rust-applicable)
On top of the existing history + URL-sync + path/query core, the router now has every
Rust-applicable `@solidjs/router` capability. In `pebbles-core/src/router.rs`:
**relative navigation** (`./x` / `../x` resolve against the current path; `navigate` /
`replace` now return `bool`), **query setters** (`set_query` / `remove_query` /
`update_query`, in place), **guards + redirects + navigation blocking**
(`add_guard`/`remove_guard` → `NavGuard::{Allow, Redirect, Block}`, consulted on
navigate/replace and in-memory back/forward), **title per route** (`set_title`/`title`),
an **`on_route_change`** hook, and **scroll restoration** (`save_scroll`/`saved_scroll`
per history entry, wired by `use_scroll_restoration`) plus **focus-on-navigation**
(`use_route_focus`). In the routing widgets
(`components/navigation/routing.rs`): **nested routes / outlets** (`RouteView::nest` +
`outlet()`), an active-aware **`link`** (`<A>`), **`redirect`** (`<Navigate>`),
**`use_match`** (`useMatch`), **typed params** (`RouteParams::get_as::<T>`),
**`*wildcard`** catch-all segments, and **route transitions** (`RouteView::transition`,
a path-keyed cross-fade). The shell applies the route title to the main window
(`app/runner/windows.rs`, winit `set_title` → OS title / `document.title`). Excluded by
design: SSR/form `action`/`cache`, `<HashRouter>`/`base`, and lazy route code-splitting.

### Added — offscreen capture
Render any widget tree to a PNG or raw RGBA with no window, via
`pebbles_shell::capture::{capture_png, capture_rgba}` — the export primitive for
chart/report export, server-side rendering and golden-image tests. Animations settle to
their final (reduced-motion) frame first, so entry/transition tweens don't leave a
half-drawn capture. Desktop + the default hybrid backend only (it needs an
offscreen GPU device); it shares the hybrid GPU host's render path, so image content in
the captured tree rasterizes correctly.

### Added — SolidJS-parity state primitives (Rust-applicable set)
The reactive capabilities Solid has that make sense for a Rust framework, each new,
tested, and in the prelude. In `pebbles-core` reactivity:
**`on_mount(f)`** (one-shot mount setup), **`create_selector(source)`**
(`selector(key) -> bool` via a per-key memo equality-cut, so changing the selection
only re-renders the losing and gaining rows), and **`create_unique_id()`** (stable
across re-renders). In `pebbles-widgets` a new `control/` group adds SolidJS-style
control flow: **`for_each(items, key, view)`** (`<For>` — keyed children preserving
element state across list changes), **`suspense(loading, fallback, content)`**
(`<Suspense>` — explicit-predicate form that coordinates any number of `Resource`s),
and **`error_boundary(content, fallback)`** (`<ErrorBoundary>`). `<Show>`/`<Switch>`
are Rust's own `if`/`match`; `createMutable` / `reconcile` (fine-grained proxy-store
idioms) don't apply to the coarse `Store`.

Completing the set, two that needed deeper work: **`create_root(|dispose| …)`**
(`createRoot` — a detached ownership scope that collects every signal/memo/effect/
cleanup made inside it and frees them together via `RootDisposer`), and a
**render-time `error_boundary`** — the reconciler now runs every component render under
a panic guard that routes a caught panic to the nearest `ErrorBoundaryHandle` in the
render-time context (the boundary re-renders to its fallback; `reset` retries). With no
boundary in scope a panic propagates exactly as before. This makes `error_boundary`
catch both build-time and descendant-render panics.

### Changed — module organization (no public-API change)
`pebbles-widgets/src/widgets/` (35 flat files) is now grouped by concern —
`layout/`, `animation/`, `interaction/`, `scrolling/`, `painting/`, `text/` — with
genuine singletons (`view`, `media`, `semantics`, `keyed`, `probe`, `spinner`,
`stream_builder`) left loose. `pebbles-core` gains `input/`
(focus, keyboard, key, shortcuts, scroll), re-exported to the crate root so
`pebbles_core::focus` etc. are unchanged. Public paths are byte-identical
(`pebbles_widgets::<Item>` / `pebbles_core::<module>`); this is a file-tree move
only. [ARCHITECTURE.md](ARCHITECTURE.md) documents the "earn the folder / `mod.rs`
front door" organizing rule. The reactive core and core's root vocabulary
(`widget`/`element`/`component`/`context`) were deliberately left as-is.

### Added — a real router with browser-URL sync
`pebbles_core::router` is a history stack of `Location`s (path + parsed `?query`)
with `navigate` / `replace` / `back` / `forward`, driven by a global reactive signal
so any component that reads `location()` / `path()` / `query()` re-renders on
navigation. **One model, every platform:** desktop keeps it purely
in-memory (no URL); on **web** the shell installs a `UrlSync` bridge so the same
navigation mirrors to the browser — deep-linkable URLs, working Back/Forward, and
`popstate` fed back in — with the history `index` carried in `history.state` so it
stays authoritative (a `RouteChanged` user-event wakes the loop to re-render). Query
values round-trip through the URL; the core never touches `web-sys` (the shell owns
the browser).

At the widget layer, `RouteView` now takes **path-parameter** patterns via
`param_route("/user/:id", |p| ..)`: `:name` segments are captured into a
`RouteParams` the builder receives (`p.get("id")`), while `route(name, ..)` keeps its
exact-match behavior unchanged. Patterns and exact routes share one first-match-wins
order (register a literal before its pattern to win); segment splitting normalizes
leading/trailing slashes. Point a `RouteView` at `router::path()` and the browser URL
drives which page — with its values — renders. This is the "pass values through the
route" half of the router; query values come from `router::query(..)`.

### Fixed — scoped context (theme override / focus scope) lost on an independent re-render
A widget inside a `theme_override` that re-rendered on its OWN signal (hover, press,
focus) reverted to the global theme — e.g. a Material/Tailwind button snapping back
to the default look on hover — because render-time context lived only on a transient
stack that a top-down render builds, absent when a single component re-renders alone.
Contexts a component provides are now also kept persistently per-component, and the
reconciler restores the ancestor chain's contexts before an independent re-render, so
`consume_context` resolves identically either way. Regression-tested
(`tests/suite/context_scope.rs`).

### Added — base design languages (Compact / Tailwind / Material)
A single switch reshapes the whole catalog, like Flutter's Material vs Cupertino.
`Theme` gained a base [`DesignLanguage`] — **`Compact`** (the new default: flat,
square, dense — for desktop / power-user tools), **`Tailwind`** (the original
shadcn-inspired look), and **`Material`** (Material 3: rounded, roomy, elevated).
It seeds shape/density/elevation tokens
(`radius` + `radius_sm/md`, `spacing`, `control_pad_x/y`, `control_height`,
`border_width`, `elevation`, `density`) plus helpers (`design(lang)`, `pad()`,
`elevation_shadow()`, `Theme::compact()/tailwind()/material()`). Colors stay
orthogonal and every token — and every per-component setter — stays overridable:
pick a base, then customize. The whole catalog reads the tokens for its radius /
height / padding / border / lift — every input, select, menu, tab, nav item,
list/table row, dialog, sheet, toast, card, etc. — so a switch re-skins the entire
UI with **no structural change**. Controls share one `control_height`, so a form
row (input · select · button) is uniform, and Compact makes everything short,
square and dense (DBeaver-style) for productivity apps — even **pill** elements
(badges, chips, progress bars) go rectangular in Compact and stay fully rounded in
Tailwind/Material via the new `pill()` helper, while genuinely circular shapes
(switch thumb, avatar, radio dot) stay round in every design. `pad()` scales
interior padding by `density`; `set_design(lang)` is the one-liner a developer sets to pick
the base look. `toggle_theme()` preserves the active design. **Note:** the default
look is now Compact; pick `Theme::tailwind()` for the previous default.

### Fixed — scroll physics trembled (now standardized)
Scrolling shook/oscillated: `RenderScroll` eased the offset with a stiff
second-order spring integrated by Euler at wall-clock `dt`, and a fling advanced a
`target` the spring *chased* — a coupled, dt-sensitive system that micro-oscillates.
Replaced with the model browsers/Flutter use: **first-order exponential smoothing**
(`offset += (target−offset)·(1−e^(−√stiffness·dt))`) for wheel/keyboard/settle/
overscroll — monotone, so it cannot overshoot — and **analytic friction**
(`v(t)=v₀·e^(−r·t)`, exact per-frame integral) for flings, applied straight to the
offset. Both are closed-form ⇒ **frame-rate independent** (identical glide at
60/120/144 Hz). `ScrollPhysics { stiffness, friction }` keep their tuning
(reinterpreted as rates). Regression-tested for monotone, no-overshoot, dt-exact
glide under jittery frame times (`objects/scroll.rs` tests).

### Added — text selection + keyboard link traversal primitives
`RichText`/`RenderParagraph` gained the primitives the ecosystem widgets needed:
`on_link_hover` (link hover reporting), `selectable`/`selectable_in` + a
`SelectionGroup` for **cross-block** drag-select-and-copy (paint via the text layout
`Selection`, point→byte hit-testing through `text_edit`), and `keyboard_nav` + a
`RenderParagraph` keyboard-focus ring for **Tab/arrow link traversal**. All
additive; existing `text_rich` usage is unchanged.

### Fixed — tapping inside a sheet/dialog dismissed it
A tap inside a `sheet` or `dialog` panel (e.g. focusing a text field) fell through
to the dismiss **scrim** behind it and closed the modal — the shell fires a tap on
the topmost listener under the point, and the panel didn't consume it. The panel
now wraps its surface in a tap-consuming `GestureDetector` (Flutter's modal content
absorbs pointer events); only a tap on the scrim *outside* the panel dismisses.
Regression-tested (`tests/suite/sheet_dismiss.rs`).

### Fixed / Changed — starter examples reworked
The starter examples (`counter`, `todo`, `temperature`, `stopwatch`) were made
actually-working, prettier (themed cards), and reorganized as teaching codebases:

- **Bug fixes:** text inputs now use the **controlled** `.bind(signal)` (the old
  `.value()` is initial-text-only, so the todo couldn't clear and the temperature
  fields didn't sync); the stopwatch now counts **real** elapsed time — a
  `create_effect` subscribed to a frame ticker accumulates `animation::now()`
  deltas into `elapsed` (the old one read `create_loop`'s `0..1` phase — not a
  clock — and never even subscribed, so it stayed frozen).
- **Reactivity toolkit demonstrated (Solid-inspired):** the counter now shows a
  `create_memo` (cached derived) and a `create_effect` (side effect), with a
  `createSignal`/`createMemo`/`createEffect`/`onCleanup`/`createStore`/`untrack`
  → Pebbles mapping in its module doc; the stopwatch shows `create_effect` +
  `create_memo` in anger.
- **Structure:** `counter` demonstrates a **global state manager** (a `state`
  module: app-scoped signal + actions); `todo` is a **multi-file** app with a
  `store` (state manager) and a `components/` folder (input / item / list / toolbar),
  including filter tabs; `temperature`/`stopwatch` are clean, componentized
  single-files. All heavily commented so the codebase reads as a how-to.

### Added — showcase sample apps
Two larger structural samples alongside the starters (counter/todo/temperature/
stopwatch), each a single-file `examples/` app:

- **`desktop`** — a desktop dashboard: a collapsible `SideNav` rail + top bar +
  content (stat cards, recent-activity list).
- **`landing`** — a scrolling marketing landing page (hero / features / code /
  footer) — a preview of building a site *in Pebbles*.

### Changed — the gallery moved to its own repo
The full interactive **gallery / showcase** (every widget, live) moved out of
`examples/gallery` into [`pebbles-hq/pebbles-docs`](https://github.com/pebbles-hq/pebbles-docs) (originally `pebbles-landing`, since renamed),
which backs the landing site's learn/docs section. The framework repo now keeps
only small starter examples — `counter`, `todo`, `temperature`, `stopwatch` — the
quick "how easy is it" set. The gallery depends on `pebbles` by git, so it builds
standalone. The full route-hopping navigation soak went with it; a **slim in-repo
lifecycle leak-soak** (`crates/pebbles-widgets/tests/suite/lifecycle_soak.rs`)
keeps the leak tripwire in this repo's CI (mounts/unmounts a representative widget
set + overlay/passive layers, asserts every registry returns to baseline).

### Added — Flutter parity: scroll notifications, list body, list tiles, sheets
A batch of buildable-now Flutter-parity widgets:

- **`pressable` / `ink_well` / `ink_response` / `ink`** (Flutter's InkWell /
  InkResponse / Ink) — one engine that makes any widget a tappable region with
  hover/press tint, focus ring, pointer cursor, keyboard activation and Button
  semantics. `ink_well` is the rectangular alias, `ink_response` a circular
  highlight, `ink` the decorated surface the tint draws over. The Material
  **ripple** stays decided-out — feedback is a shadcn state tint, not a splash.
- **`nested_scroll_view`** (NestedScrollView) — a header over a scrolling body:
  scroll-away (header + body share one scroll position) or `.pinned(true)` (fixed
  header, body scrolls beneath). The sliver-style collapse-then-scroll stays
  `CollapsingHeader`/`StickyList`.
- **`ScrollNotification` + `scroll_view(..).on_scroll(cb)`** — a scroll view's
  notification callback carrying live `ScrollMetrics` (pixels / max / viewport /
  fraction) and Start/Update/End/Overscroll events. Pebbles' direct, reactive
  equivalent of Flutter's `NotificationListener<ScrollNotification>`.
- **`list_body`** (ListBody) — sequential children along an axis, each at its
  natural extent, stretched on the cross axis; `.horizontal()`/`.reverse()`.
- **`checkbox_list_tile` / `radio_list_tile` / `switch_list_tile`** — a ListTile
  with a trailing selection control where the whole row is the tap target.
- **`draggable_scrollable_sheet`** — a bottom-anchored panel sized as a fraction
  of the available space; drag the top handle to resize between `.min`/`.max`
  (snapping to `.snap` stops), with a scrollable body.
- **`Scaffold::drawer` / `end_drawer`** (+ `open_drawer`/`open_end_drawer` and the
  `drawer_button()` hamburger) and **`Scaffold::bottom_sheet`** (a persistent,
  non-modal panel above the bottom bar).
- **`fade_in_image`** (FadeInImage) — shows a placeholder, then cross-fades in the
  loaded network image; `.fade(secs)` (`image-view` feature).
- **Window-inset & system hooks** (framework side; the shell drives them):
  `Scaffold::resize_to_avoid_bottom_inset` lifts the shell above a bottom inset by
  a now-reactive `MediaQuery.view_insets` (`set_view_insets`/`set_safe_area_padding`/
  `set_device_pixel_ratio`/`set_text_scale`); `pop_scope` + `dispatch_back` intercept
  a system Back request (Flutter's `PopScope`); `set_system_ui_overlay_style`
  (`SystemUiOverlayStyle`) requests status/nav-bar styling (Flutter's `SystemChrome`).
  All desktop-tested.
- **`default_text_style` / `animated_default_text_style`** (DefaultTextStyle) — an
  ambient text style for a subtree. A descendant `Text` inherits each property it
  didn't set explicitly; nested providers compose; the animated variant eases font
  size / line height / weight / letter spacing / color toward the target. (`Text`
  now resolves its style against the inherited one in `create_render_object` —
  render-time contexts are live there.)

### Added — `pebbles create` templates
The CLI's scaffolding is now template-driven, matching how Flutter organizes
`flutter create`: templates are real files under
`crates/pebbles-cli/templates/<kind>/`, embedded with `include_str!` (so the CLI
keeps its deliberate zero-dependency property) and rendered through a small
`{{name}}` / `{{name_snake}}` / `{{dep.<crate>}}` substituter.

- `pebbles create --template app` (default) — a runnable desktop app.
- `pebbles create --template widget` — a reusable **widget package**: library +
  runnable example + headless `pebbles-testing` tests, in the shape
  `pebbles-markdown` established. It also teaches the conventions by example:
  lowercase constructor functions, public-API-only dependencies, theme-driven
  colors.
- `pebbles create --list` shows the templates.
- `new` remains an alias for `create`.

### Fixed — generated projects are portable
`pebbles create` defaulted to a `path` dependency pointing at the CLI author's
own Pebbles checkout, so a generated project only built on that machine. It now
defaults to the git dependency; `--path` is the opt-in for framework
development, and it fails up front with a clear message if that checkout is
gone (rather than emitting a manifest cargo cannot resolve).


### Changed — workspace organization pass
Structural only; no behavior change and the public API is unchanged (verified by
building the external `pebbles-markdown` consumer against it untouched).
- **New `pebbles-testing` crate** — the headless harness (`Harness::new()`,
  `mount`, `frame`/`draw`, `settle`/`tick`, `click`/`key`/`scroll`/`drag`, and
  tree queries), plus free `frame(..)`/`draw_frame(..)` for tests that own their
  `Ui`. The frame pipeline now lives in one crate instead of being copied into
  56 test files (13 of which each redefined the same `frame` helper); `draw()`
  also runs the corrective-relayout settle so tests can't assert on unsettled
  geometry.
- **`pebbles-widgets` regrouped**: the 14 loose root files became `design/`
  (theme, style, modifiers, fonts, text direction), `services/` (overlay,
  dialog, sheet, toast, global menu) and `platform/` (window, native menu);
  `image_view` moved into `components/display/`. All modules are re-exported
  flat, so `pebbles_widgets::theme`, `::overlay`, … are unchanged.
- **New `pebbles::hooks`** — every hook in one documented index. This closed a
  real gap: 9 public hooks were unreachable from the prelude (`create_cleanup`,
  `create_loop`, `create_loop_while`, `create_memo_with`, `create_root_signal`,
  `on`, `on_defer`, `create_resource_future`, `use_carousel_controller`). The
  umbrella now also forwards the `tokio` feature it never exposed.
- `pebbles-core`: `reactive.rs`/`reactive_bench.rs`/`reactive_stats.rs` →
  `reactive/{mod,bench,stats}.rs` (`reactive_stats` keeps its public path).
- `pebbles-render`: `src/tests.rs` → `tests/render.rs`, driven through the public
  API. Added `LineTable::{line_is_materialized, line_height, line_top}` so the
  tests query state instead of reaching into private fields.
- `components/input/fields.rs` → `date_field.rs` (it only held the date field and
  sat confusingly beside `field.rs`).


### Changed — Markdown moved to its own package (the ecosystem model)
The Obsidian-style Markdown reader/editor left the catalog and now ships as a
separate crate, [`pebbles-markdown`](https://github.com/pebbles-hq/pebbles-markdown)
— the reference example of a **third-party Pebbles widget package**. It depends
on the catalog through Pebbles' public API only; the catalog does not depend on
it. Removed from this repo: the
`markdown` feature on `pebbles-widgets` and `pebbles` (and the optional
`pulldown-cmark` dep), the `markdown`/`markdown_editor`/`MarkdownStyle`/… exports,
the gallery's Markdown screen + nav route, and the markdown test suites (they
moved to the new crate intact). Apps that want Markdown add `pebbles-markdown`
alongside `pebbles`.

This makes the ecosystem story concrete: a widget can live and be maintained
outside the framework as an ordinary crate. The public API supports both
composite widgets (compose the catalog, as markdown does) and genuinely new
low-level widgets (implement `pebbles_render::RenderObject` + `render_widget!`) —
all reachable from `pebbles::prelude`.


### Fixed — the Markdown reader survives any input (no more freeze on non-ASCII code)
A fenced code block containing ANY non-ASCII character — an accented identifier
(`let café = 1`), an em-dash, an arrow, a smart quote, an emoji, CJK — froze the
whole view. The syntax highlighter walked the line by raw bytes but decided
token starts from `byte as char`, so a UTF-8 lead byte read as an ASCII "letter"
its ASCII-only inner loop never consumed: the cursor stopped advancing and spun
forever (or sliced mid-character and panicked). The highlighter now advances by
whole characters and slices only at char boundaries, so it always terminates and
reproduces the source verbatim; non-ASCII words render as plain text — the
Obsidian contract of showing anything it can't classify as regular text rather
than crashing. Hardened alongside: the ordered-list marker uses a saturating add.
Covered by highlighter round-trip unit tests (accents/CJK/emoji/em-dash/open
block comment) and an end-to-end suite that mounts + paints 20 malformed
documents (unclosed fences, ragged tables, broken links/images, control chars,
raw HTML) with zero panics.


### Performance — windowed COLD build: a huge editor mounts in O(window)
The last unbounded editing cost is gone: opening a huge document used to shape
every source line once (~3 s debug at 1.5 MB). Past 256 lines the field's line
table now builds **lazily** — lines hold byte ranges and height *estimates*, and
a line shapes on first **visibility**: paint (which now carries the window's
text environment) materializes the visible window as it scrolls into view, and
layout keeps a window around the caret shaped so motion, caret paint and
scroll-to-caret always resolve against real geometry. Measured heights replace
estimates and schedule a corrective relayout that settles in a frame or two
(the same estimate-then-measure loop the virtualized lists use); an unwrapped
line's estimate is already exact, so plain text never corrects at all. Caret
motion onto a line that has never shaped falls back to char-boundary-safe
arithmetic — approximate, panic-free, and unreachable in normal use. Small
fields (≤ 256 lines) keep the eager exact path unchanged. Measured (debug): a
6,000-line `text_area` cold-mounts in **9.9 ms shaping 69 lines** (previously
all 6,000); a keystroke at 3,000 lines still shapes exactly one line; the
1.5 MB gallery screen's worst mount frame drops to ~206 ms, dominated by
parsing, with editor shaping O(window).

### Tooling — headless two-window IPC demo capture
`GALLERY_CAPTURE=<dir> cargo run -p gallery --release` renders the real
Windows & IPC screen and its secondary counter window off-screen — two `Ui`s
sharing one runtime — driving the actual shared signal + typed channel and
rasterizing each window through the previous renderer to a texture it reads back to raw RGBA
(no screenshot tool or display server). `demo/build_demo.py` composites the
looping GIF + screenshot strip (committed under `demo/`, embedded in the
README). Captures exact rendered pixels, reproducible in CI.

### Reliability — synthetic device-loss soak (opt-in)
`PEBBLES_SYNTH_GPU_LOSS=N` (debug tool) poisons the GPU error counter every N
frames, driving the real recovery path end to end — fresh instance/adapter/
device, every surface and renderer rebuilt. Soaked live under a huge-document
input storm: 7 injected losses, 6 full-stack resets, 24,000 storm steps, zero
panics or lost frames beyond the reset itself.

### API — one call-site convention: lowercase constructor fns (D10)
Every widget is now constructed by a snake_case function; PascalCase names appear
only in type positions. Added `container()`, `padding(..)`, `expanded(..)`,
`flexible(..)`, `opacity(..)`, `clip_rrect(..)`, `positioned(..)`, `align(..)`,
`gesture_detector(..)`, `scroll_view(..)`, `constrained_box(..)`,
`colored_box(..)` — one-line wrappers over the (still public) `Type::new` core
layer — and swept the gallery, tests, README, and WIDGETS.md examples to the fn
forms. Named-variant constructors stay on their types (`ListView::builder`,
`SingleChildScrollView::horizontal`, `ImageView::asset/network`,
`Positioned::fill`), mirroring Flutter's named constructors. Also fixed:
`RichText`/`TextSpan`/`span`/`text_rich`/`RepaintBoundary` are now exported from
the crate root and the prelude. Purely additive — no behavior change.

### Performance — top-notch reactivity (lazy memos + allocation-free writes)
The signal runtime keeps its best-in-class handle (a `Copy` slotmap id — no
`Arc`, no borrow footgun) and glitch-free two-phase flush, and sharpens the rest:
- **Allocation-free writes.** `set`/`update` reuse the value box in place (no
  `Box::new` per write), and the scheduler drains subscribers through recycled
  scratch buffers (no `Vec` per write). A steady-state write allocates nothing.
- **Lazy push-pull memos (three-color).** A write to an input now flips flags and
  computes nothing; a memo recomputes only when something rendered pulls it, and a
  memo nothing reads this frame doesn't recompute at all (a 100-deep unread chain:
  0 recomputes, was 100). The equality cut and glitch-freedom are preserved —
  demanded memos settle before components render, so a recompute that lands on the
  same value never wakes readers, and a leaf never sees a half-updated graph.
- **New API.** `create_memo_with(f, equals)` — a memo with a custom equality
  policy (e.g. `Rc::ptr_eq` to cut without a deep compare; drops the `PartialEq`
  bound). `on(deps, f)` / `on_defer(deps, f)` — explicit-dependency effects
  (track `deps`, run the body untracked; `on_defer` skips the mount run).
  `Store::select_memo` is now a field-scoped lazy selector for free.
- **Instrumentation.** `pebbles-core::reactive_stats` counters
  (`PEBBLES_REACTIVE_STATS=1`) + a headless reactive stress harness; a memo
  census so a leaked lazy node is caught by the navigation soak.

### Performance — per-LINE text editing (the line table)
Multi-line fields now shape **one layout per source line** through the window's
shaped-text cache instead of one layout for the whole document:
- **A keystroke shapes exactly the line it touched** — the other lines are cache
  hits (tested at 3000 lines: one edit = one shape). A caret blink re-uses the
  whole table untouched (Rc-identity tested).
- Caret motion, word motion, Home/End, Up/Down, click/drag-select and
  double-click word-select all run the text layout WITHIN the line's layout (BiDi,
  graphemes, and wrapped visual lines inside a source line stay correct) and hop
  source lines at the boundaries. The public `text_edit` API is unchanged — the
  widget layer needed zero edits.
- Selection highlights, the IME preedit underline, and the caret render per
  line, windowed to the visible rect like everything else.
- Empty lines shape a placeholder space for caret/selection geometry; offsets
  clamp so the fake glyph is unreachable. Single-line fields, passwords, and the
  placeholder keep the single-layout path.
- `EditableText` updates assign props field-by-field instead of replacing the
  render object — internal caches now survive every keystroke/blink.

### Performance — the editor joins viewport-bounded rendering
- `RenderTextField` shapes through the window's shaped-text cache: caret blinks,
  focus flips, selection moves, and unrelated rebuilds re-layout the field with
  **zero re-shaping** (a blink used to re-shape the whole document at 2 Hz);
  only a real text/style/width change shapes.
- The field's paint is windowed like paragraphs (line-level y-culling, per-run
  x-culling, selection rects culled): a huge source encodes only the visible
  window of glyphs.
- `markdown_editor` Split mode: the preview follows the source through a ~150 ms
  id-keyed debounce (`set_timeout` replace-on-reregister) — typing never races
  the parser; checkbox toggles in the debounced preview still rewrite the REAL
  source. Fixed-string `markdown(..)` sources parse through a small
  content-keyed cache.

Verified live on the ~1.5 MB stress document: 50 s input storm = 430 frames,
zero GPU errors/resets, encode ≤ 1.8 ms; 15 s idle = 2 frames then silence.
(Per-LINE shaping landed next — see the line-table entry above — and the cold
mount joined it with the windowed cold build.)

### Performance — viewport-bounded rendering (the "huge document" work)
Frame cost now tracks what is **in the user's line of sight**, never the size of
the content. Landed as one coordinated set:
- **Viewport culling at the paint chokepoint.** Nothing outside the visible
  window (narrowed by every clipping ancestor) is encoded into the scene; each
  subtree is judged by a post-layout *paint rect* (own bounds ∪ children, shadow
  reach included, capped at clipping viewports), so out-of-rect ink still bleeds
  in correctly. Paragraphs additionally cull per LINE (y) and per glyph run (x) —
  a single pathological block can't smuggle the document back in.
- **Scrolling is paint, not layout.** Wheel, spring ticks, content drags, Home/
  End, and scrollbar drags re-position the clipped content and request paint;
  a fling frame runs ZERO layout. Clean subtrees also early-out of layout under
  byte-identical constraints, so local changes are O(dirty path), not O(tree).
- **Rich text spans: one block = ONE shaped layout.** `text_rich(spans)` /
  `TextSpan` push per-range styles through the text layout's ranged builder — the
  markdown reader stopped building a widget per word (and per code token). Real
  spaces, real newlines, engine-owned wrapping; underline/strikethrough
  decorations now actually paint; inline-code chips are range-box backgrounds;
  links resolve by laid-out geometry (a wrapped link is exactly as clickable as
  its glyphs).
- **Virtualized markdown reader.** `markdown(..).virtualized()` renders blocks
  through `ListView::builder_auto` with per-kind extent estimates: only
  line-of-sight blocks (± a 250 px cache margin, `ListView::cache_extent`) are
  BUILT, whatever the document size; the parse is memoized per source value.
- **Window-level shape cache + retained fragments.** Shaped layouts are shared
  through the `TextEnv` (content-keyed, generation-evicted): rebuilt paragraphs
  reuse shapes instead of re-running text layout. Every list item is a repaint
  boundary (`repaint_boundary(..)` for anything else): clean items re-APPEND a
  retained scene fragment each frame instead of re-encoding glyphs and paths.

Measured on the 167 KB stress cut (headless, debug): cold open 689 ms → 27 ms,
resident render nodes 26 442 → ~110, scroll-frame cost ~207 ms → sub-ms layout +
~2 ms encode, glyph runs per frame 23 817 → ~300. The gallery Markdown screen
gained a "Huge demo" button (`GALLERY_MD_HUGE=1`) generating a deterministic
~1.5 MB worst-case document, and `PEBBLES_FRAME_STATS=1` now prints the pipeline
counters (layouts/skips, painted/culled, glyph runs, fragments encoded/reused).

### Performance — skip layout on idle frames
`RenderTree::layout` used to run a full pass from the root **every frame**,
ignoring the `needs_layout` flags — so a blinking caret or a hover fade
re-laid-out the entire tree (tens of ms on a large document, every frame). It
now skips the whole pass when nothing is dirty and the window size is unchanged
(a structural change dirties the root; a resize changes the constraints — both
clear the skip). A large Markdown document that idled at ~5 fps (100 ms+ layout
per frame) now idles for free (0 ms layout on unchanged frames). Framework-wide,
not Markdown-specific. (Note: editing a large doc still re-lays-out per keystroke
— incremental relayout + fewer render objects per paragraph are the next step.)

### Added — themeable syntax highlighting in Markdown code blocks
Fenced code blocks are now syntax-highlighted, Obsidian-style, with a small
dependency-free lexer (comments, strings, numbers, keywords, function-call
identifiers, punctuation) that handles the common languages — C-family `//`+`/* */`,
plus `#` (Python/Ruby/Bash/YAML/TOML) and `--` (SQL/Lua/Haskell) line comments.
- **Fully themeable**: `MarkdownStyle.syntax: SyntaxColors { keyword, string,
  comment, number, ident, punct }` — every token color is a plain `Color`, so a
  theme recolors the whole scheme. Default derives from the palette; the gallery's
  Serif/Compact themes ship warm and cool syntax palettes to show it off.
- Whitespace renders as non-breaking spaces so indentation is preserved (the text layout
  trims ordinary trailing whitespace). Tests cover token coloring + indentation.

### Fixed — Markdown View rendering (three separate bugs)
- **List/task text leaked into the next block**: a tight list emits item text as
  bare `Text` events (no `Paragraph`), so it was never flushed into the item and
  spilled into the following heading. Now flushed at item-end and nested-list start.
- **Words jammed together**: word-chunks relied on a trailing space for
  separation, but the text layout trims trailing whitespace — so `wrap` spacing now adds a
  real ~0.26em inter-word gap.

### Fixed — the markdown-screen crash, ROOT CAUSE (a non-finite layout size)
The real cause, found at last with the dev tooling: a widget on the markdown
screen laid out to **infinite height** (a `RenderDecoratedBox` sized `1×∞`). That
∞ became a NaN path coordinate that (a) corrupted the previous renderer's GPU glyph atlas —
surfacing as the recurring `Texture … is invalid` warning and blank/broken text —
and (b) hard-panics the previous CPU renderer (`assertion failed: !n.is_nan()`). It
was never the renderer or the markdown widget; it was one bad layout size.
- **The fix**: `layout_child` (the single chokepoint every node size passes
  through) now **clamps any non-finite (∞/NaN) size** to the finite max
  constraint, else 0. A layout bug degrades to a visual glitch instead of a
  GPU-atlas corruption or a crash. Verified: markdown renders cleanly on **both**
  the GPU and CPU renderers (0 glyph errors, 0 panics); a 90-second tour+storm
  burn-in over every screen (1 243 navigations) is clean, and the clamp fires
  only on the one genuinely-buggy widget — no false positives.
- **Kept visible**: in dev mode the clamp logs the offending widget by name
  (`clamped non-finite size on RenderDecoratedBox: 1×inf → 1×0 …`) and a
  `nan_report` tripwire scans each frame, so the underlying sizing bug can still
  be fixed properly.
- **Escape hatch**: `PEBBLES_CPU_RENDER=1` forces the CPU pipeline for GPU
  drivers with other issues (slower, but now crash-free on this content).

### Added — the `pebbles` developer CLI (`crates/pebbles-cli`)
Flutter-style tooling for a Rust desktop UI, dependency-free (std only):
- `pebbles new <name>` — scaffold a runnable app (Cargo.toml wired to the local
  pebbles checkout, a starter counter `main.rs`, `pebbles.toml`, `.gitignore`,
  README). `--git` uses a git dependency instead of a path.
- `pebbles run` — build, launch with dev diagnostics on (`PEBBLES_DEV=1`,
  `PEBBLES_LOG=debug`), stream the framework's logs **prettified/colorized by
  level and category**, and **hot-restart on every file save** (mtime-poll
  watch → rebuild → relaunch, ~sub-3s for a one-file change; verified). Flags:
  `-p/--package <name>` (also `--example`/`--bin`), `--watch <dir>` (repeatable),
  `--release`, `--no-reload`, `-q/--quiet`, `--log <level>`, `-- <app args>`.
- **Runs workspace samples**, not just scaffolded apps: `pebbles run -p gallery`
  from the repo root, or `cd examples/counter && pebbles run` (auto-detect). It
  finds the workspace root (`[workspace]`) so a member's binary is located in the
  shared `target/`, builds with `cargo build -p <name>`, and lists the available
  packages if you run it at the root with no `-p`. `--watch crates` hot-restarts
  a sample when you edit the framework itself.
  (Note: this is fast hot-*restart*, not state-preserving hot-reload — Rust has
  no VM to swap code in a live process; the runner is structured so a future
  hot-patch engine can slot in.)
- `pebbles doctor` — checks cargo/rustc, the pebbles source, and Vulkan.
- `cargo install --path crates/pebbles-cli` puts a `pebbles` binary on PATH.

### Added — step-by-step dev trace (see exactly what happened before an error)
In dev mode the log now reconstructs the full sequence of what the app did, so
when an error hits you can read the run-up (the click, the navigation, the
overlay that opened). At **debug** (the `pebbles run` default):
- **Input** — every pointer press/release logs the button, position, AND the
  widget it hit by name + element id (`pointer down Left at 512,300 → Button#42 › Text`);
  every key logs the key, modifiers, and which stage claimed it (editor /
  shortcut / focus-move / activate / scroll / unhandled).
- **Focus** — every focus change (`focus None → Some(ElementId(637v1))`).
- **Overlay** — every dropdown/menu/popover open and close, with size+position.
- **Layout** — overflow warnings; **Frame** — heartbeat + slow frames; **Gpu** —
  errors/resets; plus the app's own `Nav` logs.
At **trace** (`--log trace`): a per-stage breakdown for *every* frame
(rebuild/layout/encode/object-count), wheel events, and every texture-producing
paint (image / gradient ramp / shadow blur).
The panic hook still dumps the whole ring buffer, so a crash prints this entire
timeline leading up to it.

### Added — deep dev logging & Flutter-style overflow detection
- The diagnostic log moved from `pebbles-core` to **`pebbles-foundation`** (the
  lowest crate) so every layer — including the render engine below core — logs
  to one stream. `pebbles_core::log` stays valid (re-export). New `Layout` and
  `Perf` categories.
- **Overflow detection**: in dev mode, `Row`/`Column` that can't fit their
  children on a bounded main axis log a Flutter-style warning — *"Row overflowed
  by 280.0px on the horizontal axis (children need 400.0px, only 120.0px
  available; 2 children). Wrap it in a scroll view, use Expanded/Flexible, or
  shrink a child."* Throttled to once per ~3 s per unique overflow; off outside
  dev mode; no false positives across the gallery's 59 screens.
- `PEBBLES_DEV=1` (set by `pebbles run`) turns on the dev diagnostics and
  defaults the log to Debug.

### Fixed — the markdown-screen "black screen" (the real one)
The markdown screen froze to a black window. Root-caused with the new UI log
(below), which showed the frame loop stalling in exactly one place:
- **A blocking GPU barrier deadlocked the render thread.** An earlier "driver
  race" fix called `device.poll(Wait)` with no timeout between the previous renderer's pass
  and present. On this Intel/Vulkan setup that submission never signalled, so
  the main thread blocked forever → black window. Replaced with a non-blocking
  `poll(Poll)` (the swapchain + AutoVsync already pace frames).
- **Aggressive GPU-stack resets turned a harmless warning into a freeze.** The previous renderer
  0.10 emits a spurious per-frame `create_view` *validation* error for the
  markdown scene on this GPU — but the frame still renders correctly (measured
  125 fps straight through it). The shell was rebuilding the entire GPU stack
  (~3 s) on every such error, so it managed ~1 frame per 3 s: a frozen black
  screen. The uncaptured-error handler now distinguishes **non-fatal validation
  errors** (log, throttled; keep rendering) from **fatal device-lost/OOM
  errors** (rebuild the stack). Result: the markdown screen renders steadily
  (2 239 frames under an input storm, 0 resets, 0 fatal errors).
- Defensive: `RenderDecoratedBox` skips shadow/background/image draws for a
  zero/collapsed size (a 0-sized blur/image would make wgpu allocate an invalid
  texture), and bounded the secondary-window present the same way.

### Added — GUI diagnostic log (`pebbles_core::log`)
A timestamped, leveled, categorized event log for the whole stack with an
in-memory ring buffer. **This is what found every bug above.**
- Levels Trace…Error; categories Frame/Gpu/Input/Nav/Reactive/Overlay/Widget.
- `PEBBLES_LOG=1|trace|debug|info|warn|error` echoes to stderr;
  `PEBBLES_LOG_FILE=<path>` appends every record (flushed per line, so a hard
  freeze still leaves the last event on disk).
- The shell logs a **frame heartbeat** (every 120 frames + every slow frame),
  GPU errors/resets, and navigation; installs a **panic hook** that dumps the
  ring buffer so a crash always shows the run-up. Ring buffer is always on.

### Fixed — the "navigate while anything is in flight" crash family
Found with the new synthetic-input monkey (`PEBBLES_INPUT_STORM=1`, below):
navigating away from a screen while something it owned was still in flight
killed the whole app. Three instances of one class — a callback/handle
outliving its owner — plus a policy fix:
- **Scroll spring vs. navigation** (the reported markdown-screen crash): a
  wheel fling leaves a spring animating; unmounting the scroll view freed its
  `RenderId`; the next frame's `tick_scrolls` indexed the freed node and
  panicked ("invalid SlotMap key used"). Dead springs are now dropped;
  `mark_needs_layout`/`mark_needs_paint` tolerate stale ids; live content
  drags crossing an unmount are dropped the same way (scrollbar drags already
  were). Regression test: `springs_and_drags_survive_unmount_mid_flight`.
- **Pending timers vs. navigation**: hover-card show/close, submenu open/close
  and the explorer's expand-on-hold timers read component signals after their
  owner unmounted. New `Signal::try_peek()` (None after dispose — the read-side
  mirror of the already-safe `set`/`update`) is now used by every timer closure;
  `get`/`peek` on a disposed signal now panic with a message naming this exact
  bug class instead of "invalid SlotMap key used".
- **Open overlays vs. navigation**: a select/menu/picker panel lives in the
  global overlay and re-renders against its opener's signals — after the opener
  unmounted, that read panicked. `show_overlay_guarded(...)` records an
  aliveness probe; the shell GCs a dead overlay each frame AND the overlay host
  skips a mid-rebuild-pass corpse (the frame-start GC can't catch that
  ordering). All component-scoped openers converted: select, dropdown menu,
  context menu, menubar, combobox, multi-select, popover, date field, time
  field.
- **The frame loop can no longer panic on GPU trouble**: a render failure
  logs, bumps the error counter (scheduling the existing full GPU reset) and
  skips the frame instead of `.expect`-crashing the app; a missing renderer is
  recreated in place.

- **Overlay guard, third ordering** (found storming `grid-view`): the host can
  pass its aliveness check and the opener still unmount later in the SAME
  rebuild pass, before the panel child inflates. Panel content is now wrapped
  in a guard component that re-checks the probe at its own inflate/render time
  — the moment that matters.
- **The gallery tour never actually toured**: `install_tour()` ran on every
  `app()` re-render (every navigation), replacing the pending hop with a fresh
  index-0 chain — so `GALLERY_TOUR` visited screen #0 forever and earlier
  "all screens" burn-ins were false coverage. Now installed once per process,
  and every hop is logged (`gallery tour → <route>`) so burn-in output PROVES
  coverage.

### Changed
- `markdown_editor`'s source pane now **auto-grows with its content** (`lines`
  is the minimum, default 16) — like the rendered view, the widget always shows
  the full document and never scrolls internally; wrap it in a scroll area to
  box it. The widget remains chrome-free: modes come from your `mode_signal`,
  controls are yours to build.

### Added (dev tooling)
- `PEBBLES_INPUT_STORM=1` — a deterministic input monkey inside the shell:
  synthetic hovers, wheels, taps, double-taps, drags and key presses driven
  through the exact dispatch paths real input takes. Combine with the gallery's
  `GALLERY_TOUR=<ms>` for a full-app burn-in (this pairing found every crash
  above; the final run survived 92k+ events over 5 minutes, all screens).
  `pick_folder` resolves as "cancelled" under the storm so burn-ins stay
  unattended.

### Added
- Markdown reader + editor (feature `markdown`, GFM via pulldown-cmark):
  `markdown(text)` / `markdown().bind(signal)` renders headings, emphasis,
  strikethrough, inline + fenced code (JetBrains Mono), clickable links
  (`on_link`), nested quotes/lists, **task lists whose checkboxes rewrite the
  bound source** (`toggle_task` is public), tables, rules, and images (via
  `image-view`). `markdown_editor(signal)` adds Edit / Split-live-preview /
  Read modes driven by an app-owned mode signal. Fully themable via
  `MarkdownStyle` (theme-following defaults). Gallery screen included.
- File explorer refinement to VSCode parity: built-in right-click menus now
  work regardless of the global-menu switch (widget-specific always wins —
  previously the row's selection handler starved the menu, so it never
  opened); the VSCode keyboard set (arrows + Shift-extend, F2 rename, Delete,
  Mod+A select-all-visible, Escape clear) active only while the explorer has
  a selection; per-node customization (`FsNode::icon`/`FsNode::color`
  builders, `FileTree::insert_node`, public `FileTree::node_mut`,
  `FileExplorer::renaming()`).
- `create_shortcut_if` — conditional shortcut handlers that can decline a
  press (falls through to older registrations, then the shell's scroll
  fallback). Shortcut registrations are now owner-keyed: a re-rendering
  component overwrites its binding in place instead of leaking a registry
  entry per render.
- `ContextMenu::on_open` — a hook that runs just before the menu opens (e.g.
  sync selection to the clicked row).
- File explorer outside-control surface: a bindable `filter()` signal (wire
  any input; live pruning — matched folders keep their subtree, folders
  force-expand while filtering, keyboard navigation walks exactly the filtered
  rows), a focus row independent of the selection (`active_row()`, rendered
  as the ring; Mod+↑/↓ walks it without selecting, Mod+Space toggles it in —
  one-by-one keyboard multi-select), and programmatic control: public
  `reveal(id)` ("Reveal in Explorer"), `expand_all()`, `detach_folder()`.
  Range anchors (Shift-click / Shift-arrows) follow the focus row while it
  remains selected.
- File explorer icon themes: `FileExplorer::set_icon_theme(fn)` /
  `clear_icon_theme` / `resolved_icon` — a VSCode-style resolver mapping every
  node (+ open state) to any of the ~1800 bundled lucide glyphs and an
  optional color; per-node `FsNode::icon`/`color` overrides always win.
  `FsNode::icon` upgraded from `IconKind` to full `IconData`; open folders
  now default to the open-folder glyph; `detach_folder()` leaves filesystem
  mode. The gallery screen is a full configurator (theme dropdown, demo tree,
  per-node override showcase).
- File explorer selection is now clearly visible (the old 12% accent mix was
  imperceptible): selected rows use the full accent background with
  accent-foreground text, the ACTIVE row adds a focus ring, hover/drop-target/
  cut-dim states are distinct — the standard list state set.
- File explorer clipboard + standard rename UX: Mod+C/X/V copy/cut/paste
  (Cut moves on paste, Copy duplicates whole subtrees — on disk too in
  filesystem mode; cut rows render dimmed; Escape cancels), Cut/Copy/Paste in
  the context menus, Home/End row jumps, Mod+A works from idle. Renaming now
  opens PREFILLED with the current name and the stem selected (typing
  replaces, arrows edit in place); New File/Folder still start from an empty
  field. `TextField::select_range` — initial selection applied at mount.
- `untrack` — run a closure with dependency tracking suspended (Solid's
  `untrack`), exported from the prelude.

### Fixed
- **Text editing panicked on multi-byte characters** ("byte index … is not a
  char boundary"): the editor's anchor/focus byte offsets go stale whenever
  the bound value changes underneath it (a Markdown task toggle rewriting the
  source, any external `signal.set`), and clicks/motions resolved against a
  one-frame-old layout — the first slice then landed inside a multi-byte char
  (the demo doc's em dashes) and crashed the app. This was the remaining
  "Markdown screen crash" under real mouse use. Every offset is now snapped to
  a char boundary before slicing (edit application, motion resolution, drag
  selection, and the paint path). Proven by a new interaction-storm test:
  1,764 click/double-click/drag/type points across Edit/Split/Read over
  em-dash-laden content — plus a 75-second all-screens burn-in tour
  (GALLERY_TOUR=<ms>) with zero panics and zero GPU errors.
- **The GPU validation-error crash is root-caused and fixed.** On some
  Linux/Vulkan drivers (seen on RADV/Wayland), queueing the swapchain
  blit/present while the previous renderer's compute submission of the same frame is still
  in flight races inside the driver — surfacing as spurious, timing-dependent
  validation errors ("Texture/Buffer … is invalid"; any logging overhead made
  them vanish) that then poison the device, which is why heavy screens (the
  Markdown workbench) crashed and lighter ones didn't. The shell now waits the
  previous renderer's pass out (`device.poll(Wait)`) before touching the swapchain — one
  frame in flight, zero errors across every screen. The renderer itself is pristine
  upstream 0.10; no fork.
- GPU error recovery now resets the ENTIRE GPU stack — instance, adapter,
  device, all surfaces, all renderers (throttled to ~1/second): a lost device
  hands out invalid resources forever, so renderer-level rebuilds could never
  recover (observed as `Buffer 'scene' is invalid` on a fresh renderer).
  The event loop also wakes itself when the error count moves, so recovery
  runs even from an idle `Wait` state. Empirically: one recovered error at
  startup, zero repeats, zero panics.
- GPU error recovery now REBUILDS the poisoned state instead of merely
  skipping the frame: a failed resource could stay cached inside the previous renderer's
  renderer pool, erroring on every subsequent frame. The render loop watches
  the uncaptured-error count and recreates the renderer + surface target the
  moment it moves — one recovered error at startup, clean frames after.
- The shell no longer dies on a transient GPU validation error: some
  Linux/Vulkan driver startup races surface as ONE spurious wgpu validation
  error on an early frame, which wgpu's default handler turns into a process
  panic (seen as `Texture with '' label is invalid` when opening a heavy
  screen). Pebbles now installs an uncaptured-error handler per device that
  logs and skips the frame — the next frame renders normally; persistent
  errors keep logging so they stay visible.
- `use_bounds()` leaked one immortal root signal per component remount (the
  registry entry was dropped but never its arena slot, and headless runs never
  GC'd at all) — caught by the gallery's lifecycle soak. Bounds signals are
  now freed on unmount (`dispose_root_signal`), and the shell GC frees too.
- `create_memo` computed its initial value under the *calling component's*
  observer, accidentally subscribing the component to the memo's raw inputs —
  every input write re-rendered it, defeating the dedup (`Store::select_memo`
  inherited the bug). The initial compute now runs untracked; the memo's
  effect owns the input subscriptions.

### Changed
- Repository restructured to open-source conventions: consolidated the
  pebbles-widgets integration tests into a single harness
  (`tests/suite/`), split `RenderList` out of `objects/scroll.rs`, split
  `file_explorer.rs` into a module directory, added workspace lints, CI,
  `deny.toml`, `typos.toml`, `rustfmt.toml`, and this changelog.
- Split the two largest modules by concern: `pebbles-shell/src/app.rs` →
  `app.rs` (the `App` builder) + `app/runner/{mod,input,render,windows}.rs`,
  and `pebbles-core/src/element.rs` → `element/{mod,build,dispatch}.rs`.
- The image stack (`ImageView`, `image_from_bytes`/`image_from_path`) and the
  OS folder picker (`pick_folder`) are now **opt-in cargo features**
  (`image-view`, `file-dialogs`) on `pebbles-widgets`, forwarded by the
  umbrella crate — a default Pebbles app no longer links image codecs, an
  HTTP client, or rfd's async runtime. `Avatar` with a `src` URL degrades to
  its initials face when `image-view` is off.

## [0.0.1] — unpublished

Initial development version: the full P2 roadmap — widget catalog +
shadcn-style components, SolidJS-style reactivity, Flutter three-tree layout,
GPU rendering (wgpu), text (IME/CJK), theming with live light/dark,
multi-window + IPC, async resources, AccessKit accessibility, native menus and
global hotkeys (feature-gated), `#[component]` macro, tooltips/overlays,
virtualized lists, canvas, and the gallery example.

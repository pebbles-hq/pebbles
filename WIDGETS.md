# Pebbles widget status

> The **live widget + styling inventory**. Rebuilt 2026-09-01 — every row verified against
> the code (including today's uncommitted timer-wake work: `animation::next_deadline` +
> shell `WaitUntil`, so tooltip/hover-card delays fire even with a still mouse).
> Companions (sibling `../documentations/` folder, not git-tracked):
> `widget-catalog-plan.md` — the shadcn-parity build record · `p2-roadmap.md` — the
> execution tracker; the IDs below (A1, C2, G5, …) point at its items ·
> `performance-standards.md` — BINDING memory/lifecycle standards (+ the 2026-09-01
> leak audit → p2 **E6**) · `desktop-catalog-plan.md` — the rich desktop tier
> (WinForms/Avalonia/Qt-class components), mirrored in §11 below.
> This file supersedes p2 item **I1** ("delete WIDGETS.md"): it is now the one status surface.

Legend: **✅ built** (themed, interactive, tested) · **🔶 built, tracked remainder** (→ p2 ID) ·
**⬜ open, tracked** (→ p2 ID) · **🆕 open, NOT yet tracked** — promote to a p2 item when
ratified · **🚫 decided OUT** (p2 §J — do not "helpfully" add).

The interactive gallery (~50 screens, one per component family) lives in its own repo, [pebbles-hq/pebbles-docs](https://github.com/pebbles-hq/pebbles-docs) (the in-repo `examples/landing` keeps its name).

**Platform support:** every widget here works on all four platforms (Linux, macOS,
Windows, web) — the catalog is universal. The few OS-specific
capabilities (multi-window, native menu bar, global hotkeys, native folder picker,
remote-URL images) and their per-platform status live in
[`PLATFORMS.md`](PLATFORMS.md), and you can branch on the target in code with
`platform::is_web()` / `platform::current()`.

---

## 1. Layout & primitives (`crates/pebbles-widgets/src/widgets/`)

| Widget | Status | Notes |
|--------|--------|-------|
| `Container` | ✅ | full BoxDecoration + `foreground_decoration` |
| `Row` / `Column` (+ `Expanded`, `Flexible`, `spacer`, `gap_h`/`gap_w`) | ✅ 🔶G1 | `Flexible.fit` ✅; `.vertical_direction()` ✅; real baseline-alignment rendering (G1) open |
| `Stack` / `Positioned` | ✅ | `.fit(StackFit::Loose/Expand)` done; alignment; `Positioned` (all edges + fill) |
| `Wrap` | ✅ | `.spacing`/`.run_spacing`/`.alignment`/`.run_alignment` (WrapAlignment) all done |
| `AspectRatio` · `Padding` · `Align`/`center` · `SizedBox` · `ConstrainedBox` | ✅ | |
| `ColoredBox` / `DecoratedBox` | ✅ | |
| `Opacity` · `ClipRRect` | ✅ | |
| `clip_rect` · `ClipOval` · `ClipPath` | ✅ | rect clip (thin convenience over `clip_rrect`) · ellipse/circle clip · arbitrary path clip from a size-to-`BezPath` delegate |
| `ColorFiltered` · `ShaderMask` | ✅ | blend a color over a child (`.blend(mode)`, default multiply) · mask a child by a gradient's luminance (fade/vignette) |
| `Canvas` / `canvas` (`CustomPaint`) | ✅ | immediate-mode vector drawing surface |
| `Transform` (`rotate`/`scale`/`translate`, also via `Style`; `zoom`: a scale whose borders stay whole pixels) | ✅ | |
| `Text` | ✅ | ellipsis ✅; `soft_wrap(false)` ✅; inherits from an ancestor `default_text_style` (each unset property) |
| `default_text_style` · `animated_default_text_style` (DefaultTextStyle) | ✅ | ambient subtree text style; descendant `Text` inherits each property it didn't set, nested providers compose; the animated variant eases size/weight/line-height/letter-spacing/color |
| `RichText` / `text_rich` + `TextSpan`/`span` | ✅ | ONE shaped layout, per-range styles (weight/italic/underline/strike/color/family/size), inline-code chips, geometry-resolved links (`.on_link`) |
| `RepaintBoundary` / `repaint_boundary` | ✅ | retained scene fragment, re-encoded only when the subtree changes; automatic on ListView items |
| `EditableText` / `editable` | ✅ | low-level editor under TextField |
| `Icon` (Tabler set) | ✅ | |
| `Spinner` | ✅ | indeterminate arc |
| `GestureDetector` | ✅ | tap/double/secondary/down/up/hover/cursor/pan + long-press lifecycle + vertical/horizontal axis-drag trios + `Listener` callbacks (`on_pointer_signal` wheel/trackpad, `on_button_down`/`up` any button, captured `on_pointer_move`, `on_pointer_hover`) |
| `pressable` / `ink_well` / `ink_response` / `ink` (InkWell/InkResponse/Ink) | ✅ | make any widget a tappable region with hover/press tint + focus ring + keyboard activation + Button semantics; `ink_response` = circular highlight, `ink` = the decorated surface the tint draws over. shadcn state feedback, **no Material ripple** (§10) |
| `Semantics` (+ `SemanticsRole`) | ✅ 🔶C7 | long-tail roles (Menu/Tab/Dialog/…) open (C7) |
| `merge_semantics` · `exclude_semantics` · `block_semantics` | ✅ | a11y combinators: collapse a subtree into one announcement · hide a subtree from AT · modal barrier that blocks lower layers from AT |
| `stream_builder` | ✅ | rebuild on each `Channel` emission (Flutter's StreamBuilder) — `stream_builder(channel, builder)` passes the latest value; a thin reactive builder over the existing `Channel` |
| `for_each` (control) | ✅ | SolidJS `<For>`: map a list to **keyed** children (`for_each(items, key, view)` → `Vec<AnyWidget>`); insert/remove/reorder preserves surviving children's element state. `crates/pebbles-widgets/src/widgets/control/` |
| `suspense` (control) | ✅ | SolidJS `<Suspense>` (explicit-predicate): show fallback while `loading()` is true, else content; `\|\|` any number of `Resource::is_loading()` |
| `error_boundary` (control) | ✅ | SolidJS `<ErrorBoundary>`: contain a subtree's build- **and** descendant-render panic, show a fallback instead of crashing; `ErrorBoundaryHandle::reset()` from context to retry (inert under `panic = "abort"`). Solid's `<Show>`/`<Switch>` = Rust `if`/`match` |
| `SingleChildScrollView` | ✅ | wheel/scrollbar/keys/snap/spring + `.drag_scroll(true)` pan-to-scroll with fling, `.physics(ScrollPhysics)` knobs and rubber-band overscroll (A4 ✅); `.on_scroll(cb)` scroll notifications |
| `.on_scroll(cb)` (ScrollNotification) | ✅ | a scroll view's notification callback — `ScrollNotification` = `ScrollMetrics` (pixels/max/viewport/fraction) + Start/Update/End/Overscroll; the direct equivalent of Flutter's `NotificationListener<ScrollNotification>` |
| `ListView::builder` (fixed extent) | ✅ | virtualized, `.horizontal/.reverse/.padding/.scrollbar/.controller` |
| `ListView::variable` (per-item extents) | ✅ | caller-supplied extents; virtualized by prefix sums |
| `ListView::builder_auto` (auto-measured) | ✅ | items measure themselves as they scroll in (A1 ✅); `.estimated_extent(..)`, `.estimated_extent_of(i)` per-kind guesses, `scroll_to_index_auto`, anchor-stable corrections |
| `ListView::separated` | ✅ | Flutter's `ListView.separated`; virtualized separators |
| `GridView::builder` | ✅ | columns, `row_extent`, `.spans((col,row))`, `.spacing`, `.aspect_ratio`, `.max_extent`, reverse/padding |
| `ScrollController` / `use_scroll_controller` | ✅ | `offset/jump_to/animate_to/scroll_to_index` + `scroll_to_index_auto`; `.snap(..)` paged lists |
| `ExtentProbe` (`extent_probe`) | ✅ | measures a child's laid-out extent into a callback (carousel page width, live viewport sizing) |
| `FittedBox` · `FractionallySizedBox` | ✅ | BoxFit scale-to-fit · fraction-of-constraints sizing |
| `IntrinsicWidth` · `IntrinsicHeight` | ✅ | shrink-wrap to child's intrinsic extent |
| `LimitedBox` · `OverflowBox` | ✅ | unbounded-axis cap · unclipped overflow |
| `UnconstrainedBox` · `SizedOverflowBox` | ✅ | size-to-child (clipped) · fixed size with child overflow |
| `FractionalTranslation` · `RotatedBox` | ✅ | offset by a fraction of child size · quarter-turn that also rotates the layout box |
| `Baseline` | ✅ | pin a child's text baseline a fixed distance below the top |
| `Offstage` · `Visibility` | ✅ | collapse to zero (mounted, not painted/hit) · show/hide with `maintain_size`/`maintain_state`/`replacement` |
| `IndexedStack` | ✅ | show one child, keep ALL children mounted (state preserved) |
| `list_body` (ListBody) | ✅ | sequential children along an axis, each at its natural extent, stretched on the cross axis; `.horizontal()`/`.reverse()` — the non-scrolling body for inside a scroll view |
| `layout_table` (`LayoutTable`) | ✅ | column-negotiating grid (`Fixed`/`Fraction`/`Intrinsic`/`Flex`); Flutter's layout `Table` (renamed to avoid the data-table `table`) |
| `CustomSingleChildLayout` · `CustomMultiChildLayout` | ✅ | offset-based custom layout via `.size()`/`.child_constraints()`/`.position()` delegates |
| `Flow` | ✅ | per-child affine-transform delegate (`.transform(..)` returns an `Affine` per child); rotation/scale flows paint AND hit-test correctly |
| `LayoutBuilder` | ✅ | build against the available size (reads the previous frame's bounds — one frame behind on resize) |
| `AnimatedContainer` | ✅ | implicit tween on width/height/color/radius/padding/margin/opacity |
| Implicit `Animated*` (`AnimatedOpacity`/`Scale`/`Rotation`/`Slide`/`Align`/`Padding`) | ✅ | one-property implicit tweens (siblings of `AnimatedContainer`) |
| Explicit `*Transition` (`Fade`/`Scale`/`Rotation`/`Slide`/`Size`/`Positioned`/`DecoratedBox`) | ✅ | `Signal`-driven (controller-style); `SizeTransition` via `Align` height/width-factor; `PositionedTransition` tracks a `Signal<Rect>`; `DecoratedBoxTransition` lerps a `BoxDecoration` (color/radius/border/shadow) by a `Signal<f64>` |
| `AnimatedSwitcher` · `AnimatedCrossFade` | ✅ | cross-fade on key-change / between two children |
| `Dismissible` | ✅ | swipe-to-dismiss (drag) → `on_dismissed` |
| `Align` width/height-factor | ✅ | `.width_factor()`/`.height_factor()` (shrink-wrap scaled) |
| `keyed` / `Keyed` (KeyedSubtree) | ✅ | attach a reconciliation key to any child; the reconciler now matches keyed children BY KEY across positions (insert/remove/reorder preserves element state) — prerequisite for AnimatedList + reorderable lists |
| `AnimatedList` · `AnimatedGrid` | ✅ | items animate in on add / out on remove (`animated_list`/`animated_grid`, `(u64,child)` pairs); removed items kept for one exit tween then dropped. List = size+fade (column); grid = scale+fade (flowing `Wrap`) |
| `AnimatedPositioned` | ✅ | Stack child that eases to target left/top/right/bottom/width/height on change |
| `Hero` / `fly_heroes` | ✅ | shared-element route transition: `hero(tag, child)` + `fly_heroes(dur, navigate)` flies matching tags between screens via an overlay (independent of `RouteView::transition`, the opt-in route cross-fade) |
| `Draggable` / `long_press_draggable` · `DragTarget` | ✅ | general drag-and-drop: `draggable(data, child).feedback(w)` carries a typed payload + flies feedback under the pointer; `drag_target(builder).on_accept::<T>(..)` receives it (matched by type; `on_will_accept` for a custom predicate). `long_press_draggable` gates the drag behind a press-hold |
| `ReorderableListView` | ✅ | drag-to-reorder vertical list (`reorderable_list_view(rows, on_reorder)`, fixed `item_extent`); rows keep state via keyed children, others slide to open the gap, order commits on drop |
| `InteractiveViewer` | ✅ | pan (drag) + zoom (double-tap, clamped `min_scale`..`max_scale`) over a clipped viewport |
| `ignore_pointer` / `absorb_pointer` (`PointerControl`) | ✅ | hit-test control via a render-level `HitBehavior`: ignore = subtree transparent (events fall through); absorb = subtree unhittable + event swallowed (modal barrier). `.enabled(bool)`-toggleable |
| `FocusScope` (focus trap) | ✅ | scoped Tab-cycling; dialogs/sheets contain focus |
| `View` | ✅ | window root background |

## 2. Input components (`components/input/`)

| Widget | Status | Notes |
|--------|--------|-------|
| `Button` / `IconButton` | ✅ | variants, `ControlSize` xs/sm/md/lg/custom (uniform height; icon buttons square), hover/press/disabled/focus ring |
| `fab` (FloatingActionButton) | ✅ | circular elevated action button; `.mini()`, `.label()` (extended pill), `.color()`; canonical placement via `Scaffold::fab()` (bottom-right), or standalone in a Stack |
| `ButtonGroup` | ✅ | joined strip geometry |
| `Checkbox` | ✅ | + `.indeterminate` tri-state |
| `Radio` / `RadioGroup` | ✅ | |
| `Switch` · `Toggle` | ✅ | |
| `ToggleGroup` | ✅ | single/multi, joined segmented strip (C4 ✅) |
| `Slider` | ✅ | drag + keyboard; single-thumb, or `.range(lo, hi)` for a two-thumb RangeSlider |
| `TextField` / `text_area` | ✅ | 10 `InputKind`s (Text/Number/Integer/Decimal/Email/Url/Phone/Currency/Password/Search), bind/filter/format/max_length/obscured/leading/trailing/label/helper/error, IME preedit; `.read_only()` (selectable + copyable, not editable) and `.bare()` (no chrome) |
| `selectable_text` (SelectableText) | ✅ | read-only selectable/copyable text (drag/double-click/Shift-click to select, Ctrl+A/Ctrl+C); a bare read-only `TextField` preset |
| `InputOtp` | ✅ | groups, paste, `on_complete` |
| `Field` | ✅ | generic label/description/error wrapper |
| `DateField` | ✅ | single + range (B6 ✅), formats, clearable, min/max/disabled dates |
| `TimeField` | ✅ | |
| `Calendar` | ✅ | range, bounds, disabled dates, caption layouts |
| `Select` | ✅ | groups, disabled options, clearable, keyboard nav |
| `Combobox` / `MultiSelect` | ✅ | filtered, keyboard nav |
| `Command` / `command_palette` | ✅ | groups, filter, keyboard; global Ctrl+K binding → B2 |
| `DropdownMenu` | ✅ | items/checks/labels/separators + `menu_sub` submenus (B5 ✅) |
| `ContextMenu` | ✅ | opens at cursor; shares menu machinery |
| `Popover` | ✅ | anchor + flip + scroll-follow |
| `ListNav` | ✅ | reusable list-keyboard-nav helper (SI-4) |

## 3. Display components (`components/display/`)

| Widget | Status | Notes |
|--------|--------|-------|
| typography (`heading`/`title`/`subtitle`/`body`/`label`/`muted`) | ✅ | full spec screen in gallery |
| `Card` · `Badge` (5 variants) · `Alert` (4 variants) | ✅ | |
| `Chip` (+ `choice_chip` · `filter_chip` · `action_chip`) | ✅ | deletable tag (icon + label + ✕ `on_deleted`) = InputChip; plus `.selected()`/`.on_pressed()` for single-select (ChoiceChip), multi-select toggle with a check (FilterChip), and tappable (ActionChip) |
| `Stepper` | ✅ | numbered step flow (vertical or `.horizontal()`); completed steps show a check, the current reveals its content; tappable headers via `.on_step_tapped()` |
| `grid_tile` (+ `grid_tile_bar`) | ✅ | a grid cell with a caption bar overlaid on its top/bottom edge (`.header()`/`.footer()`); the bar has title/subtitle/leading/trailing — the photo-grid tile |
| `Avatar` / `AvatarGroup` | ✅ | shapes; initials |
| `Separator` · `Kbd` · `Empty` | ✅ | |
| `Skeleton` | ✅ | + shimmer |
| `banner` (MaterialBanner) | ✅ | full-width message bar: leading icon + trailing actions + bottom divider; persistent/inline (unlike a toast) |
| `placeholder` | ✅ | Canvas-backed dev box (border + diagonal X); `.size()`/`.color()`/`.stroke_width()` — the "not built yet" marker |
| `Progress` | ✅ | determinate bar; indeterminate = `Spinner` |
| `Tooltip` | ✅ | delay/rich/style, `.side()` + flip + lateral clamp, show-on-focus (a11y) |
| `HoverCard` | ✅ | delay + stays-open-over-card grace |
| `Table` (data table) | ✅ | sort (multi, configurable glyph), selection + select-all, striped, hover, empty state |
| `ListTile` | ✅ | style/tap/selected/dense |
| `checkbox_list_tile` · `radio_list_tile` · `switch_list_tile` | ✅ | a ListTile with a trailing selection control; the whole row is the tap target (Flutter's CheckboxListTile / RadioListTile / SwitchListTile) |
| `TreeView` / `TreeNode` | ✅ | multi-select, drag |
| `FileExplorer` / `FileTree` (+ `pick_folder`) | ✅ | real disk: native picker (`pick_folder` needs the `file-dialogs` feature), lazy loading, mutations, multi-select/-drag, icon themes (set_icon_theme resolver over ~5100 Tabler outline + ~1050 filled glyphs) + per-node icon/color, full row-state set (hover/selected/focus-ring/cut-dim/drop), VSCode keyboard set (↑/↓/←/→ + Shift-extend, Mod+↑/↓ focus walk + Mod+Space one-by-one toggle, Home/End, F2 prefilled-stem rename, Delete, Mod+A, Mod+C/X/V clipboard), external control surface (bindable filter(), active_row(), reveal, expand_all), built-in right-click menus (independent of the global switch) |
| `ImageView` | ✅ | `asset`/`network`/`memory`/`base64`/`image` + `ImageFit`; reactive source (`image-view` feature) |
| `fade_in_image` (FadeInImage) | ✅ | shows a placeholder, then cross-fades in the loaded network image; `.fade(secs)` (`image-view` feature) |
| `markdown` / `markdown_editor` | ✅ 📦 | Obsidian-style GFM reader + editor — now a **separate package**, [`pebbles-markdown`](https://github.com/pebbles-hq/pebbles-markdown): tables, task lists with source-rewriting checkboxes, code (JetBrains Mono), links, quotes, images; Edit/Split/Read via an app-owned mode signal; themable `MarkdownStyle`. The reference third-party widget crate — add it alongside `pebbles`. |
| `pebbles-charts` (charts) | ✅ 📦 | Composable, themeable **chart widgets** (bar/line/area/pie/donut + radial/dense/flow/compact) drawn on the GPU `canvas`: config-driven palette, a real value axis, cursor-following tooltips, an interactive legend, keyboard nav. Its own repo, [`pebbles-charts`](https://github.com/pebbles-hq/pebbles-charts) — add it alongside `pebbles`. |
| `pebbles-code-editor` (code editor) | ✅ 📦 | Embeddable, syntax-highlighting **code editor** widget: a custom editing engine with pluggable languages, multi-cursor, folding, soft wrap, IntelliSense provider hooks, an extension API, and full theming — the foundation to build an IDE on. Its own repo, [`pebbles-code-editor`](https://github.com/pebbles-hq/pebbles-code-editor) — add it alongside `pebbles`. |
| `Carousel` | ✅ | snap-paged slides, dots, arrows (hidden at ends), autoplay w/ hover-pause, `CarouselController` (A6 ✅) |

## 4. Layout & navigation components (`components/layout/`, `components/navigation/`)

| Widget | Status | Notes |
|--------|--------|-------|
| `Panel` · `ScrollArea` · `Resizable` · `SplitView` | ✅ | live drag-resize |
| `Accordion` · `Collapsible` | ✅ | single/multiple, default-open, events |
| `Scaffold` · `TopPanel` · `SideNav` · `BottomNav` | ✅ 🔶C8g | top/side/body/bottom + `.fab()` + `.persistent_footer()` + `.drawer()`/`.end_drawer()` + `.bottom_sheet()` + `.resize_to_avoid_bottom_inset()`; SideNav rail-collapse (`.collapsible()`) done; dedicated chrome gallery screen (C8g) open |
| `Scaffold::drawer` / `end_drawer` · `Scaffold::bottom_sheet` | ✅ | left/right drawer slots opened by `open_drawer()`/`open_end_drawer()` or the `drawer_button()` hamburger (slide in as a sheet); a persistent non-modal `bottom_sheet` panel above the bottom bar |
| `Scaffold::resize_to_avoid_bottom_inset` | ✅ | lifts the shell above the bottom `view_inset` by `MediaQuery.view_insets.bottom` (reactive; default on). Zero on desktop; driven by `set_view_insets` |
| `draggable_scrollable_sheet` | ✅ | a bottom-anchored panel sized as a fraction of the available space; drag the top handle to resize between `.min`/`.max` (snapping to `.snap` stops); the body scrolls when it overflows |
| `media_query` (`MediaQueryData`) | ✅ | window metrics — size / orientation / safe-area `padding` / keyboard `view_insets` / dpr / text scale; insets fill in when the shell reports them (zero on desktop) |
| `safe_area` (SafeArea) | ✅ | inset past reserved screen edges (`.top/.bottom/.left/.right`); a no-op on desktop (zero insets) |
| `orientation_builder` (OrientationBuilder) | ✅ | rebuild Portrait/Landscape from the box it's given (reactive to its bounds) |
| `pop_scope` (PopScope) + `dispatch_back` | ✅ | intercept a system Back request; `.blocking()`/`.on_pop()`; the shell calls `dispatch_back()` (consumed when a `pop_scope` is blocking) |
| `set_system_ui_overlay_style` (SystemChrome) | ✅ | request status/nav-bar styling (`SystemUiOverlayStyle`); the shell applies it where supported, desktop no-op |
| `set_view_insets` / `set_safe_area_padding` / `set_device_pixel_ratio` / `set_text_scale` | ✅ | the shell reports metrics into the reactive `MediaQuery` (drives `SafeArea` / `resize_to_avoid_bottom_inset`) |
| `Tabs` | ✅ | design variants, disabled tabs, keyboard, focus ring, `tab_strip` (strip only, count badges), `tab_indicator` |
| `Breadcrumb` | ✅ | `.max_visible` middle-collapse |
| `Pagination` | ✅ | Numbers/Simple/Arrows designs; full control — first/last jump (double-chevrons, `.edges(true)` default), prev/next arrows, numbered pills with ellipses; every control is a bordered button, disables at the bounds; unified `on_page` |
| `Menubar` / `menubar_menu` | ✅ | hover-switch between open menus, submenus |
| `StickyList` / `sticky_section` · `CollapsingHeader` | ✅ | pinned section headers with push-off; collapsing hero driven by scroll progress `t` (A3 ✅) |
| `nested_scroll_view` (NestedScrollView) | ✅ | header over a scrolling body — scroll-away (shared scroll position) or `.pinned(true)` (fixed header, body scrolls beneath) |
| `Toolbar` · `StatusBar` | ✅ 🔶C8f | work; dedicated gallery screen (C8f) open |
| `NavStack` / `RouteView` (`route_view`) | ✅ 🔶C8h | push/replace/pop history + fallback; `route`/`param_route` (`/user/:id` → `RouteParams`, first-match-wins), `nest`+`outlet` (nested layouts), `transition(secs)`; `link`/`redirect` builders. Widget layer over `pebbles_core::router` — inherits nav guards, `?query` parse/update, `set_title`, and scroll restoration, and on the web a `UrlSync` bridge (deep links + Back/Forward via `popstate`). Dedicated gallery screen (C8h) open |
| `link` / `redirect` / `outlet` | ✅ | `link(to, builder)` navigates on tap; `redirect(to)` swaps route on mount; `outlet()` renders the matched child of the enclosing `RouteView::nest` layout (SolidJS `<Outlet>`) |

## 5. App services (`crates/pebbles-widgets/src/services/`)

| Service | Status | Notes |
|---------|--------|-------|
| `dialog` / `alert_dialog` | ✅ | per-window modal; alert preset non-dismissible by default |
| `dialog_window`, `message_window`, `confirm_window`, `prompt_window`, `choice_window`, `progress_window` | ✅ | a window of its own on the desktop, in the page of a browser, a sheet on a phone (`ShowIn`); typed answer. Example: `dialogs` |
| `sheet` (Drawer) | ✅ | `Side::{Left,Right,Top,Bottom}` + slide/scrim motion + deferred-removal exit tween |
| `refresh_indicator` | ✅ | pull-to-refresh over drag-scroll + rubber-band (A5 ✅); `RefreshDone.finish()` contract |
| `toast` | ✅ | variants/duration/action/dismiss, max-3 stack; hover-pause + motion (C1 ✅) |
| overlay (`show_overlay`/`show_passive`/`OverlayHost`) | ✅ 🔶C6 | anchor+flip+scroll-follow; secondary-window scroll-follow (C6) open |
| global context menu | ✅ | disabled-by-default fallback, per-widget opt-in/out, styleable |
| windows (multi-window) | ✅ | `window()` + close/focus/minimize/maximize/position/resizable/title; `monitors()` reactive snapshots (F5 ✅); `owner` / `blocks` / `kind` / `placement` / `fit_content` / `open_for` + `answer` / `remember` / `always_on_top`; `ports` between two windows. Example: `windows` |
| client-side decorations (`window_chrome`) | ✅ | app-drawn title bar like VS Code / Zed: `App::decorations(false)` (or `set_window_decorations`), `window_drag_area` (drag moves via `drag_window`, double-click `toggle_window_maximized`, right-click `show_window_menu`), `window_resize_frame` (6 px edges + corners, CSS resize cursors, `drag_resize_window`; hidden when maximised / full screen), reactive `window_state(id)` (maximized / fullscreen / minimized / focused). Example: `window_resize_frame(MAIN_WINDOW, RESIZE_BORDER, column![window_drag_area(MAIN_WINDOW, title_row), body])` with your own minimise / maximise-restore / close buttons; headless tests drain `take_window_commands()` |
| fonts | ✅ | 4 bundled builtins + host discovery (`families`/`has`); user-supplied bytes `App::font` (F4 ✅) |

## 6. Styling & theming

| Surface | Status | Notes |
|---------|--------|-------|
| `Style` builder (`style()`, `styled`, `styles`, `.merge`) | ✅ | box: background/gradient/image/border (+ per-side)/radius/shape/shadow/opacity/blend/padding/margin/size/min-max/aspect_ratio/align/cursor · text: color/family/size/weight/bold/semibold/italic/underline/strikethrough/letter_spacing/line_height/text_align/max_lines/ellipsis · transform: rotate/scale/translate · presets: card/heading/circle |
| `BoxDecoration` | ✅ | `Gradient::{linear,vertical,horizontal,radial}`, `Border` per-side, `BorderRadius`, `BoxShadow` (offset/blur/spread), `BoxShape`, blend, image fill + `ImageFit` |
| Theme | ✅ | `Theme::light()/dark()`, `set_theme`/`toggle_theme`, `ThemeMode` (System/Light/Dark, follows the OS), `Colors` tokens, `shade`/`mix`; reactive |
| `DesignLanguage` (`Default`/`Material`/`Tailwind`) | ✅ | base design language seeding shape/density/elevation tokens; `Theme::design(..)` + global `design()`/`set_design(..)` (reactive), `Theme::{compact,tailwind,material}()` presets; every component re-skins radius/padding/height. Default = **Compact** |
| `ControlSize` / `SizeScale` | ✅ | one size scale for every sized control: `Xs`/`Sm`/`Md`/`Lg` from `theme().sizes` (Default 20/24/28/32 px tall, 13 px md font, 16 px icons — the VS Code / JetBrains standard; Tailwind and Material keep roomier scales) + `Custom(ControlMetrics { height, font, padding_x, icon })` / `ControlSize::custom(h)` down to ~16 px. Same `.size(..)` on Button, IconButton, Toggle(Group), Checkbox, Switch, Radio(Group), TextField, Select, Chip, Pagination; equal heights per size |
| `palette` | ✅ | foundation color set |
| Sweep gradient | ✅ | `Gradient::sweep` / `sweep_arc` (conic fills) |
| Scoped theme override (`theme_override`) | ✅ | per-subtree `Theme` swap; global stays the default |
| `blur`/`backdrop` in Style · per-state styles (`.hover()`) · `text_transform`/cascade | 🚫 | p2 §J rulings |

## 7. Core capabilities backing the widgets (`pebbles-core`, `pebbles-shell`)

| Capability | Status | Notes |
|-----------|--------|-------|
| Reactivity (signals, memo, `Store`, resource, `spawn`) | ✅ | `select_memo` (E4 ✅) — `Store`'s deduped, field-scoped selector → `Signal<R>`, lazy, `PartialEq`-cut; tokio feature (F3) open |
| Focus (Tab traversal, activate, editor routing, focus ring) | ✅ | scoped `FocusScope`/focus-trap primitive ✅ |
| Keyboard | ✅ | Alt/Meta modifiers (B1) + app shortcut map (B2, `create_shortcut`; `Shortcut::physical` key-position bindings) + raw key events for focused widgets (`FocusNode::on_key_event`, Flutter `Focus.onKeyEvent`) done; native menu bar (B3, `native-menus` feat, macOS/Windows) + global hotkeys (B4, `global-hotkeys` feat) implemented behind default-off features (pending build-verify) |
| Animation (`animated`, `animate_to`, loops, keyed timeouts, timer-wake) | ✅ 🔶H1 | curves/springs/`transition()` presence (H1) open |
| Clipboard · IME preedit | ✅ | |
| Router (`pebbles_core::router`) | ✅ | `Location` (path + parsed `?query`) history driven by a reactive signal: `navigate`/`replace`/`back`/`forward`/`can_back`/`can_forward`, `path`/`location`/`query`/`set_query`/`remove_query`/`update_query`, `add_guard`/`remove_guard` (`NavGuard`), `set_title`/`title`, `save_scroll`/`saved_scroll` (scroll restoration). One in-memory model everywhere; on web the shell installs a `UrlSync` bridge (deep links + Back/Forward + `popstate`). Path params matched at the widget layer (`RouteView`) |
| Offscreen capture (`pebbles_shell::capture`) | ✅ | render any widget tree to pixels with no window/display: `capture_png`/`capture_rgba` (settles animations to their final frame first) — the export primitive for charts/reports, SSR, golden-image tests. Desktop only (needs an offscreen GPU device). `OffscreenCapture` reuses one device for multi-frame or multi-window capture. |
| Accessibility (AccessKit: read + focus announce) | ✅ 🔶D1/C7 | AT-driven actions (D1), long-tail roles (C7) open |
| RTL / `TextDirection` threading | ✅ D2 | `set_text_direction`/`text_direction` ship (prelude); `Row`/text/alignment mirror on RTL |
| Custom drawing (`canvas`) | ✅ H2 | immediate-mode vector surface: `stroke_line`/`stroke_path`, `fill_path`, `fill_path_gradient`, dashed strokes (`stroke_line_dashed`), text (`draw_text`/`draw_paragraph`, `measure_text`, `monospace_cell` — same layout as `Text`); the substrate Charts build on — `pebbles-charts` is its own repo |
| Lifecycle & memory hygiene | ✅ | teardown verified 2026-09-01 (screens fully unmount; zero frames/timers after navigation — `performance-standards.md` §0-1). E6 ✅ DONE 2026-09-02: `text_edit` leak fixed, `scroll_metrics` audited clean, census accessors + a slim in-repo lifecycle leak-soak (`tests/suite/lifecycle_soak.rs`); the full route-hopping soak moved to the pebbles-docs gallery |

### Golden tests

`pebbles_shell::capture::assert_scene_matches_golden(scene, size, scale, name)` renders a scene
offscreen and compares it with `tests/goldens/<name>.png` in your crate. Pebbles draws the same
pixels on every backend, so **one golden serves every OS** (no per-platform copies). A pixel may
differ by 1 from rounding; anything more fails, writes `<name>.actual.png` and
`<name>.diff.png` next to the golden and reports the numbers. Record or refresh a golden with
`PEBBLES_UPDATE_GOLDENS=1`. Without a GPU adapter the check is skipped with a message
(`PEBBLES_REQUIRE_GPU=1` makes that a failure, as CI lanes do).

Build the scene from a harness on the bundled fonts, never system fonts:

```rust
#[test]
#[ignore = "gpu"]
fn settings_screen_matches_golden() {
    let mut h = pebbles_testing::Harness::new(); // bundled fonts only
    h.mount(settings_screen);
    pebbles_shell::capture::assert_scene_matches_golden(&h.draw(), (800, 600), 1.0, "settings");
}
```

## 8. Open items — add-to-track (🆕 not in the p2 roadmap yet)

All 2026-09-01 untracked gaps have landed: `FittedBox` · `FractionallySizedBox` ·
`IntrinsicWidth`/`IntrinsicHeight` · `LimitedBox` · `OverflowBox` · `Chip` ·
`AnimatedContainer` · scoped theme override (`theme_override`) · `FocusScope` focus
trap · sweep gradient — each now tracked in its §1/§3/§6 row above with a gallery
sample and a headless test. Nothing remains untracked.

Baseline-as-a-widget rides **G1** (real baseline alignment); `CustomPaint` IS **H2** (`canvas`).

## 9. Open items — already tracked in `p2-roadmap.md`

Widget-visible only (infra/perf/tooling live in the roadmap):
**B1–B4** keyboard tier (B1/B2 done; B3/B4 pending build-verify) · **C2** tooltip sides ·
**C3** sheet slide · **C6** secondary-window scroll-follow · **C7** semantics roles ·
**C8f/g/h** Toolbar/chrome/routing gallery screens · **D1** AT actions ·
**G1–G5, G7, G8** property parity · **H1** animation v2 · **H3** chart plan.
(A1 remainder: auto-measured list extents. A2, B5, B6, C4 ✅ done. **A3, A4, A5, A6, C1, C5, D2, F4, F5, H2 ✅ done.** **E6 ✅ DONE 2026-09-02.**)

## 10. Decided OUT — do not re-add (p2 §J + desktop-catalog §5)

NavigationMenu (Menubar covers) · InputGroup (TextField leading/trailing) · Material ripple ·
`blur`/`backdrop` in Style · per-state styles · form-validation framework (parked) · full
Flutter sliver protocol · infinite carousel (v2) ·
`text_transform`/style cascade/`overflow`/`z_index` in Style · monitor hot-plug events ·
Ribbon · MDI · WebView · printing (deferred) · terminal emulator (deferred, plan-first) ·
media playback · auto-updater · OS jump lists · gauges (ride H3).

## 11. Desktop-rich suite — PROPOSED, tracked in `desktop-catalog-plan.md`

The beyond-shadcn/Flutter tier (WinForms/Avalonia/Qt/VB-class goodies) so developers
don't build desktop staples from scratch. Full specs, sizes, RATIFY flags, and build
order live in the plan file; at-a-glance status here (all ⬜ until ratified):

| Tier | Items |
|------|-------|
| **D1 essentials** | `pick_file`/`pick_files`/`save_file` (rfd already in-tree) · `number_input` (NumericUpDown) · `group_box` · `form_layout` · `task_dialog` · `busy` overlay · StatusBar panes · Toolbar overflow · `wizard` · `color_picker`/`color_field` · `font_picker` · `hotkey_field` (after B2) · `tag_input` (after Chip §8) · `rating` · title-bar kit (custom chrome) · OS file drag-in · tray icon (dep) · native notifications (dep) · single-instance guard · window extras (always-on-top/attention/fullscreen/taskbar-progress) · clipboard image+HTML |
| **D2 data-heavy** | editable DataGrid program (cell editors → column ops → grouping) · TreeDataGrid · `property_grid` (Gravel-critical) · `log_view` virtualized console (Gravel-critical) · masked input |
| **D3 IDE-grade, plan-first** | docking manager (`docking-plan.md` before code) · code editor (`editor-plan.md` before code) · `zoom_view` pan/zoom viewport |

Already-covered desktop staples (menubar, tray of dialogs, tree/file explorer, tabs,
splitters, status bar, virtualized list/grid, date/time pickers, …) are mapped in the
plan's §1 so nothing gets re-planned.

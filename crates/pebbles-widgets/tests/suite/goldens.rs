//! Scene-graph golden tests (§8): a deterministic, headless fingerprint of the
//! rendered render tree — each node's `debug_name` + integer-rounded window rect,
//! indented by depth — diffed against a committed golden. Catches "wrong widget
//! painted / missing nodes / design language silently changed the geometry" without
//! a GPU (structural + geometric, not pixels). The three `DesignLanguage` fixtures
//! are the point: Default (radius 0, dense padding) vs Tailwind vs Material produce
//! visibly different geometry, so a token regression flips a golden.
//!
//! Regenerate after an intended layout change: `PEBBLES_UPDATE_GOLDENS=1 cargo test
//! -p pebbles-widgets --test suite goldens`.

use pebbles_core::{IntoWidget, Ui, component};
use pebbles_foundation::{Size, palette};
use pebbles_render::{RenderId, RenderTree, TextEnv};
use pebbles_testing::draw_frame;
use pebbles_widgets::theme::{DesignLanguage, Theme, set_design, set_theme};
use pebbles_widgets::{
    OverlayHost, RegionArea, TimelineTone, Trend, View, button, field, form, hyperlink, number_stepper,
    rating, region, search_bar, segmented, stat, tabs, text, text_field, theme_switcher, timeline,
    timeline_item,
};

/// A canonical string fingerprint of the laid-out render tree.
fn fingerprint(tree: &RenderTree) -> String {
    let mut out = String::new();
    if let Some(root) = tree.root {
        walk(tree, root, 0, &mut out);
    }
    out
}

fn walk(tree: &RenderTree, id: RenderId, depth: usize, out: &mut String) {
    let off = tree.absolute_offset(id);
    let sz = tree.size_of(id);
    out.push_str(&format!(
        "{:indent$}{} @{},{} {}x{}\n",
        "",
        tree.debug_name(id),
        off.x.round() as i64,
        off.y.round() as i64,
        sz.width.round() as i64,
        sz.height.round() as i64,
        indent = depth * 2,
    ));
    for &child in tree.children_of(id) {
        walk(tree, child, depth + 1, out);
    }
}

/// Mount `root`, lay out + settle at `win`, and return the tree fingerprint.
fn render_fingerprint<W: IntoWidget + 'static>(win: Size, root: fn() -> W) -> String {
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(root)).into_widget());
    ui.layout(&mut env, win);
    for _ in 0..2 {
        draw_frame(&mut ui, &mut env, win);
    }
    fingerprint(ui.render_tree())
}

/// Compare `actual` to `tests/suite/goldens/<name>.txt`, or write it when
/// `PEBBLES_UPDATE_GOLDENS` is set.
///
/// Deterministic on every OS: tests lay text out with the bundled fonts only
/// (`TextEnv::new()` never scans system fonts, 03 §3.3.2), so the geometry round-trips
/// on Linux, Windows and macOS alike. Regenerate on Linux.
fn check_golden(name: &str, actual: &str) {
    let dir = format!("{}/tests/suite/goldens", env!("CARGO_MANIFEST_DIR"));
    let path = format!("{dir}/{name}.txt");
    if std::env::var("PEBBLES_UPDATE_GOLDENS").is_ok() {
        std::fs::create_dir_all(&dir).expect("create goldens dir");
        std::fs::write(&path, actual).expect("write golden");
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {path} — regen with PEBBLES_UPDATE_GOLDENS=1"));
    // A Windows checkout may turn the golden's line endings into CRLF.
    let expected = expected.replace("\r\n", "\n");
    assert_eq!(
        actual.trim_end(),
        expected.trim_end(),
        "scene-graph golden '{name}' changed — if the layout change is intended, regenerate with \
         PEBBLES_UPDATE_GOLDENS=1"
    );
}

fn a_button() -> impl IntoWidget {
    button("Save").on_pressed(|| {})
}

#[test]
fn golden_button() {
    set_theme(Theme::light());
    check_golden("button", &render_fingerprint(Size::new(200.0, 80.0), a_button));
}

#[test]
fn golden_tabs() {
    set_theme(Theme::light());
    let tree = render_fingerprint(Size::new(400.0, 200.0), || {
        tabs(0).tab("A", text("a"), || {}).tab("B", text("b"), || {})
    });
    check_golden("tabs", &tree);
}

fn dialog_over_page() -> impl IntoWidget {
    OverlayHost::wrap(button("Behind"))
}

#[test]
fn golden_dialog_over_overlay() {
    pebbles_widgets::overlay::init();
    pebbles_widgets::dialog::init();
    set_theme(Theme::light());
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    let win = Size::new(400.0, 300.0);
    ui.mount_root(View::new(palette::WHITE, component(dialog_over_page)).into_widget());
    ui.layout(&mut env, win);
    pebbles_widgets::dialog(button("OK")).open();
    for _ in 0..2 {
        draw_frame(&mut ui, &mut env, win);
    }
    check_golden("dialog_over_overlay", &fingerprint(ui.render_tree()));
}

// The design-language fixtures: the SAME button under each language must produce a
// DIFFERENT golden (Default is square + dense, Material is rounded + roomier), which
// is what makes a token regression cheap to catch.

#[test]
fn golden_design_default() {
    set_theme(Theme::light());
    set_design(DesignLanguage::Default);
    check_golden("design_default", &render_fingerprint(Size::new(200.0, 80.0), a_button));
}

#[test]
fn golden_design_tailwind() {
    set_theme(Theme::light());
    set_design(DesignLanguage::Tailwind);
    check_golden("design_tailwind", &render_fingerprint(Size::new(200.0, 80.0), a_button));
}

#[test]
fn golden_design_material() {
    set_theme(Theme::light());
    set_design(DesignLanguage::Material);
    check_golden("design_material", &render_fingerprint(Size::new(200.0, 80.0), a_button));
}

// WTB5 components (Rating, NumberStepper, Stat, ThemeSwitcher, Segmented, Form, Region).
fn wtb5(name: &str, win: Size, root: fn() -> pebbles_core::AnyWidget) {
    set_theme(Theme::light());
    check_golden(name, &render_fingerprint(win, root));
}

#[test]
fn golden_wtb5_rating() {
    wtb5("wtb5_rating", Size::new(200.0, 60.0), || rating(3.5).allow_half(true).into_widget());
}

#[test]
fn golden_wtb5_number_stepper() {
    wtb5("wtb5_number_stepper", Size::new(300.0, 120.0), || {
        number_stepper(4.0).label("Quantity").helper("Max 10").into_widget()
    });
}

#[test]
fn golden_wtb5_stat() {
    wtb5("wtb5_stat", Size::new(300.0, 160.0), || {
        stat("Revenue", "$12,400").delta("12.5%").trend(Trend::Up).helper("from last month").into_widget()
    });
}

#[test]
fn golden_wtb5_theme_switcher() {
    wtb5("wtb5_theme_switcher", Size::new(300.0, 80.0), || theme_switcher().into_widget());
}

#[test]
fn golden_wtb5_segmented() {
    wtb5("wtb5_segmented", Size::new(300.0, 80.0), || {
        segmented(["Day", "Week", "Month"]).value("Week").into_widget()
    });
}

#[test]
fn golden_wtb5_form() {
    wtb5("wtb5_form", Size::new(400.0, 260.0), || {
        form()
            .field("email", field(text_field()).label("Email").description("We never share it."))
            .cancel_label("Cancel")
            .into_widget()
    });
}

#[test]
fn golden_wtb5_region() {
    wtb5("wtb5_region", Size::new(300.0, 100.0), || {
        region(RegionArea::Header).child(text("Orders")).into_widget()
    });
}

// WTB1 to WTB4 components (Link, SearchBar, Timeline).
#[test]
fn golden_wtb14_link() {
    wtb5("wtb14_link", Size::new(200.0, 40.0), || hyperlink("Terms of service").into_widget());
}

#[test]
fn golden_wtb14_search_bar() {
    wtb5("wtb14_search_bar", Size::new(320.0, 60.0), || {
        search_bar().placeholder("Search orders").width(300.0).into_widget()
    });
}

#[test]
fn golden_wtb14_timeline() {
    wtb5("wtb14_timeline", Size::new(360.0, 220.0), || {
        timeline()
            .item(
                timeline_item("Order placed")
                    .time("Mar 4")
                    .description("Card payment accepted.")
                    .tone(TimelineTone::Success),
            )
            .item(timeline_item("Shipped").time("Mar 6"))
            .into_widget()
    });
}

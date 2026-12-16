//! WTB5 components: Rating, NumberStepper, Stat, ThemeSwitcher, Segmented, Form,
//! Region. Interactive ones are driven with real pointer / key events through the
//! harness and found by their accessibility nodes (no hard-coded pixel offsets).

use std::cell::{Cell, RefCell};

use pebbles_core::{IntoWidget, KeyInput, Motion, create_signal};
use pebbles_foundation::{CrossAxisAlignment, Offset};
use pebbles_render::{RenderParagraph, SemanticsNode, SemanticsRole};
use pebbles_testing::Harness;
use pebbles_widgets::theme::{Theme, ThemeMode, set_theme, set_theme_mode, theme_mode};
use pebbles_widgets::{
    RegionArea, Trend, column, field, form, number_stepper, rating, region, segmented, stat, text, text_field,
    theme_switcher,
};

thread_local! {
    static NUM: Cell<f64> = const { Cell::new(f64::NAN) };
    static PICKED: RefCell<String> = const { RefCell::new(String::new()) };
    static FORM: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn node(h: &Harness, label: &str) -> SemanticsNode {
    h.semantics_tree()
        .into_iter()
        .find(|n| n.props.label == label)
        .unwrap_or_else(|| panic!("no accessibility node labelled {label:?}"))
}
fn at(n: &SemanticsNode) -> Offset {
    Offset::new((n.bounds.x0 + n.bounds.x1) / 2.0, (n.bounds.y0 + n.bounds.y1) / 2.0)
}
fn value(h: &Harness, label: &str) -> String {
    node(h, label).props.value.unwrap_or_default()
}
fn key(motion: Motion) -> KeyInput {
    KeyInput::Move { motion, extend: false }
}
fn start() -> Harness {
    set_theme(Theme::light());
    Harness::new().window(500.0, 300.0)
}

// ----- Rating --------------------------------------------------------------------

fn rating_root() -> impl IntoWidget {
    let v = create_signal(2usize);
    column(vec![
        rating(v.get() as f64).label("Score").on_changed(move |n| v.set(n)).into_widget(),
        rating(4.5).allow_half(true).label("Average").into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn rating_input_clicks_and_arrow_keys_and_display_is_read_only() {
    let mut h = start();
    h.mount(rating_root);
    h.draw();
    assert_eq!(value(&h, "Score"), "2 out of 5");
    assert_eq!(node(&h, "Score").props.role, SemanticsRole::Slider);

    // Click the 4th star: the row has 2 px padding and 20 px stars.
    let r = node(&h, "Score").bounds;
    h.click(Offset::new(r.x0 + 2.0 + 3.0 * 20.0 + 10.0, (r.y0 + r.y1) / 2.0));
    assert_eq!(value(&h, "Score"), "4 out of 5");

    // The click focused it: Right adds a star (capped at max), Home clears.
    h.key(key(Motion::Right));
    assert_eq!(value(&h, "Score"), "5 out of 5");
    h.key(key(Motion::Right));
    assert_eq!(value(&h, "Score"), "5 out of 5", "capped at the star count");
    h.key(key(Motion::LineStart));
    assert_eq!(value(&h, "Score"), "0 out of 5");

    // Display only: half star text, announced as an image, a click changes nothing.
    let avg = node(&h, "Average");
    assert_eq!(avg.props.role, SemanticsRole::Image);
    assert_eq!(avg.props.value.as_deref(), Some("4.5 out of 5"));
    h.click(at(&avg));
    assert_eq!(value(&h, "Average"), "4.5 out of 5");
}

// ----- NumberStepper -------------------------------------------------------------

fn stepper_root() -> impl IntoWidget {
    let v = create_signal(9.0f64);
    column(vec![
        number_stepper(v.get())
            .label("Quantity")
            .min(0.0)
            .max(10.0)
            .on_changed(move |n| {
                NUM.with(|c| c.set(n));
                v.set(n);
            })
            .into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn number_stepper_buttons_keys_bounds_and_typed_commit() {
    let mut h = start();
    NUM.with(|c| c.set(f64::NAN));
    h.mount(stepper_root);
    h.draw();

    h.click(at(&node(&h, "Increase quantity")));
    assert_eq!(NUM.with(Cell::get), 10.0);
    // At the maximum the Increase button is off: pressing it changes nothing.
    NUM.with(|c| c.set(f64::NAN));
    h.click(at(&node(&h, "Increase quantity")));
    assert!(NUM.with(Cell::get).is_nan(), "Increase is disabled at max");
    assert!(node(&h, "Increase quantity").props.disabled);
    h.click(at(&node(&h, "Decrease quantity")));
    assert_eq!(NUM.with(Cell::get), 9.0);

    // Focus the field: Up/Down arrows step it, the bound is kept.
    h.click(at(&node(&h, "Quantity")));
    h.key(key(Motion::Up));
    assert_eq!(NUM.with(Cell::get), 10.0);
    h.key(key(Motion::Up));
    assert_eq!(NUM.with(Cell::get), 10.0, "clamped to max");
    h.key(key(Motion::Down));
    assert_eq!(NUM.with(Cell::get), 9.0);

    // Typing then Enter commits the typed number (clamped).
    h.key(KeyInput::SelectAll);
    h.key(KeyInput::Insert("42".into()));
    h.key(KeyInput::Enter);
    assert_eq!(NUM.with(Cell::get), 10.0, "typed 42 is clamped to max 10");
}

fn decimal_root() -> impl IntoWidget {
    let v = create_signal(0.2f64);
    number_stepper(v.get())
        .label("Rate")
        .step(0.1)
        .on_changed(move |n| {
            NUM.with(|c| c.set(n));
            v.set(n);
        })
        .into_widget()
}

#[test]
fn number_stepper_decimals_do_not_drift() {
    let mut h = start();
    h.mount(decimal_root);
    h.draw();
    h.click(at(&node(&h, "Increase rate")));
    assert_eq!(NUM.with(Cell::get), 0.3, "0.2 + 0.1 is exactly 0.3");
}

// ----- Segmented -----------------------------------------------------------------

fn segmented_root() -> impl IntoWidget {
    let v = create_signal("Week".to_string());
    segmented(["Day", "Week", "Month"])
        .label("Range")
        .value(v.get())
        .on_changed(move |s| {
            PICKED.with(|p| *p.borrow_mut() = s.to_string());
            v.set(s.to_string());
        })
}

#[test]
fn segmented_picks_by_value() {
    let mut h = start();
    PICKED.with(|p| p.borrow_mut().clear());
    h.mount(segmented_root);
    h.draw();
    h.click(at(&node(&h, "Month")));
    assert_eq!(PICKED.with(|p| p.borrow().clone()), "Month");
    h.click(at(&node(&h, "Day")));
    assert_eq!(PICKED.with(|p| p.borrow().clone()), "Day");
    assert!(h.find_text("Week"), "all segments stay drawn");
}

// ----- ThemeSwitcher -------------------------------------------------------------

fn switcher_root() -> impl IntoWidget {
    theme_switcher()
}

#[test]
fn theme_switcher_sets_the_theme_mode() {
    let mut h = start();
    set_theme_mode(ThemeMode::System);
    h.mount(switcher_root);
    h.draw();
    h.click(at(&node(&h, "Dark")));
    assert_eq!(theme_mode(), ThemeMode::Dark);
    h.click(at(&node(&h, "Light")));
    assert_eq!(theme_mode(), ThemeMode::Light);
    h.click(at(&node(&h, "System")));
    assert_eq!(theme_mode(), ThemeMode::System);
}

// ----- Stat ----------------------------------------------------------------------

fn color_of(h: &Harness, s: &str) -> pebbles_foundation::Color {
    let id = h.find_all_text(s).into_iter().next().unwrap_or_else(|| panic!("no text {s:?}"));
    h.object::<RenderParagraph>(id).style.color
}

fn stat_root() -> impl IntoWidget {
    column(vec![
        stat("Revenue", "$12,400").delta("12.5%").trend(Trend::Up).helper("from last month").into_widget(),
        stat("Errors", "31").delta("8%").trend(Trend::Up).good_when(Trend::Down).into_widget(),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn stat_shows_figure_change_and_colours_by_good_news() {
    let mut h = start();
    h.mount(stat_root);
    h.draw();
    assert!(h.find_text("$12,400") && h.find_text("from last month"));
    assert_eq!(node(&h, "Revenue: $12,400, up 12.5% from last month").props.role, SemanticsRole::Group);
    // Up is good for revenue (green), bad for errors (red).
    let c = pebbles_widgets::theme::theme().colors;
    assert_eq!(color_of(&h, "12.5%"), c.success);
    assert_eq!(color_of(&h, "8%"), c.destructive);
}

// ----- Form ----------------------------------------------------------------------

fn form_root() -> impl IntoWidget {
    form()
        .field("email", field(text_field()).label("Email"))
        .cancel_label("Cancel")
        .on_submit(|| FORM.with(|f| f.borrow_mut().push("submit")))
        .on_cancel(|| FORM.with(|f| f.borrow_mut().push("cancel")))
}

fn form_error_root() -> impl IntoWidget {
    form()
        .field("email", field(text_field()).label("Email"))
        .error("email", "Already taken")
        .on_submit(|| FORM.with(|f| f.borrow_mut().push("submit")))
}

#[test]
fn form_submits_cancels_and_holds_submit_while_a_server_error_shows() {
    FORM.with(|f| f.borrow_mut().clear());
    let mut h = start();
    h.mount(form_root);
    h.draw();
    h.click(at(&node(&h, "Save")));
    h.click(at(&node(&h, "Cancel")));
    assert_eq!(FORM.with(|f| f.borrow().clone()), vec!["submit", "cancel"]);

    FORM.with(|f| f.borrow_mut().clear());
    let mut h = start();
    h.mount(form_error_root);
    h.draw();
    assert!(h.find_text("Already taken"), "the error sits under its field");
    h.click(at(&node(&h, "Save")));
    assert!(FORM.with(|f| f.borrow().is_empty()), "submit is held while an error shows");
}

// ----- Region --------------------------------------------------------------------

fn region_root() -> impl IntoWidget {
    column(vec![region(RegionArea::Header).child(text("Orders")).into_widget()])
        .cross_axis_alignment(CrossAxisAlignment::Start)
}

#[test]
fn region_pads_and_names_its_area() {
    let mut h = start();
    h.mount(region_root);
    h.draw();
    let header = node(&h, "Header");
    let label = h.size_of(h.find_all_text("Orders")[0]);
    // 10 px above and below the child, plus the 1 px bottom rule.
    assert!(
        (header.bounds.height() - (label.height + 21.0)).abs() < 0.5,
        "header is {} high for a {} line",
        header.bounds.height(),
        label.height
    );
}

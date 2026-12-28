//! UI2: fields fill with `Colors::input_background`, border with `input`, nudge the border on
//! hover; an Outline button wears the same border and a Secondary one is filled.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Alignment, Offset, palette};
use pebbles_render::RenderDecoratedBox;
use pebbles_testing::Harness;
use pebbles_widgets::{
    ButtonVariant, Theme, align, button, combobox, multi_select, select, set_theme, text_field,
};

fn decorated(h: &Harness) -> Vec<pebbles_render::BoxDecoration> {
    h.find_all::<RenderDecoratedBox>()
        .into_iter()
        .map(|id| h.object::<RenderDecoratedBox>(id).decoration.clone())
        .collect()
}

#[test]
fn field_select_and_outline_button_use_the_input_tokens() {
    let mut t = Theme::dark();
    t.colors.input_background = palette::BLUE;
    t.colors.input = palette::RED;
    let fill = t.colors.secondary;
    set_theme(t);

    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, text_field().value("a").width(200.0).into_widget()));
    h.draw();
    let field = decorated(&h)
        .into_iter()
        .find(|d| d.color == Some(palette::BLUE))
        .expect("the field fills with input_background");
    assert_eq!(field.border.expect("border").top.color, palette::RED, "border = input");

    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, select(["a", "b"]).width(200.0).into_widget()));
    h.draw();
    assert!(decorated(&h).iter().any(|d| d.color == Some(palette::BLUE)), "select fill");

    let shown = |v: ButtonVariant| {
        let mut h = Harness::new().window(300.0, 200.0);
        h.mount_widget(align(Alignment::TOP_LEFT, button("Go").variant(v).into_widget()));
        h.draw();
        decorated(&h)
    };
    let outline = shown(ButtonVariant::Outline);
    let edge = outline.iter().find_map(|d| d.border).expect("outline has a border");
    assert_eq!(edge.top.color, palette::RED, "border = input");
    let secondary = shown(ButtonVariant::Secondary);
    assert!(secondary.iter().any(|d| d.color == Some(fill)), "secondary is filled");
    assert!(secondary.iter().all(|d| d.border.is_none()), "secondary has no border");
    set_theme(Theme::dark());
}

#[test]
fn hovering_a_field_moves_its_border_toward_the_text_colour() {
    set_theme(Theme::dark());
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, text_field().value("a").width(200.0).into_widget()));
    let border = |h: &mut Harness| {
        h.draw();
        decorated(h).into_iter().find_map(|d| d.border.map(|b| b.top.color)).expect("border")
    };
    let rest = border(&mut h);
    h.hover(Offset::new(60.0, 14.0));
    let hot = border(&mut h);
    assert_ne!(rest, hot, "hover changes the border");
}

#[test]
fn hovering_a_select_moves_its_border_toward_the_text_colour() {
    set_theme(Theme::dark());
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(Alignment::TOP_LEFT, select(["a", "b"]).width(200.0).into_widget()));
    let border = |h: &mut Harness| {
        h.draw();
        decorated(h).into_iter().find_map(|d| d.border.map(|b| b.top.color)).expect("border")
    };
    let rest = border(&mut h);
    h.hover(Offset::new(60.0, 14.0));
    let hot = border(&mut h);
    assert_ne!(rest, hot, "hover changes the select's border");
}

/// The searchable pickers answer to the pointer as the select does, and are at rest again when it leaves.
#[test]
fn hovering_a_searchable_picker_moves_its_border_toward_the_text_colour() {
    set_theme(Theme::dark());
    for many in [false, true] {
        let mut h = Harness::new().window(300.0, 200.0);
        let picker =
            if many { multi_select(["a", "b"]).into_widget() } else { combobox(["a", "b"]).into_widget() };
        h.mount_widget(align(Alignment::TOP_LEFT, picker));
        let border = |h: &mut Harness| {
            h.draw();
            decorated(h).into_iter().find_map(|d| d.border.map(|b| b.top.color)).expect("border")
        };
        let rest = border(&mut h);
        h.hover(Offset::new(60.0, 14.0));
        assert_ne!(rest, border(&mut h), "hover changes the border (many: {many})");
        h.hover(Offset::new(60.0, 180.0));
        assert_eq!(rest, border(&mut h), "at rest again (many: {many})");
    }
}

#[test]
fn the_placeholder_token_is_the_muted_foreground() {
    set_theme(Theme::dark());
    let c = pebbles_widgets::theme().colors;
    assert_eq!(c.placeholder(), c.muted_foreground);
}

thread_local! { static TICK: pebbles_core::Signal<u32> = pebbles_core::create_signal(0); }

fn themed_select() -> pebbles_widgets::Container {
    let _ = pebbles_widgets::theme(); // subscribe: a theme switch re-renders (and re-creates) the select
    let _ = TICK.with(|t| t.get()); // a second trigger so the owner can re-render apart from the theme
    pebbles_widgets::container().child(select(["a", "b"]).width(200.0))
}

#[test]
fn switching_theme_while_a_select_is_open_does_not_panic() {
    set_theme(Theme::dark());
    let mut h = Harness::new().window(300.0, 200.0);
    h.mount(themed_select);
    h.draw();
    h.tap(Offset::new(60.0, 14.0));
    h.frames(3);
    assert!(pebbles_widgets::overlay::is_open(), "the select's list is open");
    set_theme(Theme::light());
    TICK.with(|t| t.set(1));
    h.frames(3);
    set_theme(Theme::dark());
}

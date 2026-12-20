//! UI2: fields fill with `Colors::input_background`, border with `input`, nudge the border on
//! hover, and Secondary buttons are outlined.

use pebbles_core::IntoWidget;
use pebbles_foundation::{Alignment, Offset, palette};
use pebbles_render::RenderDecoratedBox;
use pebbles_testing::Harness;
use pebbles_widgets::{ButtonVariant, Theme, align, button, select, set_theme, text_field};

fn decorated(h: &Harness) -> Vec<pebbles_render::BoxDecoration> {
    h.find_all::<RenderDecoratedBox>().into_iter().map(|id| h.object::<RenderDecoratedBox>(id).decoration.clone()).collect()
}

#[test]
fn field_select_and_secondary_button_use_the_input_tokens() {
    let mut t = Theme::dark();
    t.colors.input_background = palette::BLUE;
    t.colors.input = palette::RED;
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

    let mut h = Harness::new().window(300.0, 200.0);
    h.mount_widget(align(
        Alignment::TOP_LEFT,
        button("Go").variant(ButtonVariant::Secondary).into_widget(),
    ));
    h.draw();
    let b = decorated(&h).into_iter().find(|d| d.border.is_some()).expect("secondary is outlined");
    assert!(b.color.is_none_or(|c| c.components[3] < 0.01), "secondary fill is transparent");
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

#[test]
fn the_placeholder_token_is_the_muted_foreground() {
    set_theme(Theme::dark());
    let c = pebbles_widgets::theme().colors;
    assert_eq!(c.placeholder(), c.muted_foreground);
}

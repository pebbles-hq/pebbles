//! DefaultTextStyle: a descendant `Text` inherits each property it didn't set,
//! explicit properties win, and nested providers compose.

use pebbles_core::{IntoWidget, Ui, component};
use pebbles_foundation::{Size, palette};
use pebbles_render::{RenderParagraph, TextEnv, TextStroke, TextStyle};
use pebbles_widgets::{Text, View, default_text_style, text};

/// Mount `root` and return the (single) resolved paragraph style.
fn paragraph_style(root: fn() -> pebbles_core::AnyWidget) -> pebbles_render::ParagraphStyle {
    let mut ui = Ui::new();
    let mut env = TextEnv::new();
    ui.mount_root(View::new(palette::WHITE, component(root)).into_widget());
    ui.layout(&mut env, Size::new(300.0, 200.0));
    let tree = ui.render_tree();
    let id = tree.find::<RenderParagraph>().expect("a paragraph");
    tree.object_ref(id).downcast_ref::<RenderParagraph>().expect("paragraph").style.clone()
}

fn inherited_root() -> pebbles_core::AnyWidget {
    default_text_style(text("hi")).size(28.0).color(palette::RED).into_widget()
}

#[test]
fn plain_text_inherits_size_and_color() {
    let s = paragraph_style(inherited_root);
    assert_eq!(s.font_size, 28.0, "inherited font size");
    assert_eq!(s.color, palette::RED, "inherited color");
}

fn explicit_wins_root() -> pebbles_core::AnyWidget {
    // The Text sets its own size (11) but not color → size stays 11, color inherits.
    default_text_style(text("hi").size(11.0)).size(28.0).color(palette::RED).into_widget()
}

#[test]
fn explicit_property_wins_over_inherited() {
    let s = paragraph_style(explicit_wins_root);
    assert_eq!(s.font_size, 11.0, "the Text's explicit size wins");
    assert_eq!(s.color, palette::RED, "the unset color still inherits");
}

fn nested_root() -> pebbles_core::AnyWidget {
    // Outer sets size 28; inner sets color BLUE. The text inherits both.
    default_text_style(default_text_style(text("hi")).color(palette::BLUE)).size(28.0).into_widget()
}

#[test]
fn nested_providers_compose() {
    let s = paragraph_style(nested_root);
    assert_eq!(s.font_size, 28.0, "size from the outer provider");
    assert_eq!(s.color, palette::BLUE, "color from the inner provider");
}

fn no_provider_root() -> pebbles_core::AnyWidget {
    text("hi").size(13.0).into_widget()
}

#[test]
fn without_a_provider_text_keeps_its_own_style() {
    let s = paragraph_style(no_provider_root);
    assert_eq!(s.font_size, 13.0, "no inheritance → the Text's own style");
}

fn unstyled_root() -> pebbles_core::AnyWidget {
    text("hi").into_widget()
}

/// Regression: with no `default_text_style` above it, unstyled text used to paint in
/// `ParagraphStyle::default()` black, unreadable on a dark theme. Like Flutter's root
/// `DefaultTextStyle` (from the theme), it now takes the theme's foreground colour.
#[test]
fn unstyled_text_takes_the_theme_foreground() {
    pebbles_widgets::set_theme(pebbles_widgets::Theme::dark());
    let dark = paragraph_style(unstyled_root);
    pebbles_widgets::set_theme(pebbles_widgets::Theme::light());
    let light = paragraph_style(unstyled_root);
    assert_eq!(dark.color, pebbles_widgets::Theme::dark().colors.foreground, "dark theme foreground");
    assert_eq!(light.color, pebbles_widgets::Theme::light().colors.foreground, "light theme foreground");
}

fn provider_at_root() -> pebbles_core::AnyWidget {
    default_text_style(text("hi")).size(20.0).into_widget()
}

#[test]
fn root_provider_without_color_keeps_the_theme_foreground() {
    pebbles_widgets::set_theme(pebbles_widgets::Theme::dark());
    let s = paragraph_style(provider_at_root);
    pebbles_widgets::set_theme(pebbles_widgets::Theme::light());
    assert_eq!(s.font_size, 20.0);
    assert_eq!(s.color, pebbles_widgets::Theme::dark().colors.foreground);
}

fn unstyled_rich_root() -> pebbles_core::AnyWidget {
    pebbles_widgets::text_rich(vec![pebbles_widgets::span("hi")]).into_widget()
}

/// Regression: `text_rich` with no base colour painted `ParagraphStyle::default()` black.
/// Like Flutter's `Text.rich` (which merges with `DefaultTextStyle`), it now inherits the
/// ambient style — the theme foreground at the root.
#[test]
fn unstyled_rich_text_takes_the_theme_foreground() {
    pebbles_widgets::set_theme(pebbles_widgets::Theme::dark());
    let s = paragraph_style(unstyled_rich_root);
    pebbles_widgets::set_theme(pebbles_widgets::Theme::light());
    assert_eq!(s.color, pebbles_widgets::Theme::dark().colors.foreground);
}

fn rich_under_provider() -> pebbles_core::AnyWidget {
    default_text_style(pebbles_widgets::text_rich(vec![pebbles_widgets::span("hi")]).size(13.0))
        .size(28.0)
        .color(palette::RED)
        .into_widget()
}

#[test]
fn rich_text_inherits_unset_properties_and_keeps_explicit_ones() {
    let s = paragraph_style(rich_under_provider);
    assert_eq!(s.color, palette::RED, "inherited colour");
    assert_eq!(s.font_size, 13.0, "explicit size wins");
}

fn fade() -> pebbles_render::Gradient {
    pebbles_render::Gradient::horizontal([palette::RED, palette::BLUE])
}

/// A line round the letters is inherited, and a text's own one wins.
#[test]
fn a_line_round_the_letters_is_inherited() {
    fn thin() -> TextStroke {
        TextStroke::new(1.0, palette::RED)
    }
    fn under(t: Text) -> pebbles_core::AnyWidget {
        default_text_style(t).text_style(&TextStyle::new().stroke(thin())).into_widget()
    }
    assert_eq!(paragraph_style(|| under(text("hi"))).stroke, Some(thin()));
    assert_eq!(paragraph_style(|| under(text("hi").stroke(thin().behind()))).stroke, Some(thin().behind()));
}

/// A gradient is inherited like a colour, and a text with a colour of its own is that colour.
#[test]
fn a_gradient_is_inherited_until_a_colour_is_set() {
    let s = paragraph_style(|| {
        default_text_style(text("hi")).text_style(&TextStyle::new().gradient(fade())).into_widget()
    });
    assert_eq!(s.gradient, Some(fade()));
    let s = paragraph_style(|| {
        default_text_style(text("hi").color(palette::RED))
            .text_style(&TextStyle::new().gradient(fade()))
            .into_widget()
    });
    assert_eq!((s.gradient, s.color), (None, palette::RED));
    // Both on one text: the gradient shows, in whichever order they were set.
    let s = paragraph_style(|| text("hi").gradient(fade()).color(palette::RED).into_widget());
    assert_eq!(s.gradient, Some(fade()));
    // Merging styles goes the same way.
    let base = TextStyle::new().gradient(fade());
    assert_eq!(base.merge(&TextStyle::new().color(palette::RED)).gradient, None);
    assert_eq!(base.merge(&TextStyle::new().font_size(20.0)).gradient, Some(fade()));
}

//! PF1: one `TextStyle` (Flutter's) for a text, a span, a paragraph and a subtree.

use pebbles_core::{AnyWidget, IntoWidget};
use pebbles_foundation::{Offset, Size, palette};
use pebbles_render::{
    FontFeature, FontStyle, FontWeight, ParagraphStyle, RenderParagraph, TextDecoration, TextDecorationStyle,
    TextShadow, TextStyle,
};
use pebbles_testing::Harness;
use pebbles_widgets::{center, default_text_style, span, text, text_rich};

/// The laid-out paragraph's style, spans and size.
fn laid(root: fn() -> AnyWidget) -> (ParagraphStyle, Vec<pebbles_render::TextSpanStyle>, Size) {
    let mut h = Harness::new();
    h.mount(root);
    h.draw();
    let id = h.find::<RenderParagraph>().expect("a paragraph");
    let p = h.object::<RenderParagraph>(id);
    (p.style.clone(), p.spans.clone(), h.size_of(id))
}

fn shadow() -> TextShadow {
    TextShadow { offset: Offset::new(1.0, 2.0), blur_sigma: 3.0, color: palette::BLACK }
}

fn full() -> TextStyle {
    TextStyle::new()
        .color(palette::RED)
        .background_color(palette::BLUE)
        .font_size(22.0)
        .font_weight(FontWeight::W600)
        .font_style(FontStyle::Italic)
        .letter_spacing(1.5)
        .word_spacing(4.0)
        .height(1.7)
        .decoration(TextDecoration::combine(&[TextDecoration::OVERLINE, TextDecoration::UNDERLINE]))
        .decoration_color(palette::BLUE)
        .decoration_style(TextDecorationStyle::Wavy)
        .decoration_thickness(2.0)
        .font_family("Nope")
        .font_family_fallback(["Lora"])
        .shadows([shadow()])
        .font_features([FontFeature { tag: *b"tnum", value: 1 }])
}

fn check(s: &ParagraphStyle) {
    assert_eq!((s.color, s.background), (palette::RED, Some(palette::BLUE)));
    assert_eq!((s.font_size, s.weight, s.italic), (22.0, 600.0, true));
    assert_eq!((s.letter_spacing, s.word_spacing, s.line_height), (1.5, 4.0, 1.7));
    assert_eq!((s.underline, s.overline, s.strikethrough), (true, true, false));
    assert_eq!((s.decoration_color, s.decoration_style), (Some(palette::BLUE), TextDecorationStyle::Wavy));
    assert_eq!(s.decoration_thickness, 2.0);
    assert_eq!(s.font_family.as_deref(), Some("\"Nope\", \"Lora\""));
    assert_eq!((s.shadows.len(), s.font_features.len()), (1, 1));
}

#[test]
fn a_text_takes_every_setting() {
    check(&laid(|| text("Hi there").text_style(&full()).into_widget()).0);
}

#[test]
fn a_subtree_hands_every_setting_down() {
    check(&laid(|| default_text_style(text("Hi there")).text_style(&full()).into_widget()).0);
}

#[test]
fn what_a_style_leaves_out_comes_from_around_it() {
    let (s, ..) = laid(|| {
        let own = TextStyle::new().font_size(11.0).decoration(TextDecoration::NONE);
        default_text_style(text("Hi").text_style(&own)).text_style(&full()).into_widget()
    });
    assert_eq!((s.font_size, s.color), (11.0, palette::RED));
    assert_eq!((s.underline, s.overline, s.shadows.len()), (false, false, 1), "NONE takes the lines away");
}

#[test]
fn a_style_that_does_not_inherit_starts_from_the_defaults() {
    let (s, ..) = laid(|| {
        let own = TextStyle::new().inherit(false).font_size(11.0);
        default_text_style(text("Hi").text_style(&own)).text_style(&full()).into_widget()
    });
    assert_eq!((s.font_size, s.weight, s.italic, s.underline), (11.0, 400.0, false, false));
    assert_eq!((s.font_family, s.background, s.shadows.len()), (None, None, 0));
}

/// `paragraph_style` dropped the settings that had no mark of their own (overline, word spacing, …).
#[test]
fn paragraph_style_keeps_every_setting() {
    let (s, ..) = laid(|| {
        text("Hi")
            .paragraph_style(ParagraphStyle {
                overline: true,
                word_spacing: 7.0,
                ..ParagraphStyle::default()
            })
            .into_widget()
    });
    assert_eq!((s.overline, s.word_spacing), (true, 7.0));
}

#[test]
fn a_span_takes_the_same_style_over_its_paragraph() {
    let (_, spans, _) =
        laid(|| text_rich(vec![span("one "), span("two").text_style(&full())]).size(14.0).into_widget());
    let s = &spans[1];
    assert_eq!(
        (s.size, s.weight, s.letter_spacing, s.line_height),
        (Some(22.0), Some(600.0), Some(1.5), Some(1.7))
    );
    assert_eq!(
        (s.font_style, s.background, s.shadows.len()),
        (Some(FontStyle::Italic), Some(palette::BLUE), 1)
    );
    assert!(s.decoration.is_some_and(|d| d.overline && d.underline));
}

/// A paragraph at its own size.
fn hugged(spans: Vec<pebbles_widgets::TextSpan>) -> AnyWidget {
    center(text_rich(spans).size(16.0)).into_widget()
}

#[test]
fn a_spans_letter_spacing_and_height_change_the_layout() {
    let plain = laid(|| hugged(vec![span("aaaa"), span("bbbb")])).2;
    let wide = laid(|| hugged(vec![span("aaaa"), span("bbbb").letter_spacing(5.0)])).2;
    let high = laid(|| hugged(vec![span("aaaa"), span("bbbb").line_height(3.0)])).2;
    assert!((wide.width - plain.width - 20.0).abs() < 1.0, "4 letters x 5: {plain:?} {wide:?}");
    assert!((high.height - 48.0).abs() < 1.0, "16 x 3: {high:?}");
}

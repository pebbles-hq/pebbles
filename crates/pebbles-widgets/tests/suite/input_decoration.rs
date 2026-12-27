//! PF5: Flutter's `InputDecoration` on every input, its line per state, and a press that finds its letter.

use pebbles_core::{AnyWidget, IntoWidget};
use pebbles_foundation::{Alignment, Color, EdgeInsets, Offset, Rect};
use pebbles_render::{
    BorderSide, FontStyle, FontWeight, RenderDecoratedBox, RenderParagraph, RenderTextField, TextStyle,
    tabler,
};
use pebbles_testing::Harness;
use pebbles_widgets::{
    InputBorder, InputDecoration, WidgetState as S, WidgetStateProperty as P, align, combobox, container,
    date_field, multi_select, select, text_area, text_field, time_field,
};

const SLATE: Color = Color::from_rgb8(148, 163, 184);
const BLUE: Color = Color::from_rgb8(37, 99, 235);
const RED: Color = Color::from_rgb8(220, 38, 38);
const PALE: Color = Color::from_rgb8(241, 245, 249);

fn side(c: Color, w: f64) -> BorderSide {
    BorderSide::new(c, w)
}

/// An underlined, filled input with room of its own.
fn lined() -> InputDecoration {
    InputDecoration::new()
        .fill_color(P::all(PALE).when(S::Disabled, SLATE))
        .content_padding(EdgeInsets::symmetric(16.0, 12.0))
        .enabled_border(InputBorder::underline(side(SLATE, 1.0)))
        .focused_border(InputBorder::underline(side(BLUE, 3.0)))
        .error_border(InputBorder::underline(side(RED, 2.0)))
}

fn harness(root: fn() -> AnyWidget) -> Harness {
    let mut h = Harness::new().window(400.0, 260.0);
    h.mount(root);
    h.settle();
    h.draw();
    h
}

fn placed(w: impl IntoWidget) -> AnyWidget {
    align(Alignment::TOP_LEFT, container().width(300.0).child(w)).into_widget()
}

/// The input's box: its fill, the line over it, and where it is.
fn look(h: &Harness) -> (Option<Color>, Option<(BorderSide, BorderSide)>, Rect) {
    let id = h.find::<RenderDecoratedBox>().expect("a decorated box");
    let b = h.object::<RenderDecoratedBox>(id);
    let line = b.foreground.as_ref().and_then(|d| d.border).map(|b| (b.bottom, b.top));
    (b.decoration.color, line, h.rect_of(id))
}

#[test]
fn a_field_has_a_line_for_each_state_and_never_moves() {
    let mut h = harness(|| placed(text_field().value("abc").decoration(lined())));
    let (fill, line, at_rest) = look(&h);
    assert_eq!(fill, Some(PALE));
    let (bottom, top) = line.expect("the enabled line");
    assert_eq!((bottom.color, bottom.width, top.drawn()), (SLATE, 1.0, 0.0), "only under it");
    let text = h.rect_of(h.find::<RenderTextField>().unwrap());
    assert_eq!((text.x0 - at_rest.x0, text.y0 - at_rest.y0), (17.0, 13.0), "its room, and the line's");
    h.click(Offset::new(at_rest.x0 + 40.0, at_rest.y0 + 20.0));
    h.settle();
    let (_, line, focused) = look(&h);
    assert_eq!((line.unwrap().0.color, line.unwrap().0.width), (BLUE, 3.0));
    assert_eq!(focused, at_rest, "a thicker line moves nothing");
    assert_eq!(h.rect_of(h.find::<RenderTextField>().unwrap()), text);
}

#[test]
fn error_and_disabled_have_their_own() {
    let h = harness(|| placed(text_field().decoration(lined().error_text("Too short"))));
    assert_eq!(look(&h).1.unwrap().0.color, RED);
    assert!(h.find_text("Too short"));
    let h = harness(|| placed(text_field().decoration(lined()).disabled(true)));
    assert_eq!(look(&h).0, Some(SLATE), "the fill of a disabled one");
    // Without a line for it the shape of the enabled one stays.
    let line = look(&h).1.unwrap();
    assert!(line.0.width > 0.0 && line.1.drawn() == 0.0, "{line:?}");
}

#[test]
fn a_border_gives_the_shape_and_the_field_its_colours() {
    let h = harness(|| {
        let d = InputDecoration::new().border(InputBorder::outline(side(RED, 9.0), 14.0));
        placed(text_field().decoration(d))
    });
    let id = h.find::<RenderDecoratedBox>().unwrap();
    let b = h.object::<RenderDecoratedBox>(id);
    let line = b.foreground.as_ref().unwrap();
    assert_eq!(line.radius.max(), 14.0);
    assert_eq!(line.border.unwrap().top.width, 1.0, "as Flutter: the shape only");
    assert_ne!(line.border.unwrap().top.color, RED);
}

#[test]
fn texts_take_their_styles_and_win_over_the_setters() {
    let h = harness(|| {
        let d = InputDecoration::new()
            .label_text("Price")
            .label_style(TextStyle::new().font_size(20.0).font_weight(FontWeight::BOLD))
            .helper_text("Without tax")
            .helper_style(TextStyle::new().color(BLUE))
            .counter_text("3 / 10")
            .prefix_text("EUR")
            .suffix_text("net");
        placed(text_field().label("Old").helper("Old help").decoration(d))
    });
    for t in ["Price", "Without tax", "3 / 10", "EUR", "net"] {
        assert!(h.find_text(t), "{t}");
    }
    assert!(!h.find_text("Old") && !h.find_text("Old help"));
    let style = |t: &str| {
        let id = h.find_all_text(t)[0];
        h.object::<RenderParagraph>(id).style.clone()
    };
    assert_eq!((style("Price").font_size, style("Price").weight), (20.0, 700.0));
    assert_eq!(style("Without tax").color, BLUE);
}

#[test]
fn the_typed_text_and_the_hint_have_their_own_style() {
    let typed = harness(|| {
        let s =
            TextStyle::new().font_size(22.0).color(BLUE).font_style(FontStyle::Italic).letter_spacing(2.0);
        placed(text_field().value("abc").text_style(s).cursor_color(RED).cursor_width(3.0))
    });
    let f = typed.object::<RenderTextField>(typed.find::<RenderTextField>().unwrap());
    assert_eq!(
        (f.style.font_size, f.style.color, f.style.italic, f.style.letter_spacing),
        (22.0, BLUE, true, 2.0)
    );
    assert_eq!((f.style.caret_color, f.style.caret_width), (RED, 3.0));
    let empty = harness(|| {
        let d = InputDecoration::new()
            .hint_text("Name")
            .hint_style(TextStyle::new().color(SLATE).font_style(FontStyle::Italic));
        placed(text_field().decoration(d))
    });
    let f = empty.object::<RenderTextField>(empty.find::<RenderTextField>().unwrap());
    assert_eq!((f.placeholder.as_str(), f.style.placeholder_color, f.style.italic), ("Name", SLATE, true));
}

/// A press lands on the letter under it, also behind an icon, a prefix and room of its own.
#[test]
fn a_press_finds_its_letter_behind_a_prefix() {
    let mut h = harness(|| {
        let d = lined().prefix_icon(tabler::CHECK).prefix_text("https://");
        placed(text_field().value("wwwwwwwwww").decoration(d))
    });
    let t = h.rect_of(h.find::<RenderTextField>().unwrap());
    let id = h.object::<RenderTextField>(h.find::<RenderTextField>().unwrap()).field_id;
    let third = pebbles_render::text_edit::caret_rect(id, 3).unwrap();
    h.click(Offset::new(t.x0 + third.x0 + 1.0, (t.y0 + t.y1) / 2.0));
    h.settle();
    let f = h.object::<RenderTextField>(h.find::<RenderTextField>().unwrap());
    assert_eq!((f.anchor, f.focus), (3, 3));
}

#[test]
fn a_text_area_keeps_its_lines() {
    let h = harness(|| placed(text_area(4).decoration(lined())));
    let r = look(&h).2;
    let line =
        1.3 * f64::from(h.object::<RenderTextField>(h.find::<RenderTextField>().unwrap()).style.font_size);
    assert!((r.height() - (4.0 * line + 26.0)).abs() < 1.0, "{r:?} for lines of {line}");
}

#[test]
fn every_other_input_takes_it() {
    macro_rules! check {
        ($name:literal, $w:expr) => {{
            let h = harness(|| {
                let d = lined().label_text("Pick").helper_text("One of them").prefix_icon(tabler::CHECK);
                placed($w.decoration(d))
            });
            let (fill, line, _) = look(&h);
            assert_eq!(fill, Some(PALE), $name);
            assert_eq!(line.expect($name).0.color, SLATE, $name);
            assert!(h.find_text("Pick") && h.find_text("One of them"), $name);
        }};
    }
    check!("select", select(["a", "b"]));
    check!("combobox", combobox(["a", "b"]));
    check!("multi_select", multi_select(["a", "b"]));
    check!("date_field", date_field());
    check!("time_field", time_field());
}

/// The list opens right under a select that its decoration made higher.
#[test]
fn a_select_opens_under_its_own_height() {
    let mut h = harness(|| {
        let d = InputDecoration::new().content_padding(EdgeInsets::symmetric(16.0, 30.0));
        placed(select(["first", "second"]).decoration(d))
    });
    let r = look(&h).2;
    assert!(r.height() > 60.0);
    h.click(Offset::new(r.x0 + 30.0, r.y0 + 30.0));
    h.settle();
    let row = h.find_all_text("second").last().copied().expect("the open list");
    assert!(h.rect_of(row).y0 >= r.y1 || h.rect_of(row).y1 <= r.y0, "beside it, not over it");
}

#[test]
fn collapsed_is_the_text_alone() {
    let h = harness(|| placed(text_field().decoration(InputDecoration::collapsed("Search"))));
    let (fill, line, _) = look(&h);
    assert_eq!((fill, line), (None, None));
}

//! PF9: the ready-made widgets take a style for each of their parts. What is said is what is drawn, the rest stays the theme's.

use pebbles_core::{AnyWidget, IntoWidget, children};
use pebbles_foundation::{Alignment, Color};
use pebbles_render::{
    Border, BorderRadius, BorderSide, BoxDecoration, FontWeight, RenderDecoratedBox, RenderIcon,
    RenderParagraph, TextStyle, tabler,
};
use pebbles_testing::Harness;
use pebbles_widgets::{
    Style, alert, align, avatar, badge, banner, breadcrumb, card, column, empty, field, input_otp,
    number_stepper, rating, skeleton, stat, status_bar, step, stepper, style, text, timeline, timeline_item,
    toolbar,
};

const BLUE: Color = Color::from_rgb8(37, 99, 235);
const PINK: Color = Color::from_rgb8(219, 39, 119);
const GOLD: Color = Color::from_rgb8(217, 119, 6);

fn harness(root: fn() -> AnyWidget) -> Harness {
    let mut h = Harness::new().window(600.0, 500.0);
    h.mount(root);
    h.settle();
    h
}
fn at(w: impl IntoWidget) -> AnyWidget {
    align(Alignment::TOP_LEFT, w).into_widget()
}
fn look() -> TextStyle {
    TextStyle::new().color(PINK).font_size(21.0).font_weight(FontWeight::BOLD)
}
fn surface() -> Style {
    style().background(GOLD).radius_all(7.0)
}
/// Size and colour of the text that reads `s`.
fn text_of(h: &Harness, s: &str) -> (f32, Color) {
    let id = h
        .find_all::<RenderParagraph>()
        .into_iter()
        .find(|id| h.object::<RenderParagraph>(*id).text == s)
        .unwrap_or_else(|| panic!("no text {s}"));
    let p = h.object::<RenderParagraph>(id);
    (p.style.font_size, p.style.color)
}
fn styled(h: &Harness, s: &str) {
    assert_eq!(text_of(h, s), (21.0, PINK), "{s}");
}
fn plain(h: &Harness, s: &str) {
    assert_ne!(text_of(h, s), (21.0, PINK), "{s}");
}
fn boxes(h: &Harness, c: Color) -> Vec<BoxDecoration> {
    h.find_all::<RenderDecoratedBox>()
        .into_iter()
        .map(|id| h.object::<RenderDecoratedBox>(id).decoration.clone())
        .filter(|d| d.color == Some(c))
        .collect()
}
fn icons(h: &Harness, c: Color) -> usize {
    h.find_all::<RenderIcon>().into_iter().filter(|id| h.object::<RenderIcon>(*id).color == c).count()
}

#[test]
fn cards_alerts_banners_and_badges() {
    fn a() -> AnyWidget {
        at(column(children![
            card().title("Card").description("Below").title_style(look()).child(text("body")),
            alert("Alert").description("Line").description_style(look()).icon(tabler::HEART).icon_color(BLUE),
            banner("Banner").icon(tabler::HEART).icon_color(BLUE).message_style(look()).style(surface()),
            badge("New").label_style(look()),
            avatar("RS").text_style(look()),
            skeleton(40.0, 10.0).color(BLUE).border_radius(BorderRadius::all(3.0)),
        ]))
    }
    let h = harness(a);
    for s in ["Card", "Line", "Banner", "New", "RS"] {
        styled(&h, s);
    }
    for s in ["Below", "Alert", "body"] {
        plain(&h, s);
    }
    assert_eq!(icons(&h, BLUE), 2);
    assert_eq!(boxes(&h, GOLD)[0].radius, BorderRadius::all(7.0));
    assert_eq!(boxes(&h, BLUE)[0].radius, BorderRadius::all(3.0));
}

#[test]
fn empty_states_figures_and_timelines() {
    fn a() -> AnyWidget {
        column(children![
            pebbles_widgets::container().height(180.0).child(
                empty()
                    .icon(tabler::HEART)
                    .title("Nothing")
                    .description("Yet")
                    .title_style(look())
                    .icon_color(BLUE)
                    .icon_background(GOLD)
            ),
            stat("Revenue", "12")
                .delta("3%")
                .helper("week")
                .value_style(look())
                .helper_style(look())
                .style(surface()),
            timeline()
                .item(timeline_item("One").time("Mar 4").description("First").color(BLUE))
                .item(timeline_item("Two"))
                .title_style(look())
                .time_style(look())
                .line_color(PINK),
        ])
        .into_widget()
    }
    let h = harness(a);
    for s in ["Nothing", "12", "week", "One", "Two", "Mar 4"] {
        styled(&h, s);
    }
    for s in ["Yet", "Revenue", "3%", "First"] {
        plain(&h, s);
    }
    assert_eq!((icons(&h, BLUE), boxes(&h, GOLD).len(), boxes(&h, BLUE).len()), (1, 2, 1));
}

#[test]
fn steps_trails_and_bars() {
    fn a() -> AnyWidget {
        at(column(children![
            stepper(vec![
                step("Cart", text("a")),
                step("Pay", text("b")).subtitle("Card"),
                step("Done", text("c"))
            ])
            .current(1)
            .active_color(BLUE)
            .inactive_color(GOLD)
            .title_style(look()),
            breadcrumb(vec!["Home".into(), "Shop".into()]).active_text_style(look()).separator_color(BLUE),
            toolbar(vec![text("tool").into_widget()]).style(style().background(PINK)),
            status_bar("Ready").text_style(look()),
        ]))
    }
    let h = harness(a);
    for s in ["Cart", "Pay", "Shop", "Ready"] {
        styled(&h, s);
    }
    for s in ["Card", "Home"] {
        plain(&h, s);
    }
    // Two circles and the line between the done steps; the third circle; the toolbar.
    assert_eq!(
        (boxes(&h, BLUE).len(), boxes(&h, GOLD).len(), boxes(&h, PINK).len(), icons(&h, BLUE)),
        (3, 1, 1, 1)
    );
}

#[test]
fn inputs() {
    fn a() -> AnyWidget {
        at(column(children![
            field(text("x")).label("Name").description("Help").label_style(look()),
            field(text("y")).label("Age").error("Wrong").error_style(look()),
            number_stepper(3.0).label("Count").helper("Few").helper_style(look()),
            rating(2.0).max(3).color(BLUE).empty_color(GOLD).icon_size(30.0),
            input_otp(3)
                .autofocus()
                .cell_size(50.0, 60.0)
                .cell_decoration(
                    BoxDecoration::new().color(GOLD).border(Border::all(BorderSide::new(BLUE, 1.0)))
                )
                .active_side(BorderSide::new(PINK, 3.0)),
        ]))
    }
    let mut h = harness(a);
    h.settle();
    for s in ["Name", "Wrong", "Few"] {
        styled(&h, s);
    }
    for s in ["Help", "Age", "Count"] {
        plain(&h, s);
    }
    assert_eq!((icons(&h, BLUE), icons(&h, GOLD)), (2, 3), "two lit stars over three outlines");
    let cells = boxes(&h, GOLD);
    let sides: Vec<Color> = cells.iter().map(|d| d.border.clone().unwrap().left.color).collect();
    assert_eq!(sides, [PINK, BLUE, BLUE], "the first cell is the one being filled");
}

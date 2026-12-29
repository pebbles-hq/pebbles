//! PF8: the styling parameters Flutter's other widgets have, one test per widget: what is set is what is drawn, and what isn't stays
//! the theme's.

use pebbles_core::{AnyWidget, IntoWidget};
use pebbles_foundation::{Color, EdgeInsets};
use pebbles_render::{
    BorderRadius, BorderSide, BoxDecoration, FontWeight, RenderDecoratedBox, RenderParagraph, RenderSpinner,
    TextStyle, tabler,
};
use pebbles_testing::Harness;
use pebbles_widgets::{
    ButtonStyle, OutlinedBorder, WidgetState as S, WidgetStateProperty as P, center, checkbox, chip, dialog,
    gap_h, list_tile, progress, radio, segmented, slider, spinner, switch, tabs, text, toggle,
};

const BLUE: Color = Color::from_rgb8(37, 99, 235);
const PINK: Color = Color::from_rgb8(219, 39, 119);
const GREY: Color = Color::from_rgb8(148, 163, 184);
const GOLD: Color = Color::from_rgb8(217, 119, 6);

fn harness(root: fn() -> AnyWidget) -> Harness {
    let mut h = Harness::new().window(500.0, 300.0);
    h.mount(root);
    h.settle();
    h
}

fn same(a: Option<Color>, b: Color) -> bool {
    a.is_some_and(|a| a.components.iter().zip(b.components).all(|(x, y)| (x - y).abs() < 0.01))
}

/// Every decoration on the screen with its size.
fn boxes(h: &Harness) -> Vec<(BoxDecoration, f64, f64)> {
    h.find_all::<RenderDecoratedBox>()
        .into_iter()
        .map(|id| {
            (h.object::<RenderDecoratedBox>(id).decoration.clone(), h.size_of(id).width, h.size_of(id).height)
        })
        .collect()
}

/// The first box filled with `c`.
fn filled(h: &Harness, c: Color) -> (BoxDecoration, f64, f64) {
    boxes(h)
        .into_iter()
        .find(|(d, ..)| same(d.color, c))
        .unwrap_or_else(|| panic!("nothing is filled with {c:?}: {:#?}", boxes(h)))
}

fn none(h: &Harness, c: Color) -> bool {
    boxes(h).iter().all(|(d, ..)| !same(d.color, c))
}

#[test]
fn a_checkbox_takes_its_fill_line_and_corners_per_state() {
    fn look(on: bool) -> AnyWidget {
        center(
            checkbox(on)
                .fill_color(P::all(GREY).when(S::Selected, BLUE))
                .side(P::all(BorderSide::new(GOLD, 3.0)).when(S::Selected, BorderSide::new(PINK, 1.0)))
                .shape(OutlinedBorder::rounded(7.0))
                .on_changed(|_| {}),
        )
        .into_widget()
    }
    let h = harness(|| look(true));
    let (d, ..) = filled(&h, BLUE);
    let side = d.border.unwrap().top;
    assert!(same(Some(side.color), PINK));
    assert_eq!((side.width, d.radius.top_left), (1.0, 7.0));
    let h = harness(|| look(false));
    assert_eq!(filled(&h, GREY).0.border.unwrap().top.width, 3.0);
}

#[test]
fn a_radio_takes_its_ring_its_ground_and_its_dot() {
    let h = harness(|| {
        center(radio(true).fill_color(PINK).background_color(GREY).inner_size(4.0).on_selected(|| {}))
            .into_widget()
    });
    assert!(same(Some(filled(&h, GREY).0.border.unwrap().top.color), PINK));
    assert_eq!((filled(&h, PINK).1, filled(&h, PINK).2), (4.0, 4.0));
}

#[test]
fn a_switch_takes_a_track_an_outline_and_an_icon() {
    fn look(on: bool) -> AnyWidget {
        center(
            switch(on)
                .track_colors(BLUE, GREY)
                .track_outline_color(GOLD)
                .track_outline_width(2.0)
                .thumb_icon(P::new().when(S::Selected, tabler::CHECK.into()))
                .on_changed(|| {}),
        )
        .into_widget()
    }
    let h = harness(|| look(true));
    let side = filled(&h, BLUE).0.border.unwrap().top;
    assert!(same(Some(side.color), GOLD) && side.width == 2.0);
    let icons = |h: &Harness| h.find_all::<RenderParagraph>().len();
    let off = harness(|| look(false));
    filled(&off, GREY);
    assert!(icons(&h) >= icons(&off));
}

#[test]
fn a_slider_takes_its_colours_and_sizes() {
    let h = harness(|| {
        center(
            slider(200.0)
                .value(50.0)
                .active_color(BLUE)
                .inactive_color(GREY)
                .thumb_color(PINK)
                .thumb_side(BorderSide::new(GOLD, 1.0))
                .track_height(10.0)
                .thumb_size(30.0),
        )
        .into_widget()
    });
    assert_eq!((filled(&h, GREY).1, filled(&h, GREY).2), (200.0, 10.0));
    assert_eq!(filled(&h, BLUE).2, 10.0);
    let (thumb, w, height) = filled(&h, PINK);
    assert_eq!((w, height, thumb.border.unwrap().top.width), (30.0, 30.0, 1.0));
}

#[test]
fn progress_takes_a_track_and_corners() {
    let h = harness(|| {
        center(progress(0.5, 100.0).color(BLUE).background_color(GREY).border_radius(BorderRadius::all(2.0)))
            .into_widget()
    });
    assert_eq!((filled(&h, GREY).0.radius.top_left, filled(&h, BLUE).1), (2.0, 50.0));
    let h = harness(|| center(spinner(40.0).background_color(GREY).stroke_width(6.0)).into_widget());
    let s = h.object::<RenderSpinner>(h.find::<RenderSpinner>().unwrap());
    assert_eq!((s.stroke_width, same(s.track, GREY)), (6.0, true));
}

#[test]
fn a_chip_takes_colours_per_state_corners_room_and_a_lift() {
    fn look(on: bool) -> AnyWidget {
        center(
            chip("Blue")
                .selected(on)
                .color(P::all(GREY).when(S::Selected, BLUE))
                .side(BorderSide::new(GOLD, 2.0))
                .shape(OutlinedBorder::rounded(5.0))
                .padding(EdgeInsets::symmetric(20.0, 20.0))
                .label_style(TextStyle::new().font_size(20.0).font_weight(FontWeight::BOLD))
                .elevation(4.0),
        )
        .into_widget()
    }
    let h = harness(|| look(true));
    let (d, _, height) = filled(&h, BLUE);
    assert_eq!((d.radius.top_left, d.border.unwrap().top.width, d.shadows.len()), (5.0, 2.0, 3));
    assert!(height > 50.0, "{height}");
    filled(&harness(|| look(false)), GREY);
}

#[test]
fn a_toggle_and_segments_take_a_button_style() {
    fn style() -> ButtonStyle {
        ButtonStyle::new()
            .background_color(P::all(GREY).when(S::Selected, BLUE))
            .foreground_color(P::all(GOLD).when(S::Selected, PINK))
            .side(BorderSide::new(PINK, 2.0))
            .shape(OutlinedBorder::rounded(9.0))
    }
    let h = harness(|| center(toggle(true, text("Bold")).style(style()).on_changed(|| {})).into_widget());
    let (d, ..) = filled(&h, BLUE);
    assert_eq!((d.radius.top_left, d.border.unwrap().top.width), (9.0, 2.0));
    let h = harness(|| center(segmented(["Day", "Week"]).value("Week").style(style())).into_widget());
    filled(&h, BLUE);
    filled(&h, GREY);
    assert!(
        boxes(&h)
            .iter()
            .any(|(d, ..)| d.radius.top_left == 9.0 && d.border.is_some_and(|b| b.top.width == 2.0)),
        "the strip has the line"
    );
}

#[test]
fn tabs_take_an_indicator_a_divider_and_label_styles() {
    fn base() -> pebbles_widgets::Tabs {
        tabs(0).tab("One", gap_h(1.0), || {}).tab("Two", gap_h(1.0), || {})
    }
    let h = harness(|| {
        base().active_color(BLUE).indicator_weight(5.0).divider(BorderSide::new(GOLD, 3.0)).into_widget()
    });
    assert!(
        boxes(&h).iter().any(|(d, ..)| d
            .border
            .is_some_and(|b| b.bottom.width == 3.0 && same(Some(b.bottom.color), GOLD)))
    );
    let h = harness(|| {
        base()
            .indicator(BoxDecoration::new().color(PINK).radius(BorderRadius::all(6.0)))
            .label_style(TextStyle::new().color(GOLD).font_size(22.0))
            .into_widget()
    });
    assert_eq!(filled(&h, PINK).0.radius.top_left, 6.0);
    let tall = h.find_all::<RenderParagraph>().into_iter().map(|id| h.size_of(id).height).collect::<Vec<_>>();
    assert!(tall[0] > tall[1], "only the selected label is larger: {tall:?}");
}

#[test]
fn a_list_row_takes_text_styles_and_a_least_height() {
    let h = harness(|| {
        center(
            list_tile("Title")
                .subtitle("More")
                .color(GREY)
                .title_text_style(TextStyle::new().font_size(24.0))
                .min_tile_height(90.0),
        )
        .into_widget()
    });
    assert_eq!(filled(&h, GREY).2, 90.0);
    let tall = h.find_all::<RenderParagraph>().into_iter().map(|id| h.size_of(id).height).collect::<Vec<_>>();
    assert!(tall[0] > 24.0 && tall[1] < 24.0, "{tall:?}");
}

#[test]
fn a_dialog_takes_corners_a_line_a_barrier_and_a_place() {
    let mut h = Harness::new().window(500.0, 300.0);
    h.mount(|| gap_h(1.0));
    dialog(gap_h(50.0))
        .width(200.0)
        .background(BLUE)
        .border_radius(BorderRadius::all(3.0))
        .side(BorderSide::new(GOLD, 2.0))
        .elevation(0.0)
        .barrier_color(PINK)
        .alignment(pebbles_foundation::Alignment::TOP_LEFT)
        .inset_padding(EdgeInsets::all(10.0))
        .open();
    h.settle();
    let id = h
        .find_all::<RenderDecoratedBox>()
        .into_iter()
        .find(|id| same(h.object::<RenderDecoratedBox>(*id).decoration.color, BLUE))
        .expect("the surface");
    let d = h.object::<RenderDecoratedBox>(id).decoration.clone();
    assert_eq!((d.radius.top_left, d.border.unwrap().top.width, d.shadows.len()), (3.0, 2.0, 0));
    assert_eq!((h.rect_of(id).x0, h.rect_of(id).y0, h.rect_of(id).width()), (10.0, 10.0, 200.0));
}

#[test]
fn nothing_set_changes_nothing() {
    let h = harness(|| center(checkbox(true).on_changed(|_| {})).into_widget());
    assert!(none(&h, BLUE) || same(Some(pebbles_widgets::theme().colors.primary), BLUE));
}

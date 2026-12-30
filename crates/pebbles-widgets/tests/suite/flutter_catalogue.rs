//! PF10: the widgets of Flutter's catalogue that Pebbles did not have, each used as a person would: pressed, typed into, turned.

use std::cell::RefCell;

use pebbles_core::{AnyWidget, IntoWidget, KeyInput, Signal, children, create_signal};
use pebbles_foundation::{Alignment, Color, CrossAxisAlignment, MainAxisAlignment, Offset, Size};
use pebbles_render::{
    RenderAnimatedSize, RenderDecoratedBox, RenderOverflowBar, RenderParagraph, RenderSpinner,
    RenderTextField,
};
use pebbles_testing::Harness;
use pebbles_widgets::{
    CarouselController, align, animated_fractionally_sized_box, animated_size, autocomplete, center, column,
    container, grid_paper, overflow_bar, page_indicator, page_view, slider, spinner, text,
    tween_animation_builder, use_carousel_controller, wheel_picker,
};

const BLUE: Color = Color::from_rgb8(37, 99, 235);
const PINK: Color = Color::from_rgb8(219, 39, 119);

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static BIG: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    static PAGES: RefCell<Option<CarouselController>> = const { RefCell::new(None) };
}

fn log(s: impl Into<String>) {
    LOG.with(|l| l.borrow_mut().push(s.into()));
}
fn logged() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}
fn big() -> Signal<bool> {
    BIG.with(|b| b.borrow().unwrap())
}

fn harness(root: fn() -> AnyWidget) -> Harness {
    logged();
    let mut h = Harness::new().window(500.0, 400.0);
    h.mount(root);
    h.settle();
    h.frames(2);
    h
}

#[test]
fn a_short_list_that_starts_further_down_is_there_from_the_first_frame() {
    fn look() -> AnyWidget {
        corner(wheel_picker((0..24).map(|h| format!("{h:02}"))).selected(9))
    }
    let mut h = Harness::new().window(500.0, 400.0);
    h.mount(look);
    h.frame();
    let nine = h
        .find_all::<RenderParagraph>()
        .into_iter()
        .find(|id| h.object::<RenderParagraph>(*id).text == "09")
        .unwrap();
    // The middle of the wheel: 72 to 108.
    let y = h.rect_of(nine).center().y;
    assert!((y - 90.0).abs() < 1.0, "{y}");
}

/// Lets `secs` pass, no more (`Harness::advance` waits for every animation too).
fn wait(h: &mut Harness, secs: f64) {
    for _ in 0..(secs / 0.016).round() as usize {
        h.tick(0.016);
    }
}

/// `w` at its own size in the top left corner.
fn corner(w: impl IntoWidget) -> AnyWidget {
    align(Alignment::TOP_LEFT, w).into_widget()
}

fn block(w: f64, h: f64, c: Color) -> AnyWidget {
    container().width(w).height(h).color(c).into_widget()
}

fn texts(h: &Harness) -> Vec<String> {
    h.find_all::<RenderParagraph>()
        .into_iter()
        .map(|id| h.object::<RenderParagraph>(id).text.clone())
        .collect()
}

fn boxes(h: &Harness, c: Color) -> Vec<Size> {
    h.find_all::<RenderDecoratedBox>()
        .into_iter()
        .filter(|id| h.object::<RenderDecoratedBox>(*id).decoration.color == Some(c))
        .map(|id| h.size_of(id))
        .collect()
}

#[test]
fn animated_size_goes_to_the_new_size_and_never_jumps() {
    fn look() -> AnyWidget {
        let on = create_signal(false);
        BIG.with(|b| *b.borrow_mut() = Some(on));
        let tall = if on.get() { 200.0 } else { 40.0 };
        center(animated_size(block(100.0, tall, BLUE)).duration(0.2)).into_widget()
    }
    let mut h = harness(look);
    let at = |h: &Harness| h.size_of(h.find::<RenderAnimatedSize>().unwrap()).height;
    assert_eq!(at(&h), 40.0, "at first it has its child's size at once");
    big().set(true);
    h.frame();
    assert!(at(&h) < 60.0, "the first frame keeps the old size, {}", at(&h));
    wait(&mut h, 0.1);
    let half = at(&h);
    assert!(half > 50.0 && half < 200.0, "on its way, {half}");
    h.settle();
    assert_eq!(at(&h), 200.0);
    big().set(false);
    h.settle();
    assert_eq!(at(&h), 40.0);
    assert!(!h.tick(0.016), "nothing moves any more");
}

#[test]
fn a_share_of_the_width_and_a_number_go_to_their_new_value() {
    fn look() -> AnyWidget {
        let on = create_signal(false);
        BIG.with(|b| *b.borrow_mut() = Some(on));
        let (share, total) = if on.get() { (1.0, 90.0) } else { (0.5, 10.0) };
        column(children![
            container().width(200.0).height(20.0).child(
                animated_fractionally_sized_box(block(10.0, 10.0, PINK))
                    .width_factor(share)
                    .height_factor(1.0)
                    .duration(0.2)
            ),
            tween_animation_builder(total, |v| text(format!("{v:.0}"))).duration(0.2),
        ])
        .into_widget()
    }
    let mut h = harness(look);
    assert_eq!(texts(&h), ["10"]);
    big().set(true);
    h.frame();
    wait(&mut h, 0.08);
    let now: f64 = texts(&h)[0].parse().unwrap();
    assert!(now > 10.0 && now < 90.0, "{now}");
    h.settle();
    assert_eq!(texts(&h), ["90"]);
}

#[test]
fn an_overflow_bar_is_a_row_or_a_column() {
    fn bar(w: f64) -> AnyWidget {
        container()
            .width(w)
            .child(
                overflow_bar(children![block(80.0, 30.0, BLUE), block(120.0, 30.0, PINK)])
                    .spacing(10.0)
                    .overflow_spacing(6.0)
                    .alignment(MainAxisAlignment::End)
                    .overflow_alignment(CrossAxisAlignment::End),
            )
            .into_widget()
    }
    let size = |root: fn() -> AnyWidget| {
        let h = harness(root);
        h.size_of(h.find::<RenderOverflowBar>().unwrap())
    };
    assert_eq!(size(|| column(children![bar(300.0)]).into_widget()), Size::new(300.0, 30.0));
    assert_eq!(size(|| column(children![bar(210.0)]).into_widget()), Size::new(210.0, 30.0), "it just fits");
    assert_eq!(size(|| column(children![bar(200.0)]).into_widget()), Size::new(200.0, 66.0));
}

#[test]
fn a_ring_shows_a_known_part_and_rests() {
    fn look() -> AnyWidget {
        center(spinner(40.0).value(0.25).background_color(PINK)).into_widget()
    }
    let mut h = harness(look);
    let id = h.find::<RenderSpinner>().unwrap();
    assert_eq!(h.object::<RenderSpinner>(id).value, Some(0.25));
    assert!(!h.tick(0.016), "a known part doesn't ask for frames");
}

#[test]
fn a_slider_marks_its_steps_says_its_value_and_when_it_is_let_go() {
    fn look() -> AnyWidget {
        center(
            slider(200.0)
                .max(10.0)
                .step(1.0)
                .value(5.0)
                .ticks(true)
                .active_tick_color(BLUE)
                .inactive_tick_color(PINK)
                .value_label(|v| format!("{v:.0} km"))
                .on_changed(|v| log(format!("changed {}", v[0])))
                .on_change_end(|v| log(format!("end {}", v[0]))),
        )
        .into_widget()
    }
    let mut h = harness(look);
    assert_eq!((boxes(&h, BLUE).len(), boxes(&h, PINK).len()), (6, 5), "0 to 5 chosen, 6 to 10 not");
    assert!(texts(&h).is_empty());
    // The slider is 200 px in the middle of 500.
    h.drag(Offset::new(250.0, 200.0), Offset::new(310.0, 200.0));
    h.frame();
    h.hover(Offset::new(310.0, 200.0));
    assert_eq!(texts(&h), ["8 km"], "the value shows over the thumb");
    let said = logged();
    assert_eq!(said.last().unwrap(), "end 8", "{said:?}");
    assert_eq!(said.iter().filter(|s| s.starts_with("end")).count(), 1, "{said:?}");
    h.press("Left");
    h.frame();
    assert_eq!(logged(), ["changed 7", "end 7"]);
}

#[test]
fn a_page_view_turns_by_wheel_and_by_code() {
    fn look() -> AnyWidget {
        let c = use_carousel_controller();
        PAGES.with(|p| *p.borrow_mut() = Some(c));
        corner(
            container().width(300.0).height(200.0).child(
                page_view(20, |i| text(format!("Page {i}")))
                    .controller(c)
                    .on_page_changed(|i| log(format!("page {i}"))),
            ),
        )
    }
    let mut h = harness(look);
    assert!(
        texts(&h).contains(&"Page 0".to_string()) && !texts(&h).contains(&"Page 9".to_string()),
        "{:?}",
        texts(&h)
    );
    let pages = PAGES.with(|p| p.borrow().unwrap());
    assert_eq!(pages.width(), 300.0);
    pages.next();
    h.settle();
    assert_eq!((pages.page(), logged()), (1, vec!["page 1".to_string()]));
    pages.jump(12);
    h.settle();
    assert_eq!(logged(), ["page 12"]);
    assert!(texts(&h).contains(&"Page 12".to_string()) && !texts(&h).contains(&"Page 1".to_string()));
}

#[test]
fn a_page_fills_the_box_from_the_first_frame() {
    fn pages() -> AnyWidget {
        corner(container().width(300.0).height(200.0).child(page_view(3, |i| text(format!("Page {i}")))))
    }
    fn slides() -> AnyWidget {
        corner(
            container()
                .width(300.0)
                .child(pebbles_widgets::carousel(children![text("Page 0"), text("Page 1")]).height(200.0)),
        )
    }
    for look in [pages as fn() -> AnyWidget, slides] {
        let mut h = Harness::new().window(500.0, 400.0);
        h.mount(look);
        h.frame();
        let first = h
            .find_all::<RenderParagraph>()
            .into_iter()
            .find(|id| h.object::<RenderParagraph>(*id).text == "Page 0")
            .unwrap();
        assert!(h.rect_of(first).width() > 40.0, "{:?}", h.rect_of(first));
    }
}

#[test]
fn the_dots_of_pages_can_be_pressed() {
    fn look() -> AnyWidget {
        corner(container().width(100.0).height(20.0).child(
            page_indicator(3, 1).color(PINK).selected_color(BLUE).on_select(|i| log(format!("dot {i}"))),
        ))
    }
    let mut h = harness(look);
    assert_eq!((boxes(&h, BLUE).len(), boxes(&h, PINK).len()), (1, 2));
    // Three dots of 16 px (8 and 4 around) from the left.
    h.tap(Offset::new(66.0, 10.0));
    assert_eq!(logged(), ["dot 2"]);
}

#[test]
fn a_wheel_is_turned_by_a_press_the_wheel_and_the_keys() {
    fn look() -> AnyWidget {
        corner(
            wheel_picker((0..24).map(|h| format!("{h:02}")))
                .selected(9)
                .label("Hour")
                .on_changed(|i| log(format!("hour {i}"))),
        )
    }
    let mut h = harness(look);
    assert!(logged().is_empty(), "nothing is told at first");
    // Five values of 36 px; the middle one is 72 to 108. A press on the one below takes it to the middle.
    h.click(Offset::new(60.0, 126.0));
    h.settle();
    assert_eq!(logged(), ["hour 10"]);
    h.press("Down");
    h.settle();
    assert_eq!(logged(), ["hour 11"]);
    h.press("Home");
    h.settle();
    assert_eq!(logged().last().unwrap(), "hour 0");
    h.scroll(Offset::new(60.0, 90.0), 80.0);
    h.settle();
    let after = logged();
    assert_eq!(after.last().unwrap(), "hour 2", "it rests on a value: {after:?}");
}

#[test]
fn autocomplete_suggests_and_takes_any_text() {
    fn look() -> AnyWidget {
        corner(column(children![
            autocomplete(["Lisbon", "London", "Lyon", "Paris"])
                .on_changed(|t| log(format!("text {t}")))
                .on_selected(|t| log(format!("took {t}")))
        ]))
    }
    let mut h = harness(look);
    h.click(Offset::new(60.0, 16.0));
    for c in ["l", "o"] {
        h.key(KeyInput::Insert(c.into()));
        h.frames(2);
    }
    let shown = texts(&h);
    assert!(
        shown.contains(&"London".into())
            && !shown.contains(&"Paris".into())
            && !shown.contains(&"Lisbon".into()),
        "{shown:?}"
    );
    h.press("Down");
    h.press("Enter");
    h.settle();
    assert_eq!(logged(), ["text l", "text lo", "text London", "took London"]);
    let field = h.find::<RenderTextField>().unwrap();
    assert_eq!(h.object::<RenderTextField>(field).text, "London");
    assert!(!texts(&h).contains(&"London".into()), "the list is gone");
    // A text no suggestion has is fine too.
    h.key(KeyInput::Insert("x".into()));
    h.settle();
    assert_eq!(logged(), ["text Londonx"]);
}

#[test]
fn grid_paper_lies_over_its_child_and_lets_presses_through() {
    fn look() -> AnyWidget {
        corner(grid_paper(
            pebbles_widgets::GestureDetector::new(block(200.0, 100.0, BLUE)).on_tap(|| log("pressed")),
        ))
    }
    let mut h = harness(look);
    h.tap(Offset::new(50.0, 50.0));
    assert_eq!(logged(), ["pressed"]);
}

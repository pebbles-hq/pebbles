//! Styling as Flutter names it, in plain Pebbles code.
//!
//! `cargo run -p pebbles --example flutter_styles` opens a window;
//! `cargo run -p pebbles --example flutter_styles -- out.png` writes a picture instead.

use pebbles::prelude::*;

/// `TextStyle`: one value for a text, a span, a paragraph or a whole subtree.
fn text_styles() -> AnyWidget {
    let c = theme().colors;
    let base = TextStyle::new().font_size(18.0).height(1.5);
    let link = TextStyle::new().color(c.primary).decoration(TextDecoration::UNDERLINE);
    let sale = TextStyle::new()
        .font_size(28.0)
        .font_weight(FontWeight::BOLD)
        .font_style(FontStyle::Italic)
        .letter_spacing(1.0)
        .shadows([TextShadow { offset: Offset::new(2.0, 3.0), blur_sigma: 2.0, color: c.primary }]);
    let typo = TextStyle::new()
        .decoration(TextDecoration::UNDERLINE)
        .decoration_style(TextDecorationStyle::Wavy)
        .decoration_color(palette::RED)
        .decoration_thickness(1.5);
    let both = TextDecoration::combine(&[TextDecoration::OVERLINE, TextDecoration::LINE_THROUGH]);
    let mark = TextStyle::new().background_color(Color::from_rgb8(0xFD, 0xE0, 0x47)).color(palette::BLACK);
    let prices = TextStyle::new().font_features([FontFeature { tag: *b"tnum", value: 1 }]).word_spacing(12.0);

    let lines = column(children![
        text("Summer sale").text_style(&sale),
        text_rich(vec![
            span("A paragraph with "),
            span("a link").text_style(&link),
            span(", a "),
            span("mispeled").text_style(&typo),
            span(" word and a "),
            span("marked").text_style(&mark),
            span(" one."),
        ]),
        text("Overline and line-through together").text_style(&TextStyle::new().decoration(both)),
        text("12.50 111.00 98.75").text_style(&prices),
        text("Font not found, the next one is taken").text_style(
            &TextStyle::new().font_family("Not installed").font_family_fallback(["Lora", "Inter"]),
        ),
        text("Its own size, the rest from around it").text_style(&TextStyle::new().font_size(13.0)),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min)
    .spacing(10.0);
    default_text_style(lines).text_style(&base).into_widget()
}

/// A 16 × 16 picture: a blue disc with a darker rim.
fn dot() -> Image {
    let mut px = Vec::with_capacity(16 * 16 * 4);
    for i in 0..256 {
        let (x, y) = (f64::from(i % 16) - 7.5, f64::from(i / 16) - 7.5);
        let r = x.hypot(y);
        let c = if r < 5.0 { [59, 130, 246, 255] } else { [30, 64, 175, 255] };
        px.extend(if r < 7.5 { c } else { [0, 0, 0, 0] });
    }
    image_from_rgba8(16, 16, px)
}

fn tile(name: &str, d: BoxDecoration) -> AnyWidget {
    column(children![
        container().width(110.0).height(70.0).decoration(d),
        text(name).text_style(&TextStyle::new().font_size(11.0)),
    ])
    .main_axis_size(MainAxisSize::Min)
    .spacing(8.0)
    .into_widget()
}

/// `BoxDecoration`: the picture, the gradient, the border and the elevation take Flutter's settings.
fn boxes() -> AnyWidget {
    let c = theme().colors;
    let (a, b) = (Color::from_rgb8(0x63, 0x66, 0xF1), Color::from_rgb8(0xF4, 0x72, 0xB6));
    let deco = || BoxDecoration::new().color(c.muted).radius(BorderRadius::circular(8.0));
    let pic = || DecorationImage::new(dot());
    let line = BorderSide::new(a, 6.0);
    let row_of = |kids: Vec<AnyWidget>| row(kids).main_axis_size(MainAxisSize::Min).spacing(18.0);
    column(children![
        row_of(vec![
            tile("repeat", deco().image(pic().fit(ImageFit::None).repeat(ImageRepeat::Repeat))),
            tile(
                "repeatX, bottom, 50 %",
                deco().image(
                    pic()
                        .fit(ImageFit::None)
                        .repeat(ImageRepeat::RepeatX)
                        .alignment(Alignment::BOTTOM_CENTER)
                        .opacity(0.5),
                ),
            ),
            tile(
                "fitHeight, right",
                deco().image(pic().fit(ImageFit::FitHeight).alignment(Alignment::CENTER_RIGHT))
            ),
            tile(
                "colorFilter",
                deco().image(pic().fit(ImageFit::Contain).color_filter(b, BlendMode::Screen))
            ),
        ]),
        row_of(vec![
            tile("stops", deco().gradient(Gradient::horizontal([a, b, a]).stops([0.0, 0.2, 1.0]))),
            tile(
                "mirror, rotated",
                deco().gradient(
                    Gradient::linear(Alignment::CENTER_LEFT, Alignment::new(-0.6, 0.0), [a, b])
                        .tile_mode(TileMode::Mirror)
                        .rotation(0.6),
                ),
            ),
            tile("decal", deco().gradient(Gradient::radial(0.45, [a, b]).tile_mode(TileMode::Decal))),
            tile(
                "focal",
                deco().gradient(Gradient::radial(0.6, [b, a]).focal(Alignment::new(-0.3, -0.4), 0.0))
            ),
        ]),
        row_of(vec![
            tile("strokeAlign inside", deco().border(Border::all(line))),
            tile("center", deco().border(Border::all(line.stroke_align(BorderSide::CENTER)))),
            tile("outside", deco().border(Border::all(line.stroke_align(BorderSide::OUTSIDE)))),
            tile("elevation 8", deco().color(c.background).elevation(8.0)),
        ]),
    ])
    .main_axis_size(MainAxisSize::Min)
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .spacing(22.0)
    .into_widget()
}

/// `ButtonStyle`: a plain value, or one per state. Hover and press them in the window.
fn buttons() -> AnyWidget {
    let blue = Color::from_rgb8(37, 99, 235);
    let raised = ButtonStyle::new()
        .background_color(
            WidgetStateProperty::all(blue).when(WidgetState::Disabled, Color::from_rgb8(203, 213, 225)),
        )
        .foreground_color(
            WidgetStateProperty::all(Color::WHITE)
                .when(WidgetState::Disabled, Color::from_rgb8(100, 116, 139)),
        )
        .elevation(
            WidgetStateProperty::all(2.0).when(WidgetState::Hovered, 8.0).when(WidgetState::Pressed, 1.0),
        )
        .padding(EdgeInsets::symmetric(24.0, 14.0))
        .shape(OutlinedBorder::Stadium)
        .text_style(TextStyle::new().font_weight(FontWeight::BOLD).letter_spacing(0.5));
    let outlined = ButtonStyle::new()
        .background_color(Color::WHITE)
        .foreground_color(blue)
        .overlay_color(WidgetStateProperty::new().when(WidgetState::Hovered, blue.with_alpha(0.1)))
        .side(
            WidgetStateProperty::all(BorderSide::new(blue, 1.0))
                .when(WidgetState::Hovered, BorderSide::new(blue, 2.0)),
        )
        .fixed_size(Size::new(130.0, 44.0))
        .shape(OutlinedBorder::rounded(4.0));
    let round = raised.clone().fixed_size(Size::new(44.0, 44.0)).shape(OutlinedBorder::Circle);
    row(children![
        button("Raised").style(raised.clone()).on_pressed(|| {}),
        button("Off").style(raised).disabled(true),
        button("Outlined").leading(tabler::CHECK).style(outlined).on_pressed(|| {}),
        icon_button(tabler::PLUS).label("Add").style(round.padding(EdgeInsets::all(0.0))).on_pressed(|| {}),
    ])
    .main_axis_size(MainAxisSize::Min)
    .spacing(18.0)
    .into_widget()
}

/// `InputDecoration`: a line for every state, room, icons and texts, the same for every kind of input.
fn inputs() -> AnyWidget {
    let (blue, grey) = (Color::from_rgb8(37, 99, 235), Color::from_rgb8(148, 163, 184));
    let lined = InputDecoration::new()
        .fill_color(Color::from_rgb8(241, 245, 249))
        .content_padding(EdgeInsets::symmetric(14.0, 11.0))
        .enabled_border(InputBorder::underline(BorderSide::new(grey, 1.0)))
        .focused_border(InputBorder::underline(BorderSide::new(blue, 2.0)));
    let round = InputDecoration::new()
        .content_padding(EdgeInsets::symmetric(18.0, 11.0))
        .border(InputBorder::outline(BorderSide::new(grey, 1.0), 22.0))
        .hint_style(TextStyle::new().font_style(FontStyle::Italic));
    let cell = |w: AnyWidget| container().width(160.0).child(w);
    row(children![
        cell(
            text_field()
                .value("49.90")
                .decoration(lined.clone().label_text("Price").prefix_text("€").counter_text("5 / 10"))
                .into_widget()
        ),
        cell(
            text_field()
                .value("no at sign")
                .decoration(round.clone().label_text("Email").error_text("Not an address"))
                .into_widget()
        ),
        cell(
            select(["Red", "Green"])
                .width(160.0)
                .decoration(round.label_text("Colour").hint_text("Pick one").prefix_icon(tabler::PALETTE))
                .into_widget()
        ),
    ])
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_size(MainAxisSize::Min)
    .spacing(18.0)
    .into_widget()
}

fn app() -> AnyWidget {
    let both = column(children![text_styles(), boxes(), buttons(), inputs()])
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min)
        .spacing(28.0);
    padding(EdgeInsets::all(28.0), both).into_widget()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let background = theme().colors.background;
    if let Some(out) = std::env::args().nth(1) {
        let png = pebbles::shell::capture::capture_png(component(app).into_widget(), 580, 860, background)?;
        std::fs::write(out, png)?;
        return Ok(());
    }
    App::new(component(app))
        .title("Pebbles: styles as in Flutter")
        .size(580, 860)
        .background(background)
        .run()
}

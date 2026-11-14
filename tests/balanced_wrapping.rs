use cosmic_text::{
    fontdb, Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics,
    Shaping, Wrap,
};

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
    for path in ["fonts/FiraMono-Medium.ttf", "fonts/NotoSansArabic.ttf"] {
        fonts.db_mut().load_font_data(std::fs::read(path).unwrap());
    }
    fonts
}

fn buffer(fonts: &mut FontSystem, text: &str) -> Buffer {
    let mut buffer = Buffer::new(fonts, Metrics::new(14.0, 20.0));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Fira Mono")),
        Shaping::Advanced,
        Some(Align::Center),
    );
    buffer
}

#[derive(Debug, PartialEq)]
struct Line {
    width: f32,
    x: f32,
    glyphs: Vec<(usize, usize, usize, f32)>,
}

fn inspect(
    fonts: &mut FontSystem,
    buffer: &mut Buffer,
    paragraph: usize,
    wrap: Wrap,
    width: Option<f32>,
) -> Vec<Line> {
    buffer.set_size(width, None);
    buffer.set_wrap(wrap);
    buffer.shape_until_scroll(fonts, false);
    buffer
        .line_layout(fonts, paragraph)
        .unwrap()
        .iter()
        .map(|line| Line {
            width: line.w,
            x: line.x_offset,
            glyphs: line
                .glyphs
                .iter()
                .map(|g| (g.start, g.end, g.metadata, g.x))
                .collect(),
        })
        .collect()
}

#[test]
fn balances_word_boundaries_and_centers_against_the_original_width() {
    let mut fonts = fonts();
    let mut buffer = buffer(&mut fonts, "word word word word");
    let max = 130.0;
    let original = inspect(&mut fonts, &mut buffer, 0, Wrap::Word, Some(max));
    let balanced = inspect(&mut fonts, &mut buffer, 0, Wrap::Balanced, Some(max));
    assert_eq!(original.len(), 2);
    assert!(original[0].width > 2.0 * original[1].width);
    assert_eq!(balanced.len(), 2);
    for line in &balanced {
        assert!((line.width - balanced[0].width).abs() < 0.01);
        assert!((line.x - (max - line.width) / 2.0).abs() < 0.01);
    }
    let cached = buffer.line_layout(&mut fonts, 0).unwrap().as_ptr();
    assert_eq!(buffer.line_layout(&mut fonts, 0).unwrap().as_ptr(), cached);
    assert_eq!(
        inspect(&mut fonts, &mut buffer, 0, Wrap::Balanced, Some(400.0)).len(),
        1
    );
    assert_eq!(
        inspect(&mut fonts, &mut buffer, 0, Wrap::Balanced, Some(max)),
        balanced
    );
}

#[test]
fn hard_paragraphs_preserve_rich_spans_and_rtl_visual_order() {
    let mut fonts = fonts();
    let mut buffer = buffer(&mut fonts, "");
    let attrs = Attrs::new().family(Family::Name("Fira Mono"));
    let rtl = Attrs::new().family(Family::Name("Noto Sans Arabic"));
    buffer.set_rich_text(
        [
            ("word word ", attrs.clone().metadata(2)),
            ("word word\n", attrs.clone().metadata(3)),
            ("مرحبا مرحبا مرحبا مرحبا", rtl.metadata(4)),
        ],
        &attrs,
        Shaping::Advanced,
        Some(Align::Center),
    );
    let balanced = inspect(&mut fonts, &mut buffer, 0, Wrap::Balanced, Some(130.));
    assert_eq!(balanced.len(), 2);
    assert!(balanced[0].glyphs.iter().all(|g| g.2 == 2));
    assert!(balanced[1].glyphs.iter().all(|g| g.2 == 3));
    let arabic = inspect(&mut fonts, &mut buffer, 1, Wrap::Balanced, Some(100.));
    assert!(arabic.len() > 1);
    for line in arabic {
        assert!((line.x - (100. + line.width) / 2.).abs() < 0.01, "{line:?}");
        assert!(line.glyphs.iter().all(|g| g.2 == 4));
        for pair in line.glyphs.windows(2) {
            assert!(pair[0].0 <= pair[1].0);
            assert!(pair[0].3 >= pair[1].3);
        }
    }
}

#[test]
fn ordinary_word_wrapping_handles_long_ellipsized_and_unconstrained_text() {
    let mut fonts = fonts();
    for (text, width, ellipsize) in [
        ("", Some(130.), Ellipsize::None),
        ("short", Some(130.), Ellipsize::None),
        (
            "unbreakableunbreakableunbreakable plus one",
            Some(70.),
            Ellipsize::None,
        ),
        ("word word word word", None, Ellipsize::None),
        ("word word word word", Some(0.), Ellipsize::None),
        (
            "word word word word",
            Some(90.),
            Ellipsize::End(EllipsizeHeightLimit::Lines(1)),
        ),
        (
            "word word word word word word word word word",
            Some(40.),
            Ellipsize::None,
        ),
    ] {
        let mut buffer = buffer(&mut fonts, text);
        buffer.set_ellipsize(ellipsize);
        let word = inspect(&mut fonts, &mut buffer, 0, Wrap::Word, width);
        assert_eq!(
            inspect(&mut fonts, &mut buffer, 0, Wrap::Balanced, width),
            word,
            "{text}"
        );
    }
}

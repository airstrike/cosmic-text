//! Tests for the first-line indent and right margin on [`BufferLine`].

use cosmic_text::{
    fontdb, Align, Attrs, AttrsList, BufferLine, Direction, Ellipsize, FontSystem, Hinting,
    LayoutLine, LineEnding, Shaping, Wrap,
};

const FONT_SIZE: f32 = 14.0;
const EPS: f32 = 1e-3;
const TEXT: &str = "The quick brown fox jumps over the lazy dog and keeps running \
                    through the field until the light fades over the hills.";

fn font_system() -> FontSystem {
    let mut font_system =
        FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
    font_system
        .db_mut()
        .load_font_data(std::fs::read("fonts/Inter-Regular.ttf").unwrap());
    font_system
        .db_mut()
        .load_font_data(std::fs::read("fonts/NotoSansArabic.ttf").unwrap());
    font_system
}

fn line(text: &str, align: Option<Align>) -> BufferLine {
    let mut line = BufferLine::new(
        text,
        LineEnding::None,
        AttrsList::new(&Attrs::new()),
        Shaping::Advanced,
    );
    line.set_align(align);
    line
}

#[derive(Debug, PartialEq)]
struct Row {
    w: f32,
    x_offset: f32,
    left: f32,
    right: f32,
    glyphs: Vec<(usize, usize, f32)>,
}

fn row(line: &LayoutLine) -> Row {
    Row {
        w: line.w,
        x_offset: line.x_offset,
        left: line
            .glyphs
            .iter()
            .map(|g| g.x)
            .fold(f32::INFINITY, f32::min),
        right: line
            .glyphs
            .iter()
            .map(|g| g.x + g.w)
            .fold(f32::NEG_INFINITY, f32::max),
        glyphs: line.glyphs.iter().map(|g| (g.start, g.end, g.x)).collect(),
    }
}

fn layout(
    font_system: &mut FontSystem,
    line: &mut BufferLine,
    width: Option<f32>,
    wrap: Wrap,
    direction: Direction,
) -> Vec<Row> {
    line.layout(
        font_system,
        FONT_SIZE,
        width,
        wrap,
        Ellipsize::None,
        None,
        8,
        Hinting::Disabled,
        direction,
    )
    .iter()
    .map(row)
    .collect()
}

fn ltr(font_system: &mut FontSystem, line: &mut BufferLine, width: Option<f32>) -> Vec<Row> {
    layout(font_system, line, width, Wrap::Word, Direction::LeftToRight)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn indents_are_off_by_default() {
    let mut font_system = font_system();
    let mut plain = line(TEXT, None);
    assert_eq!(plain.first_line_indent(), 0.0);
    assert_eq!(plain.margin_right(), 0.0);
    let expected = ltr(&mut font_system, &mut plain, Some(200.0));

    let mut toggled = line(TEXT, None);
    assert!(toggled.set_first_line_indent(30.0));
    assert!(toggled.set_margin_right(20.0));
    assert_ne!(ltr(&mut font_system, &mut toggled, Some(200.0)), expected);
    assert!(toggled.set_first_line_indent(0.0));
    assert!(toggled.set_margin_right(0.0));
    assert!(!toggled.set_margin_right(0.0));
    assert_eq!(ltr(&mut font_system, &mut toggled, Some(200.0)), expected);

    let shape = plain.shape_opt().unwrap();
    let unbuffered: Vec<Row> = shape
        .layout(
            FONT_SIZE,
            Some(200.0),
            Wrap::Word,
            None,
            None,
            Hinting::Disabled,
        )
        .iter()
        .map(row)
        .collect();
    assert_eq!(unbuffered, expected);
}

#[test]
fn first_line_indent_shifts_only_the_first_line() {
    let mut font_system = font_system();
    let mut line = line(TEXT, None);
    line.set_margin_left(10.0);
    line.set_first_line_indent(30.0);
    let rows = ltr(&mut font_system, &mut line, Some(250.0));
    assert!(rows.len() >= 3);
    assert!(close(rows[0].left, 40.0));
    assert!(close(rows[0].x_offset, 40.0));
    for row in &rows[1..] {
        assert!(close(row.left, 10.0));
        assert!(close(row.x_offset, 10.0));
    }
}

#[test]
fn hanging_indent_pulls_the_first_line_left_of_the_margin() {
    let mut font_system = font_system();
    let mut line = line(TEXT, None);
    line.set_margin_left(40.0);
    line.set_first_line_indent(-30.0);
    let rows = ltr(&mut font_system, &mut line, Some(250.0));
    assert!(rows.len() >= 2);
    assert!(close(rows[0].left, 10.0));
    for row in &rows[1..] {
        assert!(close(row.left, 40.0));
    }
}

#[test]
fn a_hang_deeper_than_the_margin_starts_at_zero() {
    let mut font_system = font_system();
    let mut line = line(TEXT, None);
    line.set_margin_left(10.0);
    line.set_first_line_indent(-30.0);
    let rows = ltr(&mut font_system, &mut line, Some(250.0));
    assert!(rows.len() >= 2);
    assert!(close(rows[0].left, 0.0));
    assert!(rows[0].right <= 250.0 + EPS);
    for row in &rows[1..] {
        assert!(close(row.left, 10.0));
    }
}

#[test]
fn first_line_indent_narrows_the_first_wrap_width() {
    let mut font_system = font_system();
    let mut plain = line(TEXT, None);
    let unindented = ltr(&mut font_system, &mut plain, Some(250.0));

    let mut indented = line(TEXT, None);
    indented.set_first_line_indent(100.0);
    let rows = ltr(&mut font_system, &mut indented, Some(250.0));
    assert!(rows[0].glyphs.len() < unindented[0].glyphs.len());
    assert!(rows[0].w <= 150.0 + EPS);
    assert!(rows[0].right <= 250.0 + EPS);
    for row in &rows[1..] {
        assert!(row.w <= 250.0 + EPS);
    }
    assert!(rows[1..].iter().any(|row| row.w > 150.0));
}

#[test]
fn right_margin_narrows_every_line() {
    let mut font_system = font_system();
    let mut line = line(TEXT, Some(Align::Right));
    line.set_margin_left(10.0);
    line.set_first_line_indent(20.0);
    line.set_margin_right(50.0);
    let rows = ltr(&mut font_system, &mut line, Some(300.0));
    assert!(rows.len() >= 2);
    assert!(rows[0].w <= 300.0 - 10.0 - 50.0 - 20.0 + EPS);
    for row in &rows {
        assert!(row.w <= 300.0 - 10.0 - 50.0 + EPS);
        assert!(close(row.x_offset + row.w, 250.0));
        assert!(row.right <= 250.0 + EPS);
    }
}

#[test]
fn justified_lines_fill_to_the_right_margin() {
    let mut font_system = font_system();
    let mut line = line(TEXT, Some(Align::Justified));
    line.set_margin_left(10.0);
    line.set_first_line_indent(20.0);
    line.set_margin_right(30.0);
    let rows = ltr(&mut font_system, &mut line, Some(300.0));
    assert!(rows.len() >= 3);
    let last = rows.len() - 1;
    assert!(close(rows[0].left, 30.0));
    assert!((rows[0].w - 240.0).abs() < 0.01);
    assert!((rows[0].right - 270.0).abs() < 0.01);
    for row in &rows[1..last] {
        assert!(close(row.left, 10.0));
        assert!((row.w - 260.0).abs() < 0.01);
        assert!((row.right - 270.0).abs() < 0.01);
    }
    assert!(rows[last].right < 270.0);
}

#[test]
fn balanced_wrapping_indents_only_the_first_line() {
    let mut font_system = font_system();
    let text = "The quick brown fox jumps over the lazy dog and runs away.";
    let mut word = line(text, None);
    word.set_first_line_indent(40.0);
    let wrapped = ltr(&mut font_system, &mut word, Some(200.0));

    let mut balanced = line(text, None);
    balanced.set_first_line_indent(40.0);
    let rows = layout(
        &mut font_system,
        &mut balanced,
        Some(200.0),
        Wrap::Balanced,
        Direction::LeftToRight,
    );
    assert!(wrapped.len() >= 2);
    assert_eq!(rows.len(), wrapped.len());
    assert_ne!(rows, wrapped);
    assert!(close(rows[0].left, 40.0));
    assert!(rows[0].w <= 160.0 + EPS);
    for row in &rows[1..] {
        assert!(close(row.left, 0.0));
        assert!(row.w <= 200.0 + EPS);
    }
}

#[test]
fn an_unwrapped_line_measures_from_the_margin() {
    let mut font_system = font_system();
    let mut plain = line("Short line", Some(Align::Right));
    let natural = ltr(&mut font_system, &mut plain, None)[0].w;

    let mut indented = line("Short line", Some(Align::Right));
    indented.set_margin_left(10.0);
    indented.set_first_line_indent(30.0);
    let rows = ltr(&mut font_system, &mut indented, None);
    assert_eq!(rows.len(), 1);
    assert!(close(rows[0].x_offset, 40.0));
    assert!(close(rows[0].left, 40.0));
    assert!(close(rows[0].x_offset + rows[0].w, 40.0 + natural));
}

#[test]
fn an_empty_first_line_puts_the_caret_at_the_indent() {
    let mut font_system = font_system();
    let mut line = line("", None);
    line.set_margin_left(10.0);
    line.set_first_line_indent(25.0);
    let rows = ltr(&mut font_system, &mut line, Some(200.0));
    assert_eq!(rows.len(), 1);
    assert!(rows[0].glyphs.is_empty());
    assert!(close(rows[0].x_offset, 35.0));
}

#[test]
fn rtl_first_line_indent_applies_at_the_start() {
    let mut font_system = font_system();
    let text = "سلام عليكم ".repeat(12);
    let mut line = line(text.trim_end(), None);
    line.set_first_line_indent(30.0);
    let rows = layout(
        &mut font_system,
        &mut line,
        Some(300.0),
        Wrap::Word,
        Direction::RightToLeft,
    );
    assert!(rows.len() >= 2);
    assert!(close(rows[0].x_offset, 270.0));
    assert!(rows[0].right <= 270.0 + EPS);
    assert!(rows[0].w <= 270.0 + EPS);
    for row in &rows[1..] {
        assert!(close(row.x_offset, 300.0));
        assert!(row.right <= 300.0 + EPS);
    }
    assert!(rows[1..].iter().any(|row| row.right > 270.0 + EPS));
}

#[test]
fn split_off_keeps_indents() {
    let mut line = line(TEXT, None);
    line.set_margin_left(12.0);
    line.set_first_line_indent(-8.0);
    line.set_margin_right(16.0);
    let tail = line.split_off(10);
    assert_eq!(tail.margin_left(), 12.0);
    assert_eq!(tail.first_line_indent(), -8.0);
    assert_eq!(tail.margin_right(), 16.0);
    assert_eq!(line.first_line_indent(), -8.0);
    assert_eq!(line.margin_right(), 16.0);
}

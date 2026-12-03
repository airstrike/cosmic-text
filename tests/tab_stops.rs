//! Tests for tab stops on [`BufferLine`], with each tab's advance set at layout.

use cosmic_text::{
    fontdb, Align, Attrs, AttrsList, BufferLine, Direction, Ellipsize, FontSystem, Hinting,
    LayoutLine, Leader, LineEnding, Shaping, TabAlign, TabStop, Wrap,
};

const FONT_SIZE: f32 = 14.0;
const EPS: f32 = 1e-3;

fn font_system() -> FontSystem {
    let mut font_system =
        FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
    font_system
        .db_mut()
        .load_font_data(std::fs::read("fonts/Inter-Regular.ttf").unwrap());
    font_system
}

fn line(text: &str) -> BufferLine {
    BufferLine::new(
        text,
        LineEnding::None,
        AttrsList::new(&Attrs::new()),
        Shaping::Advanced,
    )
}

fn layout(
    font_system: &mut FontSystem,
    line: &mut BufferLine,
    width: Option<f32>,
) -> Vec<LayoutLine> {
    line.layout(
        font_system,
        FONT_SIZE,
        width,
        Wrap::Word,
        Ellipsize::None,
        None,
        8,
        Hinting::Disabled,
        Direction::LeftToRight,
    )
    .to_vec()
}

/// The row holding the glyph that starts at byte `index`, and that glyph's x.
fn glyph_at(lines: &[LayoutLine], index: usize) -> (usize, f32) {
    lines
        .iter()
        .enumerate()
        .find_map(|(row, line)| {
            line.glyphs
                .iter()
                .find(|glyph| glyph.start == index)
                .map(|glyph| (row, glyph.x))
        })
        .unwrap()
}

fn space(font_system: &mut FontSystem) -> f32 {
    let mut line = line(" ");
    layout(font_system, &mut line, None)[0].glyphs[0].w
}

fn left(position: f32) -> TabStop {
    TabStop::new(position, TabAlign::Left, Leader::None)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn a_tab_reaches_the_next_explicit_stop() {
    let mut font_system = font_system();
    let mut line = line("ab\tcd\tef");
    assert!(line.set_tab_stops(vec![left(150.0), left(60.0)]));
    assert!(!line.set_tab_stops(vec![left(60.0), left(150.0)]));
    let lines = layout(&mut font_system, &mut line, None);
    assert!(close(glyph_at(&lines, 3).1, 60.0));
    assert!(close(glyph_at(&lines, 6).1, 150.0));
}

#[test]
fn explicit_stops_ignore_the_left_margin() {
    let mut font_system = font_system();
    let mut line = line("\tab");
    line.set_margin_left(36.0);
    line.set_tab_stops(vec![left(72.0)]);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    assert!(close(glyph_at(&lines, 1).1, 72.0));
}

#[test]
fn default_stops_start_at_the_row_start() {
    let mut font_system = font_system();
    let space = space(&mut font_system);
    let mut line = line("\tab");
    line.set_margin_left(20.0);
    line.set_first_line_indent(10.0);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    assert!(close(glyph_at(&lines, 1).1, 30.0 + 8.0 * space));
}

#[test]
fn past_the_last_stop_tabs_use_default_stops() {
    let mut font_system = font_system();
    let space = space(&mut font_system);
    let mut line = line("a\tb\tc");
    line.set_tab_stops(vec![left(10.0)]);
    let lines = layout(&mut font_system, &mut line, None);
    assert!(close(glyph_at(&lines, 2).1, 10.0));
    let (_, c) = glyph_at(&lines, 4);
    let stop = 8.0 * space;
    assert!(
        close(c, stop) || close(c, 2.0 * stop),
        "{c} is not a default stop"
    );
}

#[test]
fn a_tab_after_a_wrap_lands_on_a_stop_of_its_row() {
    let mut font_system = font_system();
    let space = space(&mut font_system);
    let text = "Revenue grew across every region this quarter x\tyz";
    let mut line = line(text);
    let lines = layout(&mut font_system, &mut line, Some(200.0));
    let (row, x) = glyph_at(&lines, text.find("yz").unwrap());
    assert!(row > 0, "the tab sits on a later row");
    let stop = 8.0 * space;
    let x_end = lines[row]
        .glyphs
        .iter()
        .find(|glyph| glyph.start == text.find('x').unwrap())
        .map(|glyph| glyph.x + glyph.w)
        .unwrap();
    let expected = (x_end / stop).floor() * stop + stop;
    assert!(
        close(x, expected),
        "{x} is not the row's next stop {expected}"
    );
}

#[test]
fn text_without_tabs_lays_out_unchanged() {
    let mut font_system = font_system();
    let text = "The quick brown fox jumps over the lazy dog and keeps running.";
    let mut plain = line(text);
    plain.set_align(Some(Align::Justified));
    let expected = layout(&mut font_system, &mut plain, Some(180.0));
    let mut stopped = line(text);
    stopped.set_align(Some(Align::Justified));
    stopped.set_tab_stops(vec![left(40.0), left(90.0)]);
    let laid = layout(&mut font_system, &mut stopped, Some(180.0));
    let positions = |lines: &[LayoutLine]| -> Vec<(usize, f32, f32)> {
        lines
            .iter()
            .flat_map(|line| {
                line.glyphs
                    .iter()
                    .map(|glyph| (glyph.start, glyph.x, glyph.w))
            })
            .collect()
    };
    assert_eq!(positions(&laid), positions(&expected));
}

#[test]
fn a_tab_past_the_rows_end_stops_there_and_the_text_wraps() {
    let mut font_system = font_system();
    let mut line = line("abc\tdef");
    line.set_tab_stops(vec![left(150.0)]);
    let lines = layout(&mut font_system, &mut line, Some(100.0));
    assert_eq!(lines.len(), 2);
    let tab = lines[0]
        .glyphs
        .iter()
        .find(|glyph| glyph.start == 3)
        .unwrap();
    assert!(close(tab.x + tab.w, 100.0), "the tab ends at the row's end");
    assert_eq!(glyph_at(&lines, 4), (1, 0.0));
}

fn stop(position: f32, align: TabAlign) -> TabStop {
    TabStop::new(position, align, Leader::None)
}

/// The left edge of the glyph at byte `start` and the right edge of the
/// glyph ending at byte `end`, on one row.
fn extent(lines: &[LayoutLine], start: usize, end: usize) -> (f32, f32) {
    let glyphs: Vec<_> = lines.iter().flat_map(|line| line.glyphs.iter()).collect();
    let left = glyphs.iter().find(|glyph| glyph.start == start).unwrap().x;
    let last = glyphs.iter().find(|glyph| glyph.end == end).unwrap();
    (left, last.x + last.w)
}

#[test]
fn a_center_stop_centres_the_following_text() {
    let mut font_system = font_system();
    let mut line = line("a\tcentred words");
    line.set_tab_stops(vec![stop(150.0, TabAlign::Center)]);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    let (left, right) = extent(&lines, 2, 15);
    assert!(close((left + right) / 2.0, 150.0));
}

#[test]
fn a_right_stop_ends_the_following_text_on_it() {
    let mut font_system = font_system();
    let mut line = line("Total\t1,234\tnext");
    line.set_tab_stops(vec![
        stop(200.0, TabAlign::Right),
        stop(300.0, TabAlign::Left),
    ]);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    let (_, right) = extent(&lines, 6, 11);
    assert!(close(right, 200.0));
    assert!(close(glyph_at(&lines, 12).1, 300.0));
}

#[test]
fn a_decimal_stop_aligns_the_point() {
    let mut font_system = font_system();
    let mut lay = |text: &str| {
        let mut decimal = line(text);
        decimal.set_tab_stops(vec![stop(120.0, TabAlign::Decimal)]);
        layout(&mut font_system, &mut decimal, Some(400.0))
    };
    assert!(close(glyph_at(&lay("a\t1234.5"), 6).1, 120.0));
    assert!(close(glyph_at(&lay("b\t7.25"), 3).1, 120.0));
    assert!(
        close(extent(&lay("c\t42"), 2, 4).1, 120.0),
        "no point: the text ends at the stop"
    );
}

#[test]
fn a_tab_glyph_carries_its_stops_leader() {
    let mut font_system = font_system();
    let mut line = line("Contents\t12");
    line.set_tab_stops(vec![TabStop::new(250.0, TabAlign::Right, Leader::Dot)]);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    let tab = lines[0]
        .glyphs
        .iter()
        .find(|glyph| glyph.start == 8)
        .unwrap();
    assert_eq!(tab.leader, Leader::Dot);
    assert!(close(tab.x + tab.w, extent(&lines, 9, 11).0));
}

#[test]
fn other_glyphs_carry_no_leader() {
    let mut font_system = font_system();
    let mut line = line("Contents\t12\t3");
    line.set_tab_stops(vec![TabStop::new(250.0, TabAlign::Right, Leader::Hyphen)]);
    let lines = layout(&mut font_system, &mut line, Some(400.0));
    for glyph in lines.iter().flat_map(|line| line.glyphs.iter()) {
        let expected = if glyph.start == 8 {
            Leader::Hyphen
        } else {
            Leader::None
        };
        assert_eq!(glyph.leader, expected, "glyph at {}", glyph.start);
    }
}

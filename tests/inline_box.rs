//! Tests for inline boxes: atomic objects of a given width in a line.

use cosmic_text::{
    fontdb, Attrs, AttrsList, Buffer, BufferLine, Direction, Ellipsize, FontSystem, Hinting,
    InlineBox, LayoutLine, LineEnding, Metrics, Shaping, Wrap,
};

const FONT_SIZE: f32 = 14.0;
const EPS: f32 = 1e-3;
const OBJECT: &str = "\u{FFFC}";

fn font_system() -> FontSystem {
    let mut font_system =
        FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
    font_system
        .db_mut()
        .load_font_data(std::fs::read("fonts/Inter-Regular.ttf").unwrap());
    font_system
}

/// `text` with an inline box `width` wide over the U+FFFC at `offset`.
fn boxed(text: &str, offset: usize, width: f32) -> BufferLine {
    let mut attrs = AttrsList::new(&Attrs::new());
    attrs.add_span(
        offset..offset + OBJECT.len(),
        &Attrs::new().inline_box(InlineBox::new(width)),
    );
    BufferLine::new(text, LineEnding::None, attrs, Shaping::Advanced)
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
        Wrap::WordOrGlyph,
        Ellipsize::None,
        None,
        8,
        Hinting::Disabled,
        Direction::LeftToRight,
    )
    .to_vec()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn an_inline_box_takes_its_width() {
    let mut font_system = font_system();
    let text = format!("a{OBJECT}b");
    let mut line = boxed(&text, 1, 40.0);
    let lines = layout(&mut font_system, &mut line, None);
    let glyphs = &lines[0].glyphs;
    assert_eq!(glyphs.len(), 3);
    assert_eq!((glyphs[1].start, glyphs[1].end), (1, 1 + OBJECT.len()));
    assert!(close(glyphs[1].w, 40.0));
    assert!(close(glyphs[2].x, glyphs[1].x + 40.0));
}

#[test]
fn an_inline_box_draws_the_space_glyph() {
    let mut font_system = font_system();
    let text = format!("a{OBJECT} ");
    let mut line = boxed(&text, 1, 40.0);
    let lines = layout(&mut font_system, &mut line, None);
    let glyphs = &lines[0].glyphs;
    assert_eq!(glyphs[1].glyph_id, glyphs[2].glyph_id);
    assert_eq!(glyphs[1].font_id, glyphs[0].font_id);
}

#[test]
fn an_inline_box_skips_font_fallback() {
    let mut font_system = font_system();
    let text = format!("a{OBJECT}");
    let mut plain = BufferLine::new(
        text.as_str(),
        LineEnding::None,
        AttrsList::new(&Attrs::new()),
        Shaping::Advanced,
    );
    let unboxed = layout(&mut font_system, &mut plain, None);
    assert_eq!(unboxed[0].glyphs[1].glyph_id, 0, "Inter has no U+FFFC");

    let mut line = boxed(&text, 1, 25.0);
    let lines = layout(&mut font_system, &mut line, None);
    let object = &lines[0].glyphs[1];
    assert_ne!(object.glyph_id, 0);
    assert_eq!(object.font_id, lines[0].glyphs[0].font_id);
    assert!(close(object.w, 25.0));
}

#[test]
fn an_inline_box_wraps_as_one_unit() {
    let mut font_system = font_system();
    let text = format!("ab{OBJECT}");
    let mut line = boxed(&text, 2, 50.0);
    let lines = layout(&mut font_system, &mut line, Some(60.0));
    assert_eq!(lines.len(), 2);
    let object = lines[1]
        .glyphs
        .iter()
        .find(|glyph| glyph.start == 2)
        .unwrap();
    assert!(close(object.x, 0.0));
    assert!(close(object.w, 50.0));
    assert!(lines[0].glyphs.iter().all(|glyph| glyph.start < 2));

    let mut wide = boxed(&text, 2, 90.0);
    let lines = layout(&mut font_system, &mut wide, Some(60.0));
    let objects: Vec<_> = lines
        .iter()
        .flat_map(|line| line.glyphs.iter())
        .filter(|glyph| glyph.start == 2)
        .collect();
    assert_eq!(objects.len(), 1, "a box wider than the row stays whole");
    assert!(close(objects[0].w, 90.0));
}

#[test]
fn a_hit_inside_an_inline_box_lands_on_one_side() {
    let mut font_system = font_system();
    let text = format!("a{OBJECT}b");
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(FONT_SIZE, 20.0));
    buffer.lines = vec![boxed(&text, 1, 60.0)];
    buffer.set_size(Some(400.0), None);
    buffer.shape_until_scroll(&mut font_system, false);
    let run = buffer.layout_runs().next().unwrap();
    let object = run
        .glyphs
        .iter()
        .find(|glyph| glyph.start == 1)
        .unwrap()
        .clone();
    let y = run.line_y - 4.0;
    for x in [object.x + 3.0, object.x + 30.0, object.x + 57.0] {
        let cursor = buffer.hit(x, y).unwrap();
        assert!(
            cursor.index == 1 || cursor.index == 1 + OBJECT.len(),
            "a hit at {x} lands at {}",
            cursor.index
        );
    }
}

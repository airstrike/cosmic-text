// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tab stops, and the advance a tab takes at layout time.

use crate::math;

/// How the text after a tab lines up with the stop it reaches. The text
/// runs to the next tab or the row's end; when it doesn't fit before the
/// stop, the tab's advance is zero and the text wraps as usual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabAlign {
    /// The text starts at the stop.
    #[default]
    Left,
    /// The text's centre sits on the stop.
    Center,
    /// The text ends at the stop.
    Right,
    /// The text's first `.` sits on the stop; text without one ends there.
    Decimal,
}

/// What fills a tab's advance on the way to its stop. Drawing it is the
/// caller's: a tab glyph carries its stop's leader in [`crate::LayoutGlyph::leader`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Leader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
    MiddleDot,
}

/// A tab stop on a [`crate::BufferLine`].
///
/// `position` is in pixels from the buffer's start edge (its left edge in a
/// left-to-right line), before `margin_left`, as a word processor measures
/// stops from the column's edge. Past the last explicit stop, tabs reach
/// default stops every `tab_width` spaces, measured from the row's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabStop {
    pub position: f32,
    pub align: TabAlign,
    pub leader: Leader,
}

impl TabStop {
    /// A stop `position` pixels from the buffer's start edge.
    pub const fn new(position: f32, align: TabAlign, leader: Leader) -> Self {
        Self {
            position,
            align,
            leader,
        }
    }
}

/// The text after a tab, up to the next tab or the row's end, as a
/// center, right or decimal stop aligns it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Segment {
    pub(crate) width: f32,
    /// The width before the segment's first `.`, when it has one.
    pub(crate) point: Option<f32>,
}

/// A tab's advance and the leader that fills it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reach {
    pub(crate) advance: f32,
    pub(crate) leader: Leader,
}

/// The stops one line lays its tabs out against, and where each row starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ruler<'a> {
    stops: &'a [TabStop],
    /// Default stops every this many spaces.
    width: u16,
    /// The first row's start edge, from the buffer's start edge.
    first: f32,
    /// Every later row's start edge, from the buffer's start edge.
    rest: f32,
}

impl<'a> Ruler<'a> {
    pub(crate) const fn new(stops: &'a [TabStop], width: u16, first: f32, rest: f32) -> Self {
        Self {
            stops,
            width,
            first,
            rest,
        }
    }

    /// Whether any stop aligns the text after it, so a tab's advance
    /// depends on that text.
    pub(crate) fn aligns(&self) -> bool {
        self.stops.iter().any(|stop| stop.align != TabAlign::Left)
    }

    /// The advance of a tab `x` pixels after the start of row `row`, where
    /// `space` is the tab's own space advance and `following` the text after
    /// it. On a row `width` wide, a tab never reaches past the row's end:
    /// the text after it wraps instead.
    pub(crate) fn advance(
        &self,
        x: f32,
        row: usize,
        space: f32,
        width: Option<f32>,
        following: Segment,
    ) -> Reach {
        let origin = if row == 0 { self.first } else { self.rest };
        let reach = self.reach(x, origin, space, following);
        Reach {
            advance: match width {
                Some(width) => reach.advance.min((width - x).max(0.0)),
                None => reach.advance,
            },
            leader: reach.leader,
        }
    }

    /// The advance to the next stop after `x` on a row starting at `origin`.
    fn reach(&self, x: f32, origin: f32, space: f32, following: Segment) -> Reach {
        if let Some(stop) = self.stops.iter().find(|stop| stop.position - origin > x) {
            let room = stop.position - origin - x;
            let advance = match stop.align {
                TabAlign::Left => room,
                TabAlign::Center => room - following.width / 2.0,
                TabAlign::Right => room - following.width,
                TabAlign::Decimal => room - following.point.unwrap_or(following.width),
            };
            return Reach {
                advance: advance.max(0.0),
                leader: stop.leader,
            };
        }
        let interval = f32::from(self.width) * space;
        let advance = if interval.is_finite() && interval > 0.0 {
            (math::floorf(x / interval) + 1.0) * interval - x
        } else {
            space.max(0.0)
        };
        Reach {
            advance,
            leader: Leader::None,
        }
    }
}

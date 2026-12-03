// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tab stops, and the advance a tab takes at layout time.

use crate::math;

/// How the text after a tab lines up with the stop it reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabAlign {
    /// The text starts at the stop.
    #[default]
    Left,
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
}

impl TabStop {
    /// A stop `position` pixels from the buffer's start edge.
    pub const fn new(position: f32, align: TabAlign) -> Self {
        Self { position, align }
    }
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

    /// The advance of a tab `x` pixels after the start of row `row`, where
    /// `space` is the tab's own space advance. On a row `width` wide, a tab
    /// never reaches past the row's end: the text after it wraps instead.
    pub(crate) fn advance(&self, x: f32, row: usize, space: f32, width: Option<f32>) -> f32 {
        let origin = if row == 0 { self.first } else { self.rest };
        let advance = self.reach(x, origin, space);
        match width {
            Some(width) => advance.min((width - x).max(0.0)),
            None => advance,
        }
    }

    /// The advance to the next stop after `x` on a row starting at `origin`.
    fn reach(&self, x: f32, origin: f32, space: f32) -> f32 {
        if let Some(stop) = self.stops.iter().find(|stop| stop.position - origin > x) {
            return match stop.align {
                TabAlign::Left => stop.position - origin - x,
            };
        }
        let interval = f32::from(self.width) * space;
        if !(interval.is_finite() && interval > 0.0) {
            return space.max(0.0);
        }
        (math::floorf(x / interval) + 1.0) * interval - x
    }
}

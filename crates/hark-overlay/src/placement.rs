//! Where the overlay window goes on screen. Coordinates are points, origin top-left, y down.

use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};

/// Distance from the screen bottom to the bottom of the overlay.
pub const BOTTOM_OFFSET: f32 = 104.0;
/// Distance from the top of the screen to the top of the overlay: clears the menu bar and notch.
pub const TOP_OFFSET: f32 = 84.0;
/// Least gap kept below the usable area's top edge when it starts lower than the offset.
pub const TOP_MIN_GAP: f32 = 16.0;
/// Margin to the side edge for the corner placement.
pub const CORNER_MARGIN: f32 = 48.0;
/// Widest the overlay gets, centred placements.
pub const WIDE_WIDTH: f32 = 1100.0;
/// Width of the compact one-line pill.
pub const COMPACT_WIDTH: f32 = crate::tokens::TICKER_WIDTH;
/// Widest the overlay gets, corner placement.
pub const CORNER_WIDTH: f32 = 420.0;

/// A rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// The screen the overlay appears on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// The whole screen.
    pub frame: Rect,
    /// The part not covered by the menu bar or Dock.
    pub visible: Rect,
}

/// Where the overlay sits, derived from `[captions]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Widest the overlay may be.
    pub max_width: f32,
    /// Which text edge the content hugs.
    pub align: CaptionAlign,
}

impl Placement {
    /// Placement for a `[captions]` section. A corner overrides the alignment with its own side.
    pub fn from_config(cfg: &Captions) -> Self {
        match cfg.position {
            CaptionPosition::Corner => Self {
                max_width: CORNER_WIDTH,
                align: match cfg.corner {
                    CaptionCorner::Left => CaptionAlign::Left,
                    CaptionCorner::Right => CaptionAlign::Right,
                },
            },
            CaptionPosition::Compact => Self {
                max_width: WIDE_WIDTH,
                align: CaptionAlign::Center,
            },
            _ => Self {
                max_width: WIDE_WIDTH,
                align: cfg.align,
            },
        }
    }
}

impl Placement {
    /// The same placement with the width limited to what fits on `screen` between the side
    /// margins, so text wraps instead of running off the edge.
    pub fn on_screen(self, screen: Screen) -> Self {
        let avail = (screen.visible.w - 2.0 * CORNER_MARGIN).max(1.0);
        Self {
            max_width: self.max_width.min(avail),
            ..self
        }
    }
}

fn centred_column_x(area: Rect, w: f32, align: CaptionAlign) -> f32 {
    let column = WIDE_WIDTH.min(area.w);
    let left = area.x + (area.w - column) / 2.0;
    match align {
        CaptionAlign::Left => left,
        CaptionAlign::Center => left + (column - w) / 2.0,
        CaptionAlign::Right => left + column - w,
    }
}

/// Top-left corner of a window of `size` (`w`, `h`) for `cfg` on `screen`. For the centred
/// placements the window hugs its content, so left and right alignment pin it to the matching
/// edge of the 1100 px column.
pub fn position(screen: Screen, size: (f32, f32), cfg: &Captions) -> (f32, f32) {
    let (w, h) = size;
    let f = screen.frame;
    match cfg.position {
        CaptionPosition::Compact => (
            centred_column_x(f, w, CaptionAlign::Center),
            f.y + f.h - BOTTOM_OFFSET - h,
        ),
        CaptionPosition::Bottom => (
            centred_column_x(f, w, cfg.align),
            f.y + f.h - BOTTOM_OFFSET - h,
        ),
        CaptionPosition::Top => (
            centred_column_x(screen.visible, w, cfg.align),
            (f.y + TOP_OFFSET).max(screen.visible.y + TOP_MIN_GAP),
        ),
        CaptionPosition::Corner => {
            let x = match cfg.corner {
                CaptionCorner::Left => f.x + CORNER_MARGIN,
                CaptionCorner::Right => f.x + f.w - CORNER_MARGIN - w,
            };
            (x, f.y + f.h - BOTTOM_OFFSET - h)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(position: CaptionPosition, corner: CaptionCorner) -> Captions {
        Captions {
            position,
            corner,
            align: CaptionAlign::Center,
            size: 20,
            lines: 2,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        }
    }

    fn screen() -> Screen {
        Screen {
            frame: Rect {
                x: 0.0,
                y: 0.0,
                w: 1440.0,
                h: 900.0,
            },
            visible: Rect {
                x: 0.0,
                y: 24.0,
                w: 1440.0,
                h: 850.0,
            },
        }
    }

    #[test]
    fn narrow_screens_limit_the_width() {
        let mut narrow = screen();
        narrow.visible.w = 1024.0;
        let wide = Placement::from_config(&cfg(CaptionPosition::Bottom, CaptionCorner::Left));
        assert_eq!(wide.on_screen(narrow).max_width, 1024.0 - 96.0);
        assert_eq!(wide.on_screen(screen()).max_width, WIDE_WIDTH);
        let corner = Placement::from_config(&cfg(CaptionPosition::Corner, CaptionCorner::Left));
        assert_eq!(corner.on_screen(narrow).max_width, CORNER_WIDTH);
        narrow.visible.w = 400.0;
        assert_eq!(corner.on_screen(narrow).max_width, 304.0);
    }

    #[test]
    fn bottom_is_centred_104_above_the_bottom() {
        let p = position(
            screen(),
            (1000.0, 110.0),
            &cfg(CaptionPosition::Bottom, CaptionCorner::Left),
        );
        assert_eq!(p, (220.0, 900.0 - 104.0 - 110.0));
    }

    #[test]
    fn compact_is_bottom_centre_whatever_the_alignment() {
        let mut c = cfg(CaptionPosition::Compact, CaptionCorner::Left);
        c.align = CaptionAlign::Left;
        assert_eq!(
            position(screen(), (380.0, 37.0), &c),
            (530.0, 900.0 - 104.0 - 37.0)
        );
        assert_eq!(Placement::from_config(&c).align, CaptionAlign::Center);
    }

    #[test]
    fn side_alignment_pins_to_the_column_edge() {
        let mut c = cfg(CaptionPosition::Bottom, CaptionCorner::Left);
        c.align = CaptionAlign::Left;
        assert_eq!(position(screen(), (400.0, 100.0), &c).0, 170.0);
        c.align = CaptionAlign::Right;
        assert_eq!(
            position(screen(), (400.0, 100.0), &c).0,
            170.0 + 1100.0 - 400.0
        );
    }

    #[test]
    fn top_clears_the_menu_bar() {
        let p = position(
            screen(),
            (600.0, 80.0),
            &cfg(CaptionPosition::Top, CaptionCorner::Left),
        );
        assert_eq!(p, (420.0, 84.0));
        let mut notch = screen();
        notch.visible.y = 100.0;
        let p = position(
            notch,
            (600.0, 80.0),
            &cfg(CaptionPosition::Top, CaptionCorner::Left),
        );
        assert_eq!(p.1, 116.0);
    }

    #[test]
    fn corners_hug_their_side() {
        let left = position(
            screen(),
            (400.0, 100.0),
            &cfg(CaptionPosition::Corner, CaptionCorner::Left),
        );
        let right = position(
            screen(),
            (400.0, 100.0),
            &cfg(CaptionPosition::Corner, CaptionCorner::Right),
        );
        assert_eq!(left, (48.0, 900.0 - 104.0 - 100.0));
        assert_eq!(right, (1440.0 - 48.0 - 400.0, 900.0 - 104.0 - 100.0));
    }

    #[test]
    fn corner_text_aligns_to_its_edge() {
        let mut c = cfg(CaptionPosition::Corner, CaptionCorner::Right);
        assert_eq!(Placement::from_config(&c).align, CaptionAlign::Right);
        assert_eq!(Placement::from_config(&c).max_width, CORNER_WIDTH);
        c.position = CaptionPosition::Bottom;
        assert_eq!(Placement::from_config(&c).align, CaptionAlign::Center);
        assert_eq!(Placement::from_config(&c).max_width, WIDE_WIDTH);
    }
}

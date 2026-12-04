//! The menu bar icons, drawn in code: a 44 px canvas (22 pt at 2x).

use crate::menu::IconState;

/// Canvas size in pixels.
pub const SIZE: u32 = 44;
/// Frames of the working animation, words arriving.
pub const WORKING_FRAMES: usize = 4;

const RED: [u8; 3] = [0xFF, 0x5A, 0x5F];
const AMBER: [u8; 3] = [0xF5, 0xC4, 0x6B];
const BLACK: [u8; 3] = [0, 0, 0];

/// An RGBA image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// `SIZE * SIZE * 4` bytes.
    pub rgba: Vec<u8>,
    /// Draw as a template image (monochrome, tinted by the menu bar).
    pub template: bool,
}

struct Canvas {
    rgba: Vec<u8>,
    strength: f32,
}

impl Canvas {
    fn new() -> Self {
        Self {
            rgba: vec![0; (SIZE * SIZE * 4) as usize],
            strength: 1.0,
        }
    }

    fn paint(&mut self, colour: [u8; 3], coverage: impl Fn(f32, f32) -> f32) {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0) * self.strength;
                if c <= 0.0 {
                    continue;
                }
                let i = ((y * SIZE + x) * 4) as usize;
                let a = (c * 255.0).round() as u8;
                if a > self.rgba[i + 3] {
                    self.rgba[i..i + 3].copy_from_slice(&colour);
                    self.rgba[i + 3] = a;
                }
            }
        }
    }

    fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, stroke: f32) {
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let (hx, hy) = (w / 2.0 - radius, h / 2.0 - radius);
        self.paint(BLACK, move |px, py| {
            let (dx, dy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
            let d =
                (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - radius;
            0.5 - (d.abs() - stroke / 2.0)
        });
    }

    fn line(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), stroke: f32) {
        self.paint(BLACK, move |px, py| {
            let (vx, vy) = (x1 - x0, y1 - y0);
            let t = (((px - x0) * vx + (py - y0) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
            let d = ((px - x0 - t * vx).powi(2) + (py - y0 - t * vy).powi(2)).sqrt();
            0.5 - (d - stroke / 2.0)
        });
    }

    fn disc(&mut self, colour: [u8; 3], radius: f32) {
        let c = SIZE as f32 / 2.0;
        self.paint(colour, move |x, y| {
            0.5 - (((x - c).powi(2) + (y - c).powi(2)).sqrt() - radius)
        });
    }

    fn band(&mut self, second_end: f32) {
        self.outline(4.0, 11.0, 36.0, 22.0, 4.0, 3.2);
        self.line((11.0, 18.8), (33.0, 18.8), 3.2);
        self.line((11.0, 25.2), (second_end, 25.2), 3.2);
    }
}

const PAUSED_STRENGTH: f32 = 0.4;
const READY_END: f32 = 22.0;
/// End x of the second caption line per working frame; the ready icon ends at 22.
const WORDS: [f32; WORKING_FRAMES] = [14.0, 18.0, 23.0, 28.0];

/// Draws the icon for `state`; `frame` only matters for [`IconState::Working`].
pub fn render(state: IconState, frame: usize) -> Icon {
    let mut c = Canvas::new();
    let template = match state {
        IconState::Ready => {
            c.band(READY_END);
            true
        }
        IconState::Paused => {
            c.strength = PAUSED_STRENGTH;
            c.band(READY_END);
            true
        }
        IconState::Working => {
            c.band(WORDS[frame % WORKING_FRAMES]);
            true
        }
        IconState::Listening => {
            c.disc(RED, 11.0);
            false
        }
        IconState::NeedsYou => {
            c.disc(AMBER, 11.0);
            false
        }
    };
    Icon {
        rgba: c.rgba,
        template,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(icon: &Icon, x: u32, y: u32) -> u8 {
        icon.rgba[((y * SIZE + x) * 4 + 3) as usize]
    }

    fn pixel(icon: &Icon, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * SIZE + x) * 4) as usize;
        [icon.rgba[i], icon.rgba[i + 1], icon.rgba[i + 2]]
    }

    #[test]
    fn dots_are_coloured_and_centred() {
        let red = render(IconState::Listening, 0);
        assert!(!red.template);
        assert_eq!(red.rgba.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(alpha(&red, 22, 22), 255);
        assert_eq!(pixel(&red, 22, 22), RED);
        assert_eq!(alpha(&red, 1, 1), 0);
        let amber = render(IconState::NeedsYou, 0);
        assert_eq!(pixel(&amber, 22, 22), AMBER);
    }

    #[test]
    fn ready_is_a_caption_band_template() {
        let ready = render(IconState::Ready, 0);
        assert!(ready.template);
        assert_eq!(alpha(&ready, 22, 11), 255, "top edge of the outline");
        assert_eq!(alpha(&ready, 4, 22), 255, "left edge of the outline");
        assert_eq!(alpha(&ready, 22, 19), 255, "first line");
        assert_eq!(alpha(&ready, 16, 25), 255, "second line");
        assert_eq!(alpha(&ready, 30, 25), 0, "second line is short");
        assert_eq!(alpha(&ready, 22, 22), 0, "between the lines");
        assert_eq!(alpha(&ready, 22, 29), 0, "below the lines inside the band");
        for (x, y) in [(0, 0), (43, 0), (0, 43), (43, 43)] {
            assert_eq!(alpha(&ready, x, y), 0);
        }
    }

    #[test]
    fn paused_is_the_ready_band_dimmed() {
        let ready = render(IconState::Ready, 0);
        let paused = render(IconState::Paused, 0);
        assert!(paused.template);
        for (x, y) in [(22, 11), (4, 22), (22, 19), (16, 25)] {
            let (r, p) = (alpha(&ready, x, y), alpha(&paused, x, y));
            assert!(p > 0 && p < r, "({x},{y}): {p} vs {r}");
        }
        assert_eq!(alpha(&paused, 22, 22), 0);
    }

    #[test]
    fn working_frames_differ_and_wrap() {
        let frames: Vec<_> = (0..WORKING_FRAMES)
            .map(|f| render(IconState::Working, f))
            .collect();
        for i in 0..frames.len() {
            for j in i + 1..frames.len() {
                assert_ne!(frames[i], frames[j]);
            }
        }
        assert_eq!(render(IconState::Working, WORKING_FRAMES), frames[0]);
    }
}

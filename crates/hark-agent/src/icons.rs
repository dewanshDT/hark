//! The four menu bar icons, drawn in code: a 44 px canvas (22 pt at 2x).

use crate::menu::IconState;

/// Canvas size in pixels.
pub const SIZE: u32 = 44;
/// Frames of the rippling working animation.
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
}

impl Canvas {
    fn new() -> Self {
        Self {
            rgba: vec![0; (SIZE * SIZE * 4) as usize],
        }
    }

    fn paint(&mut self, colour: [u8; 3], coverage: impl Fn(f32, f32) -> f32) {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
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

    fn bar(&mut self, colour: [u8; 3], cx: f32, height: f32, width: f32) {
        let cy = SIZE as f32 / 2.0;
        let (hw, hh) = (width / 2.0, height / 2.0);
        self.paint(colour, move |x, y| {
            let (dx, dy) = ((x - cx).abs(), (y - cy).abs() - (hh - hw));
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            0.5 - (outside + inside - hw)
        });
    }

    fn disc(&mut self, colour: [u8; 3], radius: f32) {
        let c = SIZE as f32 / 2.0;
        self.paint(colour, move |x, y| {
            0.5 - (((x - c).powi(2) + (y - c).powi(2)).sqrt() - radius)
        });
    }

    fn bars(&mut self, heights: &[f32]) {
        let width = 4.0;
        let gap = 4.0;
        let total = heights.len() as f32 * width + (heights.len() as f32 - 1.0) * gap;
        let left = (SIZE as f32 - total) / 2.0 + width / 2.0;
        for (i, h) in heights.iter().enumerate() {
            self.bar(BLACK, left + i as f32 * (width + gap), *h, width);
        }
    }
}

const READY: [f32; 5] = [12.0, 22.0, 32.0, 22.0, 12.0];
const RIPPLE: [[f32; 5]; WORKING_FRAMES] = [
    [12.0, 26.0, 16.0, 32.0, 14.0],
    [18.0, 14.0, 30.0, 20.0, 26.0],
    [28.0, 20.0, 12.0, 26.0, 32.0],
    [20.0, 32.0, 22.0, 12.0, 24.0],
];

/// Draws the icon for `state`; `frame` only matters for [`IconState::Working`].
pub fn render(state: IconState, frame: usize) -> Icon {
    let mut c = Canvas::new();
    let template = match state {
        IconState::Ready => {
            c.bars(&READY);
            true
        }
        IconState::Working => {
            c.bars(&RIPPLE[frame % WORKING_FRAMES]);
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
    fn waveform_is_a_template_with_a_tall_middle() {
        let ready = render(IconState::Ready, 0);
        assert!(ready.template);
        assert_eq!(alpha(&ready, 22, 22), 255);
        assert_eq!(alpha(&ready, 22, 8), 255);
        assert_eq!(alpha(&ready, 22, 2), 0);
        assert_eq!(alpha(&ready, 22 - 16, 8), 0, "outer bars are shorter");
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

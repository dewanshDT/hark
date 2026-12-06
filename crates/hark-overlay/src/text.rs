//! Text measurement and line wrapping, independent of the UI toolkit.

use std::sync::OnceLock;

use ttf_parser::Face;

const REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// The Inter weights Hark uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// 400
    Regular,
    /// 500
    Medium,
    /// 600
    SemiBold,
}

/// Measures the width of a run of text.
pub trait Measure {
    /// Width of `text` in px at `size` px.
    fn width(&self, text: &str, size: f32, weight: Weight) -> f32;
}

/// Measures with the bundled Inter font's advance widths.
pub struct InterMeasure;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn font_bytes(weight: Weight) -> &'static [u8] {
    match weight {
        Weight::Regular => REGULAR,
        Weight::Medium => MEDIUM,
        Weight::SemiBold => SEMIBOLD,
    }
}

fn faces() -> &'static [Face<'static>; 3] {
    static FACES: OnceLock<[Face<'static>; 3]> = OnceLock::new();
    FACES.get_or_init(|| {
        let parse = |data| Face::parse(data, 0).expect("bundled Inter font parses");
        [parse(REGULAR), parse(MEDIUM), parse(SEMIBOLD)]
    })
}

impl Measure for InterMeasure {
    fn width(&self, text: &str, size: f32, weight: Weight) -> f32 {
        let face = &faces()[weight as usize];
        let upem = f32::from(face.units_per_em());
        let mut units = 0u32;
        let mut missing = 0.0;
        for c in text.chars() {
            match face.glyph_index(c) {
                Some(g) => units += face.glyph_hor_advance(g).map_or(0, u32::from),
                #[cfg(feature = "soft")]
                None => missing += crate::fallback::advance(c, size),
                #[cfg(not(feature = "soft"))]
                None => missing += 0.0,
            }
        }
        // Kerning is ignored; a small allowance keeps lines from overflowing the band.
        (units as f32 / upem * size + missing) * 1.01
    }
}

/// Splits `words` into lines no wider than `max_width`, returning each line's word range.
/// A word wider than the line gets a line of its own.
pub fn wrap<S: AsRef<str>>(
    words: &[S],
    max_width: f32,
    size: f32,
    weight: Weight,
    measure: &dyn Measure,
) -> Vec<std::ops::Range<usize>> {
    let space = measure.width(" ", size, weight);
    let mut lines = Vec::new();
    let mut start = 0;
    let mut used = 0.0;
    for (i, word) in words.iter().enumerate() {
        let w = measure.width(word.as_ref(), size, weight);
        if i == start {
            used = w;
        } else if used + space + w <= max_width {
            used += space + w;
        } else {
            lines.push(start..i);
            start = i;
            used = w;
        }
    }
    if start < words.len() {
        lines.push(start..words.len());
    }
    lines
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Every character is `size / 2` wide.
    pub struct Fixed;

    impl Measure for Fixed {
        fn width(&self, text: &str, size: f32, _: Weight) -> f32 {
            text.chars().count() as f32 * size / 2.0
        }
    }

    #[test]
    fn wraps_on_width() {
        let words = ["aaaa", "bbbb", "cccc", "dd"];
        // 10 px per char: "aaaa bbbb" = 90, adding " cccc" = 140.
        let lines = wrap(&words, 100.0, 20.0, Weight::Medium, &Fixed);
        assert_eq!(lines, vec![0..2, 2..4]);
    }

    #[test]
    fn long_word_gets_its_own_line() {
        let words = ["a", "bbbbbbbbbbbb", "c"];
        let lines = wrap(&words, 50.0, 20.0, Weight::Medium, &Fixed);
        assert_eq!(lines, vec![0..1, 1..2, 2..3]);
    }

    #[test]
    fn empty_input_has_no_lines() {
        assert!(wrap::<&str>(&[], 50.0, 20.0, Weight::Medium, &Fixed).is_empty());
    }

    #[test]
    fn inter_is_wider_for_bigger_text_and_heavier_weight() {
        let m = InterMeasure;
        let a = m.width("Listening", 20.0, Weight::Medium);
        assert!(a > 60.0 && a < 140.0, "{a}");
        assert!(m.width("Listening", 40.0, Weight::Medium) > a * 1.9);
        assert!(
            m.width("Listening", 20.0, Weight::SemiBold)
                > m.width("Listening", 20.0, Weight::Regular)
        );
    }
}

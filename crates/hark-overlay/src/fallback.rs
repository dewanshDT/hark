//! Glyphs the bundled Inter lacks (CJK, emoji, Arabic, Indic) come from fonts the OS ships. Font
//! files are read when a caption needs them and dropped with [`release`] when the overlay closes.

use std::path::PathBuf;
use std::sync::Mutex;

use ttf_parser::{Face, GlyphId};

struct Loaded {
    name: &'static str,
    data: Option<Vec<u8>>,
}

static LOADED: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());

fn font_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        let root = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        Some(PathBuf::from(root).join("Fonts"))
    } else {
        None
    }
}

/// Files to try for `c`, most likely first.
fn candidates(c: char) -> &'static [&'static str] {
    match c as u32 {
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => &["malgun.ttf", "msyh.ttc"],
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF => {
            &["msyh.ttc", "YuGothR.ttc", "simsun.ttc", "malgun.ttf"]
        }
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF => &["seguiemj.ttf", "seguisym.ttf"],
        0x0E00..=0x0E7F => &["leelawui.ttf", "segoeui.ttf"],
        0x0900..=0x0DFF => &["nirmala.ttf", "segoeui.ttf"],
        _ => &["segoeui.ttf", "seguisym.ttf", "nirmala.ttf", "seguiemj.ttf"],
    }
}

/// Characters that join or modify neighbours and have no glyph of their own to draw.
fn invisible(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0xFE00..=0xFE0F | 0x1F3FB..=0x1F3FF)
}

/// Runs `f` with the first fallback face that has `c`.
pub(crate) fn with_glyph<R>(c: char, f: impl FnOnce(&Face<'_>, GlyphId) -> R) -> Option<R> {
    if invisible(c) {
        return None;
    }
    let dir = font_dir()?;
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    for name in candidates(c) {
        let at = match loaded.iter().position(|l| l.name == *name) {
            Some(at) => at,
            None => {
                loaded.push(Loaded {
                    name,
                    data: std::fs::read(dir.join(name)).ok(),
                });
                loaded.len() - 1
            }
        };
        let Some(data) = &loaded[at].data else {
            continue;
        };
        for index in 0..ttf_parser::fonts_in_collection(data).unwrap_or(1) {
            if let Ok(face) = Face::parse(data, index)
                && let Some(g) = face.glyph_index(c)
            {
                return Some(f(&face, g));
            }
        }
    }
    None
}

/// Advance of `c` in px at `size` px; zero when no fallback font has it.
pub(crate) fn advance(c: char, size: f32) -> f32 {
    with_glyph(c, |face, g| {
        f32::from(face.glyph_hor_advance(g).unwrap_or(0)) / f32::from(face.units_per_em()) * size
    })
    .unwrap_or(0.0)
}

/// Drops every font read so far.
pub(crate) fn release() {
    LOADED.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

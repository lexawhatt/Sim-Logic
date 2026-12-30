//! Display policy for the examples using the bundled DejaVu Sans face.
use sim_engine::FontError;
use sim_logic::prelude::*;

// A single-line preview bounds fallback work even during a large paste.
// Insert the caret in the original UTF-8 before substituting any glyphs.
pub fn preview(note: &str, preedit: &str, caret: Option<usize>) -> String {
    let (left, right) = preedit.split_at(caret.unwrap_or(preedit.len()));
    let before = note
        .chars()
        .chain(left.chars())
        .rev()
        .take(120)
        .collect::<Vec<_>>();
    before
        .into_iter()
        .rev()
        .chain(['|'])
        .chain(right.chars().take(120))
        .collect()
}

pub fn display(label: &mut ScreenTextVisual, text: &str) -> Result<(), TextError> {
    match label.set_text(text) {
        Err(TextError::Font(
            FontError::MissingGlyph { .. } | FontError::UnsupportedText { .. },
        )) => {}
        result => return result,
    }

    // Find unsupported scalar values only on the exceptional path. Shape the
    // completed line together so supported combining sequences remain intact.
    let font = label.font().clone();
    let mut session = font.shaping_session()?;
    let mut visible = String::with_capacity(text.len());
    for ch in text.chars() {
        match session.shape_line(ch.encode_utf8(&mut [0; 4])) {
            Ok(_) => visible.push(ch),
            Err(TextError::Font(
                FontError::MissingGlyph { .. } | FontError::UnsupportedText { .. },
            )) => visible.push('�'),
            Err(error) => return Err(error),
        }
    }
    match label.set_text_with_session(&mut session, &visible) {
        // A contextual cluster can still be unavailable even if its parts exist.
        Err(TextError::Font(
            FontError::MissingGlyph { .. } | FontError::UnsupportedText { .. },
        )) => label.set_text("�"),
        result => result,
    }
}

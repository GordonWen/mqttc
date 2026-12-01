//! Size and text measurement: byte formatting, glyph-width estimates and the
//! greedy button packing that keeps a preset row from overflowing.

use mqttc_core::i18n::t;

use crate::app::fs;

pub(crate) fn human_bytes(size: usize) -> String {
    if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else {
        format!("{:.2} MB", size as f64 / (1024.0 * 1024.0))
    }
}

/// One inline preset button: a little over nine CJK glyphs including padding.
pub(crate) const PRESET_BUTTON_GAP: f32 = 4.0;

/// Estimated rendered width of a preset button for a caption: glyph budget
/// plus horizontal padding. Overestimating CJK keeps the row from overflowing.
pub(crate) fn caption_button_width(caption: &str) -> f32 {
    let units = caption.chars().map(char_units).sum::<usize>();
    fs(units as f32 * 6.5 + 20.0)
}

/// Header room for the “More / Hide presets” toggle, estimated from the
/// localized label so the wider English text cannot push it off the row.
pub(crate) fn fold_button_width() -> f32 {
    let label = t("更多预设 ▸", "More presets ▸");
    fs(20.0 + label.chars().map(char_units).sum::<usize>() as f32 * 6.5)
}

/// Greedily count how many natural-width buttons fit into `budget`, including
/// the gaps between them.
pub(crate) fn pack_button_count(widths: &[f32], budget: f32) -> usize {
    let mut used = 0.0f32;
    let mut count = 0usize;
    for &width in widths {
        let add = if count == 0 {
            width
        } else {
            PRESET_BUTTON_GAP + width
        };
        if used + add > budget {
            break;
        }
        used += add;
        count += 1;
    }
    count
}

/// Rough width in half-em units, so CJK names truncate sooner than ASCII ones.
pub(crate) fn char_units(ch: char) -> usize {
    if ch.is_ascii() {
        1
    } else {
        2
    }
}

pub(crate) fn ellipsize(input: &str, max_units: usize) -> (String, bool) {
    if input.chars().map(char_units).sum::<usize>() <= max_units {
        return (input.to_string(), false);
    }
    let mut budget = max_units.saturating_sub(1); // reserve room for the ellipsis
    let mut out = String::new();
    for ch in input.chars() {
        let units = char_units(ch);
        if units > budget {
            break;
        }
        out.push(ch);
        budget -= units;
    }
    out.push('…');
    (out, true)
}

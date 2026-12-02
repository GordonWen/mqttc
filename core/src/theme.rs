//! Named palette for the visual skins, ported from the Slint reference.
//!
//! Shells convert these RGB tuples into their own color type once per frame.
//! Keeping the table here means the three ports cannot drift apart.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Skin;

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub window_bg: Rgb,
    pub panel_bg: Rgb,
    pub inset_bg: Rgb,
    pub hover_bg: Rgb,
    pub text_primary: Rgb,
    pub text_muted: Rgb,
    pub text_faint: Rgb,
    pub text_body: Rgb,
    pub accent: Rgb,
    pub accent_fg: Rgb,
    pub recv_bg: Rgb,
    pub recv_topic: Rgb,
    pub send_bg: Rgb,
    pub send_topic: Rgb,
    pub danger: Rgb,
}

const BLACK: Palette = Palette {
    window_bg: (0x16, 0x18, 0x1d),
    panel_bg: (0x1e, 0x22, 0x29),
    inset_bg: (0x12, 0x14, 0x1a),
    hover_bg: (0x3a, 0x3f, 0x49),
    text_primary: (0xf2, 0xf4, 0xf8),
    text_muted: (0x8b, 0x91, 0x9a),
    text_faint: (0x6d, 0x73, 0x7c),
    text_body: (0xe4, 0xe8, 0xef),
    accent: (0x2f, 0x6f, 0xd0),
    accent_fg: (0xff, 0xff, 0xff),
    recv_bg: (0x1b, 0x2f, 0x24),
    recv_topic: (0x4e, 0xcf, 0x7a),
    send_bg: (0x1d, 0x2f, 0x4a),
    send_topic: (0x5a, 0xa7, 0xff),
    danger: (0xe8, 0x5d, 0x5d),
};

const WHITE: Palette = Palette {
    window_bg: (0xe8, 0xed, 0xf3),
    panel_bg: (0xff, 0xff, 0xff),
    inset_bg: (0xf3, 0xf6, 0xfa),
    hover_bg: (0xe4, 0xea, 0xf2),
    text_primary: (0x1c, 0x24, 0x30),
    text_muted: (0x5b, 0x65, 0x73),
    text_faint: (0x7a, 0x84, 0x91),
    text_body: (0x1c, 0x24, 0x30),
    accent: (0x2f, 0x6f, 0xd0),
    accent_fg: (0xff, 0xff, 0xff),
    recv_bg: (0xe4, 0xf6, 0xea),
    recv_topic: (0x1f, 0x8a, 0x4c),
    send_bg: (0xe4, 0xee, 0xfc),
    send_topic: (0x1d, 0x5f, 0xbf),
    danger: (0xc6, 0x28, 0x28),
};

/// Resolve System to Black/White and return the matching table.
/// `Custom` is resolved by [`CustomPalette::resolve`] before this is called;
/// falling back to Black keeps every caller total.
pub fn palette(skin: Skin) -> &'static Palette {
    match skin.resolve() {
        Skin::White => &WHITE,
        Skin::Custom => &BLACK,
        _ => &BLACK,
    }
}

// ------------------------------------------------------------ custom palette

/// One color slot in [`Palette`], with stable JSON keys and settings labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteField {
    WindowBg,
    PanelBg,
    InsetBg,
    HoverBg,
    TextPrimary,
    TextMuted,
    TextFaint,
    TextBody,
    Accent,
    AccentFg,
    RecvBg,
    RecvTopic,
    SendBg,
    SendTopic,
    Danger,
}

impl PaletteField {
    pub const ALL: [Self; 15] = [
        Self::WindowBg,
        Self::PanelBg,
        Self::InsetBg,
        Self::HoverBg,
        Self::TextPrimary,
        Self::TextMuted,
        Self::TextFaint,
        Self::TextBody,
        Self::Accent,
        Self::AccentFg,
        Self::RecvBg,
        Self::RecvTopic,
        Self::SendBg,
        Self::SendTopic,
        Self::Danger,
    ];

    /// Always-visible colors on the settings page.
    pub const COMMON: [Self; 10] = [
        Self::WindowBg,
        Self::PanelBg,
        Self::InsetBg,
        Self::Accent,
        Self::TextBody,
        Self::TextMuted,
        Self::RecvBg,
        Self::RecvTopic,
        Self::SendBg,
        Self::SendTopic,
    ];

    /// Folded under “更多颜色”.
    pub const MORE: [Self; 5] = [
        Self::HoverBg,
        Self::TextPrimary,
        Self::TextFaint,
        Self::AccentFg,
        Self::Danger,
    ];

    /// Stable key used in `mqttc.json`.
    pub fn key(self) -> &'static str {
        match self {
            Self::WindowBg => "window_bg",
            Self::PanelBg => "panel_bg",
            Self::InsetBg => "inset_bg",
            Self::HoverBg => "hover_bg",
            Self::TextPrimary => "text_primary",
            Self::TextMuted => "text_muted",
            Self::TextFaint => "text_faint",
            Self::TextBody => "text_body",
            Self::Accent => "accent",
            Self::AccentFg => "accent_fg",
            Self::RecvBg => "recv_bg",
            Self::RecvTopic => "recv_topic",
            Self::SendBg => "send_bg",
            Self::SendTopic => "send_topic",
            Self::Danger => "danger",
        }
    }

    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::WindowBg => ("窗口底色", "Window bg"),
            Self::PanelBg => ("面板底色", "Panel bg"),
            Self::InsetBg => ("输入框底色", "Input bg"),
            Self::HoverBg => ("悬停底色", "Hover bg"),
            Self::TextPrimary => ("高亮文字", "Primary text"),
            Self::TextMuted => ("次要文字", "Muted text"),
            Self::TextFaint => ("弱化文字", "Faint text"),
            Self::TextBody => ("正文文字", "Body text"),
            Self::Accent => ("强调色", "Accent"),
            Self::AccentFg => ("按钮文字", "Button text"),
            Self::RecvBg => ("接收气泡底色", "Recv bubble bg"),
            Self::RecvTopic => ("接收主题色", "Recv topic"),
            Self::SendBg => ("发送气泡底色", "Send bubble bg"),
            Self::SendTopic => ("发送主题色", "Send topic"),
            Self::Danger => ("危险色", "Danger"),
        }
    }

    pub fn get(self, p: &Palette) -> Rgb {
        match self {
            Self::WindowBg => p.window_bg,
            Self::PanelBg => p.panel_bg,
            Self::InsetBg => p.inset_bg,
            Self::HoverBg => p.hover_bg,
            Self::TextPrimary => p.text_primary,
            Self::TextMuted => p.text_muted,
            Self::TextFaint => p.text_faint,
            Self::TextBody => p.text_body,
            Self::Accent => p.accent,
            Self::AccentFg => p.accent_fg,
            Self::RecvBg => p.recv_bg,
            Self::RecvTopic => p.recv_topic,
            Self::SendBg => p.send_bg,
            Self::SendTopic => p.send_topic,
            Self::Danger => p.danger,
        }
    }

    fn set(self, p: &mut Palette, value: Rgb) {
        match self {
            Self::WindowBg => p.window_bg = value,
            Self::PanelBg => p.panel_bg = value,
            Self::InsetBg => p.inset_bg = value,
            Self::HoverBg => p.hover_bg = value,
            Self::TextPrimary => p.text_primary = value,
            Self::TextMuted => p.text_muted = value,
            Self::TextFaint => p.text_faint = value,
            Self::TextBody => p.text_body = value,
            Self::Accent => p.accent = value,
            Self::AccentFg => p.accent_fg = value,
            Self::RecvBg => p.recv_bg = value,
            Self::RecvTopic => p.recv_topic = value,
            Self::SendBg => p.send_bg = value,
            Self::SendTopic => p.send_topic = value,
            Self::Danger => p.danger = value,
        }
    }
}

/// `#rrggbb` (the leading `#` is optional). Anything else is ignored.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    Some((
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ))
}

pub fn to_hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// User-defined palette persisted in `mqttc.json`. Missing or unparsable
/// entries fall back to `base`, so partial files and mid-typing values are safe.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CustomPalette {
    /// Skin whose colors seed and back-fill this palette.
    #[serde(default)]
    pub base: String,
    /// `PaletteField::key()` → raw hex text (may be invalid while editing).
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
}

impl CustomPalette {
    pub fn from_base(skin: Skin) -> Self {
        let p = palette(skin);
        let mut colors = BTreeMap::new();
        for field in PaletteField::ALL {
            colors.insert(field.key().to_string(), to_hex(field.get(p)));
        }
        Self {
            base: skin.to_key().to_string(),
            colors,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Base skin used for fallback; `custom` or unknown keys become Black.
    pub fn base_skin(&self) -> Skin {
        let skin = Skin::from_key(&self.base).resolve();
        if skin == Skin::Custom {
            Skin::Black
        } else {
            skin
        }
    }

    /// Full palette with every valid override applied.
    pub fn resolve(&self) -> Palette {
        let mut p = *palette(self.base_skin());
        for field in PaletteField::ALL {
            if let Some(rgb) = self.colors.get(field.key()).and_then(|hex| parse_hex(hex)) {
                field.set(&mut p, rgb);
            }
        }
        p
    }

    /// Raw stored text, or the fallback color formatted as hex.
    pub fn text(&self, field: PaletteField, fallback: Rgb) -> String {
        self.colors
            .get(field.key())
            .cloned()
            .unwrap_or_else(|| to_hex(fallback))
    }

    pub fn set(&mut self, field: PaletteField, value: String) {
        self.colors.insert(field.key().to_string(), value);
    }

    /// Drop one override; the slot falls back to the base skin.
    pub fn reset(&mut self, field: PaletteField) {
        self.colors.remove(field.key());
    }

    /// Replace every entry with the base skin's colors, keeping the base key.
    pub fn refill(&mut self) {
        let base = self.base_skin();
        *self = Self::from_base(base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip_and_validation() {
        assert_eq!(parse_hex("#2F6FD0"), Some((0x2f, 0x6f, 0xd0)));
        assert_eq!(parse_hex("2f6fd0"), Some((0x2f, 0x6f, 0xd0)));
        assert_eq!(parse_hex("  #ffffff  "), Some((0xff, 0xff, 0xff)));
        assert_eq!(parse_hex("#fff"), None);
        assert_eq!(parse_hex("#gggggg"), None);
        assert_eq!(parse_hex("2f6fd0ff"), None);
        assert_eq!(to_hex((0x0a, 0x33, 0x2a)), "#0a332a");
    }

    #[test]
    fn from_base_fills_every_slot_and_matches_base() {
        let custom = CustomPalette::from_base(Skin::White);
        assert_eq!(custom.colors.len(), PaletteField::ALL.len());
        assert_eq!(custom.base_skin(), Skin::White);
        let resolved = custom.resolve();
        let base = *palette(Skin::White);
        for field in PaletteField::ALL {
            assert_eq!(field.get(&resolved), field.get(&base), "{:?}", field);
        }
    }

    #[test]
    fn resolve_ignores_invalid_values_and_reset_falls_back() {
        let mut custom = CustomPalette::from_base(Skin::Black);
        custom.set(PaletteField::Accent, "#123456".into());
        assert_eq!(
            PaletteField::Accent.get(&custom.resolve()),
            (0x12, 0x34, 0x56)
        );
        custom.set(PaletteField::Accent, "#12".into());
        assert_eq!(
            PaletteField::Accent.get(&custom.resolve()),
            PaletteField::Accent.get(palette(Skin::Black))
        );
        custom.set(PaletteField::Accent, "#123456".into());
        custom.reset(PaletteField::Accent);
        assert!(!custom.colors.contains_key("accent"));
        assert_eq!(
            PaletteField::Accent.get(&custom.resolve()),
            PaletteField::Accent.get(palette(Skin::Black))
        );
    }

    #[test]
    fn unknown_base_falls_back_to_black() {
        let mut custom = CustomPalette {
            base: "custom".into(),
            ..CustomPalette::default()
        };
        assert_eq!(custom.base_skin(), Skin::Black);
        custom.base = "nope".into();
        assert_eq!(custom.base_skin(), Skin::Black);
        assert_eq!(
            PaletteField::WindowBg.get(&custom.resolve()),
            PaletteField::WindowBg.get(palette(Skin::Black))
        );
    }

    #[test]
    fn more_and_common_cover_every_field_once() {
        let mut seen = Vec::new();
        seen.extend(PaletteField::COMMON);
        seen.extend(PaletteField::MORE);
        seen.sort_by_key(|f| f.key());
        let mut all = PaletteField::ALL.to_vec();
        all.sort_by_key(|f| f.key());
        assert_eq!(seen, all);
    }
}

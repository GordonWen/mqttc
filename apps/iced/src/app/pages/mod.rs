//! Read-only pages of the sidebar and the session tabs.
//!
//! `App`'s inherent impl is split across these modules: each file holds the view
//! methods of one page plus the helpers only those pages need. State, message
//! handling and the runtime stay in [`crate::app`]; the pages reach them through
//! `self.rt` and the `Msg` variants they return.

mod about;
mod chrome;
mod editor;
mod logs;
mod presets;
mod publis;
mod rules;
mod session_index;
mod settings;
mod subscriptions;

use std::time::Duration;

use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, text, tooltip};
use iced::Alignment;

use mqttc_core::i18n::t;

use crate::app::{fs, El, Msg};
use crate::style::{ButtonKind, Colors};

/// Padding shared by the compact text buttons and the tab-row chips beside
/// them, so both read as one control row.
pub(super) const ACTION_PAD: [u16; 2] = [4, 8];

/// Text button with a natural width, just the label plus a small inset: a
/// two-glyph label gets a two-glyph box. `None` renders the disabled state.
pub(super) fn compact_button<'a>(
    label: impl Into<String>,
    style: impl Fn(&iced::Theme, button::Status) -> button::Style + 'a,
    on_press: Option<Msg>,
) -> El<'a> {
    let widget = button(
        text(label.into())
            .size(fs(14.0))
            .wrapping(Wrapping::None),
    )
    .padding(ACTION_PAD)
    .style(style);
    match on_press {
        Some(msg) => widget.on_press(msg),
        None => widget,
    }
    .into()
}

/// Compact icon button for the four reorder controls at the head of a preset
/// row. Disabled at the list boundary so nothing moves in vain.
fn reorder_controls<'a>(
    c: &Colors,
    index: usize,
    total: usize,
    top: Msg,
    up: Msg,
    down: Msg,
    bottom: Msg,
) -> El<'a> {
    let can_up = index > 0;
    let can_down = index + 1 < total;
    row![
        reorder_text_button(c, "↑↑", can_up, ("移动到最顶", "Move to top"), top),
        reorder_text_button(c, "↑", can_up, ("上移一位", "Move up"), up),
        reorder_text_button(c, "↓", can_down, ("下移一位", "Move down"), down),
        reorder_text_button(c, "↓↓", can_down, ("移动到最低", "Move to bottom"), bottom),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .into()
}

/// Shared ghost-button metrics so preset and rule rows line up identically.
fn reorder_text_button<'a>(
    c: &Colors,
    glyph: &'static str,
    enabled: bool,
    tip: (&'static str, &'static str),
    msg: Msg,
) -> El<'a> {
    let color = if enabled {
        c.text_primary
    } else {
        c.text_faint
    };
    let button = button(text(glyph).size(fs(14.0)).color(color))
        .padding(4)
        .style(c.button_kind(ButtonKind::Ghost));
    let button = if enabled {
        button.on_press(msg)
    } else {
        button
    };
    tooltip(
        button,
        container(text(t(tip.0, tip.1)).size(fs(14.0)).color(c.text_primary))
            .padding(4)
            .style(c.inset()),
        tooltip::Position::Top,
    )
    .delay(Duration::from_millis(300))
    .into()
}

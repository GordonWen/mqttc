//! Connection form, payload editor and preset messages.

use std::path::Path;
use std::time::{Duration, Instant};

use iced::widget::text_editor;
use iced::Task;

use mqttc_core::i18n::t;

use crate::app::{
    fs, App, EnterUndo, Msg, PresetTextField, PUB_EDITOR_TEXT_SIZE, PUB_SCROLL_ID,
};

impl App {
    pub(super) fn editor_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::DroppedFile(path) => {
                // Connection settings are locked while a session is live, so
                // a drop must not rewrite certificate paths either.
                if !self.settings_locked() && self.fill_cert_path(&path) {
                    return self.touched();
                }
            }
            Msg::Publish => {
                // The form is hidden while the preset palette is open; a
                // publish must not send an invisible topic/payload.
                if !self.presets_open {
                    self.rt.apply_form();
                    self.rt.publish_form();
                }
            }
            Msg::PublishShortcut => {
                if !self.presets_open {
                    // The focused editor handles the same keystroke first and
                    // turns it into a newline; undo that edit before publishing.
                    if let Some(undo) = self.editor_enter.take() {
                        if undo.at.elapsed() < Duration::from_millis(200) {
                            if undo.replaced_selection {
                                self.editor = text_editor::Content::with_text(&undo.text);
                                self.rt.form.pub_payload = undo.text;
                            } else {
                                self.editor.perform(text_editor::Action::Edit(
                                    text_editor::Edit::Backspace,
                                ));
                                self.rt.form.pub_payload = self.editor.text();
                            }
                        }
                    }
                    self.rt.apply_form();
                    self.rt.publish_form();
                }
            }
            Msg::PublishPreset(index) => {
                self.rt.apply_form();
                self.rt.publish_preset(index);
            }
            Msg::TogglePresetPalette => {
                if !self.rt.form.presets.is_empty() {
                    self.presets_open = !self.presets_open;
                }
            }
            Msg::PresetMoveTop(index) => {
                if self.rt.form.move_preset_to(index, 0) {
                    self.persist_presets();
                }
            }
            Msg::PresetMoveUp(index) => {
                if self.rt.form.move_preset(index, -1) {
                    self.persist_presets();
                }
            }
            Msg::PresetMoveDown(index) => {
                if self.rt.form.move_preset(index, 1) {
                    self.persist_presets();
                }
            }
            Msg::PresetMoveBottom(index) => {
                let last = self.rt.form.presets.len().saturating_sub(1);
                if self.rt.form.move_preset_to(index, last) {
                    self.persist_presets();
                }
            }
            Msg::Format => {
                let _ = self.rt.format_payload();
                self.editor = text_editor::Content::with_text(&self.rt.form.pub_payload);
            }
            Msg::Timed => self.rt.toggle_timed(),
            Msg::GenId => {
                self.rt.form.client_id = mqttc_core::model::default_client_id();
                return self.touched();
            }
            Msg::AddPreset => {
                self.rt.form.add_preset();
                self.rt.apply_form();
                self.rt.persist();
            }
            Msg::DelPreset(index) => {
                self.rt.form.remove_preset(index);
                if self.rt.form.presets.is_empty() {
                    self.presets_open = false;
                }
                self.rt.apply_form();
                self.rt.persist();
            }
            Msg::PresetRetain(index, on) => {
                if let Some(preset) = self.rt.form.presets.get_mut(index) {
                    preset.retain = on;
                }
                self.rt.apply_form();
            }
            Msg::PresetNum(index, value) => {
                if let Some(preset) = self.rt.form.presets.get_mut(index) {
                    preset.qos = value;
                }
                self.rt.apply_form();
            }
            Msg::PresetFormat(index, value) => {
                if let Some(preset) = self.rt.form.presets.get_mut(index) {
                    preset.format = value;
                }
                self.rt.apply_form();
            }
            Msg::PresetText(index, field, value) => {
                if let Some(preset) = self.rt.form.presets.get_mut(index) {
                    match field {
                        PresetTextField::Name => preset.name = value,
                        PresetTextField::Topic => preset.topic = value,
                        PresetTextField::Payload => preset.payload = value,
                        PresetTextField::Props => preset.props = value,
                        PresetTextField::Expiry => preset.expiry = value,
                    }
                }
                self.rt.apply_form();
            }
            Msg::Field(field, value) => {
                field.set(&mut self.rt.form, value);
                return self.touched();
            }
            Msg::Num(field, value) => {
                field.set(&mut self.rt.form, value);
                return self.touched();
            }
            Msg::Flag(flag, on) => {
                flag.set(&mut self.rt.form, on);
                return self.touched();
            }
            Msg::PubEdit(action) => {
                // The editor grows inside the scrollable viewport, so its own
                // wheel scrolling would move text inside the clipped field.
                // Forward wheel lines to the viewport so its bar is used.
                if let text_editor::Action::Scroll { lines } = action {
                    let line_height = fs(PUB_EDITOR_TEXT_SIZE) * 1.3;
                    return iced::widget::operation::scroll_by(
                        iced::widget::Id::new(PUB_SCROLL_ID),
                        iced::widget::operation::AbsoluteOffset {
                            x: 0.0,
                            y: lines as f32 * line_height,
                        },
                    );
                }
                if matches!(&action, text_editor::Action::Edit(text_editor::Edit::Enter)) {
                    self.editor_enter = Some(EnterUndo {
                        at: Instant::now(),
                        text: self.editor.text(),
                        replaced_selection: self.editor.selection().is_some(),
                    });
                } else if self.editor_enter.is_some() {
                    self.editor_enter = None;
                }
                let is_edit = action.is_edit();
                let follow = matches!(
                    &action,
                    text_editor::Action::Edit(_) | text_editor::Action::Move(_)
                );
                self.editor.perform(action);
                let snap = follow && self.editor_at_end();
                if is_edit {
                    self.rt.form.pub_payload = self.editor.text();
                    let task = self.touched();
                    return if snap { self.snap_pub_editor() } else { task };
                }
                if snap {
                    return self.snap_pub_editor();
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// Flush a preset reorder from the draft form into the saved connection.
    fn persist_presets(&mut self) {
        self.rt.apply_form();
        self.rt.persist();
    }

    /// Whether the payload caret sits at the very end of the text.
    fn editor_at_end(&self) -> bool {
        let cursor = self.editor.cursor();
        let last = self.editor.line_count().saturating_sub(1);
        cursor.position.line == last
            && self
                .editor
                .line(cursor.position.line)
                .is_some_and(|line| cursor.position.column >= line.text.len())
    }

    /// Snap the payload viewport to the end after typing at the end.
    fn snap_pub_editor(&self) -> Task<Msg> {
        iced::widget::operation::snap_to(
            iced::widget::Id::new(PUB_SCROLL_ID),
            iced::widget::operation::RelativeOffset {
                x: None,
                y: Some(1.0),
            },
        )
    }

    /// Dropped certificate file → first empty TLS slot (then CA), enabling SSL.
    fn fill_cert_path(&mut self, path: &Path) -> bool {
        let value = path.to_string_lossy().into_owned();
        if value.trim().is_empty() {
            return false;
        }
        let lower = value.to_ascii_lowercase();
        let f = &mut self.rt.form;
        if lower.ends_with(".key") {
            f.ssl_key = value;
        } else if f.ssl_ca.trim().is_empty() {
            f.ssl_ca = value;
        } else if f.ssl_cert.trim().is_empty() {
            f.ssl_cert = value;
        } else if f.ssl_key.trim().is_empty() {
            f.ssl_key = value;
        } else {
            f.ssl_ca = value;
        }
        f.ssl = true;
        if let Some(id) = self.rt.active_id() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.rt.push_log(
                &id,
                "SYS",
                "",
                t(
                    &format!("已填入证书文件: {name}"),
                    &format!("Certificate file added: {name}"),
                )
                .into_bytes(),
            );
        }
        true
    }
}

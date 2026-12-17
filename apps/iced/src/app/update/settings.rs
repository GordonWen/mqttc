//! Appearance, palette and language messages.

use iced::Task;

use mqttc_core::theme::to_hex;

use crate::app::{App, Msg};

impl App {
    pub(super) fn settings_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Skin(choice) => {
                self.rt.set_skin_choice(choice);
                self.swatch_field = None;
            }
            Msg::CustomColor(field, value) => {
                self.rt.set_custom_color(field, value);
                return self.touched();
            }
            Msg::ResetCustomColor(field) => {
                self.rt.reset_custom_color(field);
                return self.touched();
            }
            Msg::CustomBase(index) => {
                self.rt.set_custom_base(index);
                return self.touched();
            }
            Msg::RefillCustom => {
                self.rt.refill_custom_palette();
                self.swatch_field = None;
            }
            Msg::ToggleMoreColors => self.more_colors = !self.more_colors,
            Msg::SwatchPanel(field) => {
                self.swatch_field = if self.swatch_field == field {
                    None
                } else {
                    field
                };
            }
            Msg::PickSwatch(color) => {
                if let Some(field) = self.swatch_field.take() {
                    self.rt.set_custom_color(field, to_hex(color));
                    return self.touched();
                }
            }
            Msg::Language(index) => self.rt.set_language(index),
            Msg::FontScale(scale) => self.rt.set_font_scale(scale),
            Msg::LogToFile(on) => self.rt.set_log_to_file(on),
            _ => {}
        }
        Task::none()
    }
}

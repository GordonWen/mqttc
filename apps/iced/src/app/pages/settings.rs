//! Settings page: skin and palette editing, language and font scale.

use iced::widget::text::Wrapping;
use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;
use mqttc_core::model::Skin;
use mqttc_core::theme::PaletteField;

use crate::app::{
    base_skin_opts, font_index, font_opts, fs, lang_opts, log_limit_opts, mono_font, pick,
    skin_opts, App, El, Msg, FONT_CHOICES, SWATCHES,
};
use crate::style::Colors;

impl App {
    /// One row of the custom-palette editor: chip, name, hex box, reset.
    fn color_row(&self, c: &Colors, field: PaletteField) -> El<'_> {
        let (zh, en) = field.label();
        let active = field.get(&self.rt.palette());
        let value = self.rt.custom_color_text(field);
        row![
            button(Space::new())
                .width(22)
                .height(22)
                .padding(4)
                .style(c.swatch_button(active, self.swatch_field == Some(field)))
                .on_press(Msg::SwatchPanel(Some(field))),
            text(t(zh, en))
                .size(fs(14.0))
                .color(c.text_body)
                .width(Length::Fill),
            text_input("", &value)
                .size(fs(14.0))
                .font(mono_font())
                .padding(4)
                .width(110)
                .style(c.input_style())
                .on_input(move |v| Msg::CustomColor(field, v)),
            button(text("↺").size(fs(14.0)))
                .padding(4)
                .style(c.ghost_button())
                .on_press(Msg::ResetCustomColor(field)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    }

    /// Inline chip grid rather than a popup, so it works across all three
    /// shells and never clips the row it was opened from.
    fn swatch_panel(&self, c: &Colors, field: PaletteField) -> El<'_> {
        let (zh, en) = field.label();
        let active = field.get(&self.rt.palette());
        let mut chips = row![].spacing(4);
        for color in SWATCHES {
            chips = chips.push(
                button(Space::new())
                    .width(20)
                    .height(20)
                    .padding(4)
                    .style(c.swatch_button(color, color == active))
                    .on_press(Msg::PickSwatch(color)),
            );
        }
        let chips = chips.wrap();
        container(
            column![
                row![
                    text(t("选择颜色", "Pick a colour"))
                        .size(fs(14.0))
                        .color(c.text_primary),
                    text(t(zh, en)).size(fs(12.0)).color(c.text_faint),
                    Space::new().width(Length::Fill),
                    button(text("×").size(fs(14.0)))
                        .padding(4)
                        .style(c.ghost_button())
                        .on_press(Msg::SwatchPanel(None)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                chips,
            ]
            .spacing(4),
        )
        .padding(4)
        .style(c.inset())
        .into()
    }

    fn color_rows(&self, c: &Colors, fields: &[PaletteField]) -> El<'_> {
        let mut rows = column![].spacing(4);
        for &field in fields {
            rows = rows.push(self.color_row(c, field));
            // Keep the chip panel next to the row it belongs to; otherwise a
            // click in the folded-open list would push it out of view.
            if self.swatch_field == Some(field) {
                rows = rows.push(self.swatch_panel(c, field));
            }
        }
        rows.into()
    }

    fn custom_palette_section(&self, c: &Colors) -> El<'_> {
        let base = self.rt.custom_palette().base_skin().to_index();
        let hidden = PaletteField::MORE.len();
        let (glyph, more_label) = if self.more_colors {
            ("▾", t("收起更多颜色", "Show fewer colours"))
        } else {
            (
                "▸",
                t(
                    &format!("展开更多颜色（还有 {hidden} 项）"),
                    &format!("Show more colours ({hidden} more)"),
                ),
            )
        };
        let toggle = button(
            row![
                text(glyph).size(fs(14.0)).color(c.text_muted),
                text(more_label).size(fs(14.0)),
                Space::new().width(Length::Fill),
            ]
            .spacing(4)
            .width(Length::Fill)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(4)
        .style(c.disclosure_button(self.more_colors))
        .on_press(Msg::ToggleMoreColors);

        let mut body = column![
            row![
                text(t("自定义配色", "Custom palette"))
                    .size(fs(14.0))
                    .color(c.text_primary),
                Space::new().width(Length::Fill),
                text(t("基础皮肤", "Base skin")).size(fs(12.0)).color(c.text_faint),
                pick(c, &base_skin_opts(), base, Msg::CustomBase),
                button(text(t("按基础重置", "Reset to base")).size(fs(14.0)))
                    .padding(4)
                    .style(c.ghost_button())
                    .on_press(Msg::RefillCustom),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            self.hint(
                c,
                t(
                    "点色块选预设，或直接输入 #rrggbb；无效值自动回退到基础皮肤",
                    "Tap a chip for a preset or type #rrggbb; invalid values fall back to the base skin"
                ),
            ),
            self.color_rows(c, &PaletteField::COMMON),
            toggle,
        ]
        .spacing(4);
        if self.more_colors {
            body = body.push(self.color_rows(c, &PaletteField::MORE));
        }
        container(body).padding(4).style(c.inset()).into()
    }

    pub(super) fn page_settings(&self, c: &Colors) -> El<'_> {
        let header = text(t("设置", "Settings"))
            .size(fs(18.0))
            .color(c.text_primary)
            .width(Length::Fill)
            .wrapping(Wrapping::WordOrGlyph);
        let mut body = column![
            self.section(c, &t("外观", "Appearance")),
            row![
                text(t("皮肤", "Skin")).size(fs(14.0)).color(c.text_body),
                pick(c, &skin_opts(), self.rt.prefs.skin_choice, Msg::Skin),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            self.hint(
                c,
                t(
                    "跟随系统会按 Windows/macOS/Linux 的深浅色自动切换",
                    "System follows the OS light/dark setting on Windows/macOS/Linux"
                )
            ),
            row![
                text(t("语言", "Language")).size(fs(14.0)).color(c.text_body),
                pick(c, &lang_opts(), self.rt.prefs.language, Msg::Language),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            row![
                text(t("字号", "Text size")).size(fs(14.0)).color(c.text_body),
                pick(
                    c,
                    &font_opts(),
                    font_index(self.rt.prefs.font_scale),
                    |index| Msg::FontScale(FONT_CHOICES[index as usize].0),
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            self.hint(
                c,
                t(
                    "字号按比例缩放整个界面，适合高分屏或视力需要放大时使用",
                    "Text size scales the whole interface — handy on high-DPI or hard-to-read displays"
                )
            ),
        ]
        .spacing(4);

        if self.rt.skin() == Skin::Custom {
            body = body.push(self.custom_palette_section(c));
        }

        body = body
            .push(Space::new().height(8))
            .push(self.section(c, &t("日志", "Logs")))
            .push(
                row![
                    text(t("历史上限", "History limit"))
                        .size(fs(14.0))
                        .color(c.text_body),
                    pick(
                        c,
                        &log_limit_opts(),
                        self.rt.config.log_limit as i32,
                        Msg::LogLimit
                    ),
                    self.hint(
                        c,
                        t(
                            &format!(
                                "每条连接单独保留最近 {} 条；超出后丢弃最旧的",
                                self.rt.config.log_limit
                            ),
                            &format!(
                                "Keep the latest {} per connection; the oldest entries are dropped when full",
                                self.rt.config.log_limit
                            )
                        )
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .push(self.hint(
                c,
                t(
                    "大报文在气泡内自动截断，点“展开”查看；单连接原始数据另有 16 MB 内存上限",
                    "Large payloads are truncated inline — use Open to expand; raw data is capped at 16 MB per connection"
                ),
            ))
            .push(
                checkbox(self.rt.config.log_to_file)
                    .label(t("自动保存日志到文件", "Auto-save logs to files"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle(Msg::LogToFile),
            )
            .push(self.hint(
                c,
                if self.rt.config.log_to_file {
                    t(
                        &format!(
                            "日志实时写入 {}，每条连接按天一个文件，单文件 64 MB 自动分卷；不受历史上限和暂停影响，适合 7×24 长时间运行",
                            mqttc_core::config::log_dir().display()
                        ),
                        &format!(
                            "Rows are appended in real time to {} — one file per connection per day, rolling over at 64 MB each; unaffected by the history limit or Pause, built for 7×24 runs",
                            mqttc_core::config::log_dir().display()
                        ),
                    )
                } else {
                    t(
                        "开启后所有收发与系统日志实时落盘，关闭程序或清空日志都不会丢失历史记录",
                        "When on, every captured row is written to disk as it arrives, so closing the app or clearing the view never loses history"
                    )
                },
            ));
        if let Some(err) = self.rt.log_file_error() {
            body = body.push(text(err).size(fs(12.0)).color(c.danger));
        }
        let dropped = self.rt.log_file_dropped();
        if dropped > 0 {
            body = body.push(
                text(t(
                    &format!("写入积压，已丢弃 {dropped} 条日志"),
                    &format!("Write backlog: {dropped} rows were dropped"),
                ))
                .size(fs(12.0))
                .color(c.danger),
            );
        }
        body = body
            .push(Space::new().height(8))
            .push(self.section(c, &t("配置文件", "Configuration")))
            .push(self.hint(
                c,
                t(
                    "所有设置写入 exe 同目录的 mqttc.json，复制整个目录即可迁移",
                    "Everything is stored in mqttc.json next to the exe; copy the folder to migrate"
                ),
            ));

        container(column![header, scrollable(body).spacing(4).height(Length::Fill),].spacing(4))
            .padding(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

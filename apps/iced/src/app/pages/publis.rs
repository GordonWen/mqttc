//! Publish card: the quick-publish strip, preset palette and payload editor.

use std::time::Duration;

use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, responsive, row, scrollable, text, text_editor,
    text_input, tooltip, Space, Stack,
};
use iced::{Alignment, Length, Padding};

use mqttc_core::i18n::t;

use crate::app::{
    format_opts, fs, mono_font, pick, preset_caption, qos_opts, App, El, Field, Flag, Msg, Num,
    PUB_EDITOR_TEXT_SIZE, PUB_SCROLL_ID,
};
use crate::metrics::{
    caption_button_width, fold_button_width, pack_button_count, PRESET_BUTTON_GAP,
};
use crate::style::{ButtonKind, Colors};

impl App {
    /// One quick-publish button, sized to its name and capped at about nine
    /// CJK glyphs. `max_units` is the display budget; truncated names expose
    /// the full text through a tooltip.
    fn preset_button(&self, c: &Colors, index: usize, max_units: usize) -> El<'_> {
        let preset = &self.rt.form.presets[index];
        let (caption, full) = preset_caption(preset, index, max_units);
        let sized = button(text(caption).size(fs(14.0)))
            .padding([5, 8])
            .width(Length::Shrink)
            .style(c.ghost_button())
            .on_press(Msg::PublishPreset(index));
        match full {
            Some(full) => tooltip(
                sized,
                container(text(full).size(fs(14.0)).color(c.text_primary))
                    .padding([5, 8])
                    .style(c.inset()),
                tooltip::Position::Top,
            )
            .delay(Duration::from_millis(300))
            .into(),
            None => sized.into(),
        }
    }

    /// Header strip: as many presets as fit at their natural widths, with the
    /// fold toggle kept at the far right.
    fn quick_presets(&self, c: &Colors, available: f32) -> El<'_> {
        let order: Vec<usize> = (0..self.rt.form.presets.len()).collect();
        let widths: Vec<f32> = order
            .iter()
            .map(|&index| {
                let (caption, _) = preset_caption(&self.rt.form.presets[index], index, 18);
                caption_button_width(&caption)
            })
            .collect();
        let all_width =
            widths.iter().sum::<f32>() + widths.len().saturating_sub(1) as f32 * PRESET_BUTTON_GAP;
        let shown = if !self.presets_open && all_width <= available {
            widths.len()
        } else {
            pack_button_count(&widths, available - fold_button_width() - PRESET_BUTTON_GAP)
        };
        let mut strip = row![].spacing(PRESET_BUTTON_GAP).align_y(Alignment::Center);
        for &index in order.iter().take(shown) {
            strip = strip.push(self.preset_button(c, index, 18));
        }
        if order.len() > shown || self.presets_open {
            let label = if self.presets_open {
                t("收起预设 ▾", "Hide presets ▾")
            } else {
                t("更多预设 ▸", "More presets ▸")
            };
            strip = strip.push(
                button(text(label).size(fs(14.0)))
                    .padding([4, 10])
                    .style(c.ghost_button())
                    .on_press(Msg::TogglePresetPalette),
            );
        }
        strip.into()
    }

    /// Folded-open preset grid, shown in place of the publish form so long
    /// lists get the whole card body instead of a horizontal scroll.
    fn preset_palette(&self, c: &Colors) -> El<'_> {
        let order: Vec<usize> = (0..self.rt.form.presets.len()).collect();
        let widths: Vec<(usize, f32)> = order
            .iter()
            .map(|&index| {
                let (caption, _) = preset_caption(&self.rt.form.presets[index], index, 18);
                (index, caption_button_width(&caption))
            })
            .collect();
        let colors = *c;
        let grid = responsive(move |size| {
            // Pack whole buttons greedily, wrapping once the next natural
            // width no longer fits the current row.
            let mut rows = column![].spacing(6);
            let mut current = row![].spacing(PRESET_BUTTON_GAP);
            let mut used = 0.0f32;
            for &(index, width) in &widths {
                let add = if used > 0.0 {
                    PRESET_BUTTON_GAP + width
                } else {
                    width
                };
                if used > 0.0 && used + add > size.width {
                    rows = rows.push(current);
                    current = row![].spacing(PRESET_BUTTON_GAP);
                    used = width;
                } else {
                    used += add;
                }
                current = current.push(self.preset_button(&colors, index, 18));
            }
            if used > 0.0 {
                rows = rows.push(current);
            }
            rows.into()
        })
        .height(Length::Shrink);
        column![
            self.hint(
                c,
                t(
                    "点击预设立即发布；可在“预设发布”页用行首箭头调整顺序",
                    "Click a preset to publish; reorder them with the arrows in the Publish presets tab"
                )
                .to_string(),
            ),
            container(scrollable(grid).height(Length::Fixed(168.0)))
                .padding(8)
                .style(c.inset()),
        ]
        .spacing(6)
        .into()
    }

    pub(super) fn publish_card(&self, c: &Colors) -> El<'_> {
        let f = &self.rt.form;
        let timed = self.rt.timed_running();
        let palette_open = self.presets_open && !f.presets.is_empty();

        let topic_row = row![
            text_input("mqttc/mvp/hello", &f.pub_topic)
                .size(fs(14.0))
                .padding([5, 7])
                .width(Length::Fill)
                .style(c.input_style())
                .on_input(|v| Msg::Field(Field::PubTopic, v)),
            pick(c, &qos_opts(), f.pub_qos, |v| Msg::Num(Num::PubQos, v)),
            checkbox(f.pub_retain)
                .label("Retain")
                .size(fs(15.0))
                .text_size(fs(14.0))
                .style(c.checkbox_style())
                .on_toggle(|v| Msg::Flag(Flag::PubRetain, v)),
            pick(c, &format_opts(), f.pub_format, |v| Msg::Num(
                Num::PubFormat,
                v
            )),
            button(text(t("美化", "Pretty")).size(fs(14.0)))
                .padding([4, 8])
                .style(c.ghost_button())
                .on_press(Msg::Format),
        ]
        .spacing(5)
        .align_y(Alignment::Center);

        let props_row = row![
            text(t("用户属性", "User props"))
                .size(fs(14.0))
                .color(c.text_faint),
            text_input("k=v;k2=v2", &f.pub_props)
                .size(fs(14.0))
                .padding([4, 7])
                .width(Length::Fill)
                .style(c.input_style())
                .on_input(|v| Msg::Field(Field::PubProps, v)),
            text(t("过期 (s)", "Expiry (s)"))
                .size(fs(14.0))
                .color(c.text_faint),
            text_input("0", &f.pub_expiry)
                .size(fs(14.0))
                .padding([4, 7])
                .width(70)
                .style(c.input_style())
                .on_input(|v| Msg::Field(Field::PubExpiry, v)),
            self.hint(c, t("JSON 自动带 content-type", "JSON adds content-type"),),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let timed_row = row![
            text_input("5", &f.timed_interval)
                .size(fs(14.0))
                .padding([5, 7])
                .width(70)
                .style(c.input_style())
                .on_input(|v| Msg::Field(Field::TimedInterval, v)),
            text(t("秒一次", "sec interval"))
                .size(fs(14.0))
                .color(c.text_faint),
            button(
                text(if timed {
                    t("停止定时", "Stop timed")
                } else {
                    t("开始定时", "Start timed")
                })
                .size(fs(14.0))
            )
            .padding([5, 12])
            .style(c.button_kind(if timed {
                ButtonKind::DangerOutline
            } else {
                ButtonKind::Ghost
            }))
            .on_press(Msg::Timed),
            Space::new().width(Length::Fill),
            // The shortcut hint sits beside Publish instead of on its own
            // row, leaving the log area that much taller.
            self.hint(c, t("Ctrl+Enter 发布", "Ctrl+Enter publishes").to_string(),),
            button(text(t("发布", "Publish")).size(fs(14.0)))
                .padding([5, 14])
                .style(c.primary_button())
                .on_press(Msg::Publish),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let body: El<'_> = if palette_open {
            container(self.preset_palette(c))
                .width(Length::Fill)
                .padding(Padding {
                    right: 8.0,
                    ..Padding::default()
                })
                .into()
        } else {
            // MQTT 5-only properties stay out of the way on 3.1.1.
            let mut stack = column![topic_row].spacing(6);
            if f.protocol == 1 {
                stack = stack.push(props_row);
            }
            let rows = container(stack).width(Length::Fill).padding(Padding {
                right: 8.0,
                ..Padding::default()
            });
            // The viewport keeps four text lines (81 = 2 * 8 padding + 4 *
            // 16.25 line height at 12.5 pt). A `Stack` holds that height as a
            // backdrop instead of passing it to the scrollable as a minimum:
            // with a fixed scrollable height the editor would be clamped to
            // 81 there and then add its own padding, making the content 97 px
            // and the scrollbar permanently visible. Here the editor shrinks
            // to `min_height` + padding, so the bar only shows once the text
            // really overflows.
            let editor = Stack::with_children([
                Space::new().width(Length::Fill).height(81).into(),
                scrollable(
                    text_editor(&self.editor)
                        .wrapping(Wrapping::WordOrGlyph)
                        .padding(Padding {
                            top: 8.0,
                            right: 14.0,
                            bottom: 8.0,
                            left: 8.0,
                        })
                        .min_height(65.0)
                        .size(fs(PUB_EDITOR_TEXT_SIZE))
                        .font(mono_font())
                        .style(c.editor_style())
                        .on_action(Msg::PubEdit),
                )
                .id(iced::widget::Id::new(PUB_SCROLL_ID))
                .height(Length::Shrink)
                .into(),
            ]);
            let timed = container(timed_row).width(Length::Fill).padding(Padding {
                right: 8.0,
                ..Padding::default()
            });
            column![rows, editor, timed].spacing(6).into()
        };

        let colors = *c;
        let quick = responsive(move |size| {
            row![
                Space::new().width(Length::Fill),
                self.quick_presets(&colors, size.width),
            ]
            .align_y(Alignment::Center)
            .into()
        })
        .height(Length::Shrink);

        let header = container(
            row![self.section(c, &t("发布", "Publish")), quick,].align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding {
            right: 8.0,
            ..Padding::default()
        });

        container(column![header, body].spacing(6))
            // Same asymmetric padding as the log card, so both scrollbars hug
            // the card border at the same x position.
            .padding(Padding {
                top: 10.0,
                right: 2.0,
                bottom: 10.0,
                left: 10.0,
            })
            .style(c.inset())
            .into()
    }
}

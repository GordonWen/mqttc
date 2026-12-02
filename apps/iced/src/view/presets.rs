//! Publish presets tab: preset list plus the per-preset editor.

use std::time::Duration;

use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input, tooltip, Space,
};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;

use super::reorder_controls;
use crate::app::{format_opts, fs, l, pick, qos_opts, App, El, Msg, PresetTextField};
use crate::style::Colors;

impl App {
    pub(crate) fn page_presets(&self, c: &Colors) -> El<'_> {
        let mut list = column![].spacing(8);
        let count = self.rt.form.presets.len();
        // Publish properties exist only on 5.0; hide the whole line on 3.1.1.
        let v5 = self.rt.form.protocol == 1;
        for (index, preset) in self.rt.form.presets.iter().enumerate() {
            let mut card_body = column![
                row![
                    text_input(l("名称", "Name"), &preset.name)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(140)
                        .style(c.input_style())
                        .on_input(move |v| Msg::PresetText(index, PresetTextField::Name, v)),
                    text_input("mqttc/mvp/hello", &preset.topic)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::PresetText(index, PresetTextField::Topic, v)),
                    pick(c, &qos_opts(), preset.qos, move |v| Msg::PresetNum(
                        index, v
                    )),
                    checkbox(preset.retain)
                        .label("Retain")
                        .size(fs(15.0))
                        .text_size(fs(14.0))
                        .style(c.checkbox_style())
                        .on_toggle(move |v| Msg::PresetRetain(index, v)),
                    pick(
                        c,
                        &format_opts(),
                        preset.format,
                        move |v| Msg::PresetFormat(index, v)
                    ),
                    reorder_controls(
                        c,
                        index,
                        count,
                        Msg::PresetMoveTop(index),
                        Msg::PresetMoveUp(index),
                        Msg::PresetMoveDown(index),
                        Msg::PresetMoveBottom(index),
                    ),
                    button(text("×").size(fs(14.0)))
                        .padding([3, 7])
                        .style(c.danger_button())
                        .on_press(Msg::DelPreset(index)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
                row![
                    text_input(l("内容", "Payload"), &preset.payload)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::PresetText(index, PresetTextField::Payload, v)),
                    tooltip(
                        button(text(t("发送", "Send")).size(fs(14.0)))
                            .padding([4, 8])
                            .style(c.primary_button())
                            .on_press(Msg::PublishPreset(index)),
                        container(
                            text(t(
                                "立即发布该条的 Topic / 内容 / QoS / Retain",
                                "Publish this row's topic, payload, QoS and retain now"
                            ))
                            .size(fs(14.0))
                            .color(c.text_primary),
                        )
                        .padding([4, 7])
                        .style(c.inset()),
                        tooltip::Position::Top,
                    )
                    .delay(Duration::from_millis(300)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            ]
            .spacing(5);
            if v5 {
                card_body = card_body.push(
                    row![
                        text(t("用户属性", "User props"))
                            .size(fs(14.0))
                            .color(c.text_faint),
                        text_input("k=v;k2=v2", &preset.props)
                            .size(fs(14.0))
                            .padding([5, 7])
                            .width(Length::Fill)
                            .style(c.input_style())
                            .on_input(move |v| Msg::PresetText(index, PresetTextField::Props, v)),
                        text(t("过期 (s)", "Expiry (s)"))
                            .size(fs(14.0))
                            .color(c.text_faint),
                        text_input("0", &preset.expiry)
                            .size(fs(14.0))
                            .padding([4, 6])
                            .width(70)
                            .style(c.input_style())
                            .on_input(move |v| Msg::PresetText(index, PresetTextField::Expiry, v)),
                        self.hint(c, t("仅 MQTT 5", "MQTT 5 only")),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                );
            }
            let card = container(card_body).padding(10).style(c.inset());
            list = list.push(card);
        }
        if self.rt.form.presets.is_empty() {
            list = list.push(self.hint(
                c,
                t(
                    "尚无预设，点击右上角新增",
                    "No presets yet — use Add preset",
                ),
            ));
        }

        scrollable(
            column![
                row![
                    self.section(c, &t("预设列表", "Preset list")),
                    Space::new().width(Length::Fill),
                    button(text(t("新增预设", "Add preset")).size(fs(14.0)))
                        .padding([5, 10])
                        .style(c.primary_button())
                        .on_press(Msg::AddPreset),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                list,
                self.hint(
                    c,
                    t(
                        "预设按列表顺序显示在发布框；行首四个箭头可逐位移动或直接置顶/置底",
                        "Presets appear in list order in the publish strip; the four row arrows step or jump to either end"
                    )
                ),
            ]
            .spacing(10)
            .padding(0),
        )
        .height(Length::Fill)
        .into()
    }
}

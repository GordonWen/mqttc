//! Subscriptions tab: the subscribe form and the live subscription list.

use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;
use mqttc_core::model::ConnStatus;

use crate::app::{fs, pick, qos_opts, App, El, Field, Flag, Msg, Num};
use crate::style::{ButtonKind, Colors};

impl App {
    pub(crate) fn subs_panel(&self, c: &Colors) -> El<'_> {
        let connected = self.rt.status() == ConnStatus::Connected;
        let active = self.rt.active_sub_topic();
        let subs = self.rt.subscriptions();

        let mut list = column![].spacing(3);
        for (index, sub) in subs.iter().enumerate() {
            let selected = !active.is_empty() && active == sub.topic;
            let label = text(sub.topic.as_str()).size(fs(14.0)).color(if selected {
                c.text_primary
            } else {
                c.text_body
            });
            let pick = button(label)
                .width(Length::Fill)
                .padding([7, 8])
                .style(c.button_kind(if selected {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::ToggleSub(sub.topic.clone()));
            let qos = text(format!("QoS {}", sub.qos))
                .size(fs(14.0))
                .color(c.text_faint);
            let nl = button(text("NL").size(fs(14.0)))
                .padding([2, 6])
                .style(c.button_kind(if sub.no_local {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::FlipSubOption(index, true));
            let rap = button(text("RAP").size(fs(14.0)))
                .padding([2, 6])
                .style(c.button_kind(if sub.retain_as_published {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::FlipSubOption(index, false));
            let del = button(text("×").size(fs(14.0)))
                .padding([4, 8])
                .style(c.danger_button())
                .on_press(Msg::Unsubscribe(index));
            list = list.push(
                row![pick, qos, nl, rap, del]
                    .spacing(6)
                    .align_y(Alignment::Center),
            );
        }
        if subs.is_empty() {
            list = list.push(self.hint(c, t("尚未订阅", "No subscriptions yet")));
        }

        let subscribe = button(text(t("订阅", "Subscribe")).size(fs(14.0)))
            .padding([6, 16])
            .style(c.primary_button())
            .on_press_maybe(connected.then_some(Msg::Subscribe));

        let status_hint = if connected {
            t(
                "点击订阅条目按 Topic 筛选日志",
                "Click a subscription to filter logs by topic",
            )
        } else {
            t("未连接，连接后即可订阅", "Connect first to subscribe")
        };

        container(
            column![
                row![
                    self.section(c, &t("订阅", "Subscriptions")),
                    text(subs.len().to_string())
                        .size(fs(14.0))
                        .color(c.text_faint),
                    Space::new().width(Length::Fill),
                    self.hint(c, status_hint),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text_input("mqttc/mvp/#", &self.rt.form.sub_topic)
                        .size(fs(14.0))
                        .padding([7, 9])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(|v| Msg::Field(Field::SubTopic, v)),
                    pick(c, &qos_opts(), self.rt.form.sub_qos, |v| Msg::Num(
                        Num::SubQos,
                        v
                    )),
                    subscribe,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                row![
                    checkbox(self.rt.form.sub_no_local)
                        .label("No Local")
                        .size(fs(14.0))
                        .text_size(fs(14.0))
                        .style(c.checkbox_style())
                        .on_toggle(|v| Msg::Flag(Flag::SubNoLocal, v)),
                    checkbox(self.rt.form.sub_retain_as_published)
                        .label(t("保留发布标志", "Retain as published"))
                        .size(fs(14.0))
                        .text_size(fs(14.0))
                        .style(c.checkbox_style())
                        .on_toggle(|v| Msg::Flag(Flag::SubRap, v)),
                    self.hint(
                        c,
                        t(
                            "仅 MQTT 5 生效；3.1.1 会忽略。列表中 NL / RAP 可随时切换",
                            "MQTT 5 only (ignored on 3.1.1); toggle NL / RAP on any saved row"
                        ),
                    ),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                scrollable(list).height(Length::Fill),
                self.hint(
                    c,
                    t(
                        "点击条目会筛选日志，× 取消订阅",
                        "Click a row to filter logs; × unsubscribes"
                    )
                ),
            ]
            .spacing(10)
            .height(Length::Fill),
        )
        .padding(12)
        .height(Length::Fill)
        .style(c.inset())
        .into()
    }
}

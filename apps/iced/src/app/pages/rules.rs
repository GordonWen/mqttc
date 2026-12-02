//! Auto-reply rules tab: rule list plus the per-rule editor.

use std::time::Duration;

use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input, tooltip, Space,
};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;

use super::reorder_controls;
use crate::app::{echo_opts, format_opts, fs, pick, qos_opts, App, El, Msg, Num, RuleTextField};
use crate::style::Colors;

impl App {
    pub(crate) fn page_rules(&self, c: &Colors) -> El<'_> {
        let mut list = column![].spacing(8);
        let hits = self.rt.active_rule_hits();
        let total = self.rt.form.rules.len();
        // Publish properties exist only on 5.0; hide the whole line on 3.1.1.
        let v5 = self.rt.form.protocol == 1;
        for (index, rule) in self.rt.form.rules.iter().enumerate() {
            let hit_count = hits.get(index).copied().unwrap_or(0);
            let mut card_body = column![
                row![
                    checkbox(rule.enabled)
                        .label(t("启用", "Enabled"))
                        .size(fs(15.0))
                        .text_size(fs(14.0))
                        .style(c.checkbox_style())
                        .on_toggle(move |v| Msg::RuleEnabled(index, v)),
                    text(t("匹配 Topic", "Match topic"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    text_input("mqttc/in/#", &rule.match_topic)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::RuleText(index, RuleTextField::MatchTopic, v)),
                    text(t("间隔 s", "Every s"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    text_input("0", &rule.min_interval_secs)
                        .size(fs(14.0))
                        .padding([4, 6])
                        .width(56)
                        .style(c.input_style())
                        .on_input(move |v| Msg::RuleInterval(index, v)),
                    text(t(
                        &format!("命中 {hit_count}"),
                        &format!("{hit_count} hits"),
                    ))
                    .size(fs(14.0))
                    .color(c.text_faint),
                    reorder_controls(
                        c,
                        index,
                        total,
                        Msg::MoveRuleTo(index, 0),
                        Msg::MoveRule(index, -1),
                        Msg::MoveRule(index, 1),
                        Msg::MoveRuleTo(index, total.saturating_sub(1)),
                    ),
                    button(text("×").size(fs(14.0)))
                        .padding([3, 7])
                        .style(c.danger_button())
                        .on_press(Msg::DelRule(index)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                row![
                    text(t("包含文本", "Contains"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    text_input("", &rule.payload_contains)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::RuleText(index, RuleTextField::Contains, v)),
                    text(t("回复 Topic", "Reply topic"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    text_input("", &rule.reply_topic)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::RuleText(index, RuleTextField::ReplyTopic, v)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                row![
                    text(t("回复内容", "Reply payload"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    text_input("", &rule.reply_payload)
                        .size(fs(14.0))
                        .padding([5, 7])
                        .width(Length::Fill)
                        .style(c.input_style())
                        .on_input(move |v| Msg::RuleText(index, RuleTextField::ReplyPayload, v)),
                    pick(c, &qos_opts(), rule.qos, move |v| Msg::RuleNum(index, v)),
                    checkbox(rule.retain)
                        .label("Retain")
                        .size(fs(15.0))
                        .text_size(fs(14.0))
                        .style(c.checkbox_style())
                        .on_toggle(move |v| Msg::RuleRetain(index, v)),
                    pick(c, &format_opts(), rule.format, move |v| Msg::RuleFormat(
                        index, v
                    )),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(6);
            if v5 {
                card_body = card_body.push(
                    row![
                        text(t("用户属性", "User props"))
                            .size(fs(14.0))
                            .color(c.text_faint),
                        text_input("k=v;k2=v2", &rule.props)
                            .size(fs(14.0))
                            .padding([5, 7])
                            .width(Length::Fill)
                            .style(c.input_style())
                            .on_input(move |v| Msg::RuleText(index, RuleTextField::Props, v)),
                        text(t("过期 (s)", "Expiry (s)"))
                            .size(fs(14.0))
                            .color(c.text_faint),
                        text_input("0", &rule.expiry)
                            .size(fs(14.0))
                            .padding([4, 6])
                            .width(70)
                            .style(c.input_style())
                            .on_input(move |v| Msg::RuleText(index, RuleTextField::Expiry, v)),
                        tooltip(
                            checkbox(rule.reply_to_response_topic)
                                .label(t("跟随响应 Topic", "Follow response topic"))
                                .size(fs(15.0))
                                .text_size(fs(14.0))
                                .style(c.checkbox_style())
                                .on_toggle(move |v| Msg::RuleResponseTopic(index, v)),
                            container(
                                text(t(
                                    "请求带 Response Topic 时回复到该 Topic，并原样回传 Correlation Data；否则用上面的回复 Topic",
                                    "Reply to the request's Response Topic and echo its Correlation Data when present; otherwise use the reply topic above"
                                ))
                                .size(fs(14.0))
                                .color(c.text_primary),
                            )
                            .padding([4, 7])
                            .style(c.inset()),
                            tooltip::Position::Top,
                        )
                        .delay(Duration::from_millis(300)),
                        self.hint(c, t("仅 MQTT 5", "MQTT 5 only")),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            let card = container(card_body).padding(10).style(c.inset());
            list = list.push(card);
        }
        if self.rt.form.rules.is_empty() {
            list = list.push(self.hint(
                c,
                t("尚无规则，点击右上角新增", "No rules yet — use Add rule"),
            ));
        }

        scrollable(
            column![
                row![
                    self.section(c, &t("自动回复", "Auto reply")),
                    Space::new().width(Length::Fill),
                    text(t("自身回投", "Own echo")).size(fs(14.0)).color(c.text_faint),
                    pick(c, &echo_opts(), self.rt.form.auto_reply_echo, |v| {
                        Msg::Num(Num::Echo, v)
                    }),
                    button(text(t("重置计数", "Reset hits")).size(fs(14.0)))
                        .padding([5, 9])
                        .style(c.ghost_button())
                        .on_press(Msg::ResetRuleStats),
                    button(text(t("新增规则", "Add rule")).size(fs(14.0)))
                        .padding([5, 10])
                        .style(c.primary_button())
                        .on_press(Msg::AddRule),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                list,
                self.hint(
                    c,
                    t(
                        "按顺序匹配，首条可回复的规则生效；间隔秒数内同一规则不会重复回复，四个箭头可逐位移动或置顶/置底",
                        "Rules run in order; a rule inside its interval is skipped so later rules can answer. The four arrows step or jump to either end",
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

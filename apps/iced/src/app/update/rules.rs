//! Auto-reply rule messages.

use iced::Task;

use crate::app::{App, Msg, RuleTextField};

impl App {
    pub(super) fn rules_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::AddRule => {
                self.rt.form.add_rule();
                self.rt.apply_form();
                self.rt.persist();
            }
            Msg::DelRule(index) => {
                self.rt.form.remove_rule(index);
                self.rt.apply_form();
                self.rt.persist();
            }
            Msg::MoveRule(index, delta) => {
                self.rt.move_rule(index, delta);
            }
            Msg::MoveRuleTo(index, target) => {
                self.rt.move_rule_to(index, target);
            }
            Msg::ResetRuleStats => self.rt.reset_rule_stats(),
            Msg::RuleInterval(index, value) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.min_interval_secs = value;
                }
                self.rt.apply_form();
            }
            Msg::RuleEnabled(index, on) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.enabled = on;
                }
                self.rt.apply_form();
            }
            Msg::RuleRetain(index, on) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.retain = on;
                }
                self.rt.apply_form();
            }
            Msg::RuleResponseTopic(index, on) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.reply_to_response_topic = on;
                }
                self.rt.apply_form();
            }
            Msg::RuleNum(index, value) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.qos = value;
                }
                self.rt.apply_form();
            }
            Msg::RuleFormat(index, value) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    rule.format = value;
                }
                self.rt.apply_form();
            }
            Msg::RuleText(index, field, value) => {
                if let Some(rule) = self.rt.form.rules.get_mut(index) {
                    match field {
                        RuleTextField::MatchTopic => rule.match_topic = value,
                        RuleTextField::Contains => rule.payload_contains = value,
                        RuleTextField::ReplyTopic => rule.reply_topic = value,
                        RuleTextField::ReplyPayload => rule.reply_payload = value,
                        RuleTextField::Props => rule.props = value,
                        RuleTextField::Expiry => rule.expiry = value,
                    }
                }
                self.rt.apply_form();
            }
            _ => {}
        }
        Task::none()
    }
}

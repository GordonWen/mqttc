//! Session tab strip and the body that hosts the log, publish, subscription,
//! rules and preset panels.

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;
use mqttc_core::model::ConnStatus;

use crate::app::{fs, App, El, Msg, SessionTab};
use crate::style::{rgb, ButtonKind, Colors};

impl App {
    pub(super) fn page_session(&self, c: &Colors) -> El<'_> {
        let Some(conn) = self.rt.active() else {
            return container(self.hint(
                c,
                t(
                    "还没有连接，请先新建",
                    "No connection yet — create one first",
                ),
            ))
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        };
        let status = self.rt.status();
        let connected = status == ConnStatus::Connected;
        let connecting = status == ConnStatus::Connecting;
        let retry_note: El<'_> = match self.rt.reconnect_state() {
            Some((attempt, left)) => text(t(
                &format!("重连 {attempt}/8 · {}s 后", left.as_secs().max(1)),
                &format!("Retry {attempt}/8 · in {}s", left.as_secs().max(1)),
            ))
            .size(fs(14.0))
            .color(c.text_muted)
            .into(),
            None => Space::new().width(0).into(),
        };

        let header = container(
            row![
                text(conn.name.as_str())
                    .size(fs(18.0))
                    .color(c.text_title)
                    .width(Length::Fill)
                    .wrapping(Wrapping::WordOrGlyph),
                text("●").size(fs(14.0)).color(rgb(status.rgb())),
                text(status.text()).size(fs(14.0)).color(c.text_muted),
                text(format!("{}:{}", conn.host, conn.port))
                    .size(fs(14.0))
                    .color(c.text_faint),
                retry_note,
                button(text(t("编辑", "Edit")).size(fs(14.0)))
                    .padding([6, 12])
                    .style(c.ghost_button())
                    .on_press(Msg::Page(0)),
                if connected || connecting {
                    button(text(t("断开", "Disconnect")).size(fs(14.0)))
                        .padding([6, 12])
                        .style(c.danger_outline_button())
                        .on_press(Msg::Disconnect)
                } else {
                    button(text(t("连接", "Connect")).size(fs(14.0)))
                        .padding([6, 12])
                        .style(c.primary_button())
                        .on_press(Msg::Connect)
                },
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([2, 2]);

        let (recv_count, send_count) = self.rt.active_counts();
        // Counters and reset share the tab buttons' frame and type size so the
        // whole strip reads as one control row; only the value colour differs.
        let recv_chip = container(
            text(t(
                &format!("收 · {recv_count}"),
                &format!("In · {recv_count}"),
            ))
            .size(fs(14.0))
            .color(c.recv_topic),
        )
        .padding([6, 12])
        .style(c.chip());
        let send_chip = container(
            text(t(
                &format!("发 · {send_count}"),
                &format!("Out · {send_count}"),
            ))
            .size(fs(14.0))
            .color(c.send_topic),
        )
        .padding([6, 12])
        .style(c.chip());
        let tabs = row![
            self.tab_button(c, SessionTab::Logs, t("日志", "Logs"), None),
            self.tab_button(
                c,
                SessionTab::Subs,
                t("订阅", "Subscriptions"),
                Some(self.rt.subscriptions().len())
            ),
            self.tab_button(
                c,
                SessionTab::Rules,
                t("自动回复", "Auto reply"),
                Some(self.rt.form.rules.len())
            ),
            self.tab_button(
                c,
                SessionTab::Presets,
                t("预设发布", "Publish presets"),
                Some(self.rt.form.presets.len())
            ),
            Space::new().width(Length::Fill),
            recv_chip,
            send_chip,
            button(text(t("计数清零", "Reset counts")).size(fs(14.0)))
                .padding([6, 12])
                .style(c.ghost_button())
                .on_press(Msg::ResetCounts),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let body: El<'_> = match self.session_tab {
            SessionTab::Logs => {
                if self.detail_seq.is_some() {
                    self.log_detail(c)
                } else {
                    column![self.logs_card(c), self.publish_card(c)]
                        .spacing(6)
                        .height(Length::Fill)
                        .into()
                }
            }
            SessionTab::Subs => self.subs_panel(c),
            SessionTab::Rules => self.page_rules(c),
            SessionTab::Presets => self.page_presets(c),
        };

        container(column![header, tabs, body].spacing(8).height(Length::Fill))
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn tab_button(
        &self,
        c: &Colors,
        tab: SessionTab,
        label: String,
        count: Option<usize>,
    ) -> El<'_> {
        let caption = match count {
            Some(n) if n > 0 => format!("{label} · {n}"),
            _ => label,
        };
        button(text(caption).size(fs(14.0)))
            .padding([6, 12])
            .style(c.button_kind(if self.session_tab == tab {
                ButtonKind::Selected
            } else {
                ButtonKind::Ghost
            }))
            .on_press(Msg::SessionTab(tab))
            .into()
    }

}

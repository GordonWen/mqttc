//! Log card, log bubbles and the row detail panel.

use std::time::Instant;

use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, text, text_input, Space,
};
use iced::{Alignment, Length, Padding};

use mqttc_core::i18n::t;
use mqttc_core::model::{AckState, LogRecord, PayloadFormat};
use mqttc_core::payload;

use crate::app::{
    font_scale, format_opts, fs, kind_opts, l, mono_font, pick, App, CopyFlash, El, LogViewport,
    Msg, LOG_BUBBLE_MAX, LOG_SCROLL_ID,
};
use crate::log_list;
use crate::max_width;
use crate::metrics::human_bytes;
use crate::style::{ButtonKind, Colors};

use super::compact_button;

impl App {
    pub(super) fn logs_card(&self, c: &Colors) -> El<'_> {
        let prefs = &self.rt.prefs;
        let paused = self.rt.logs_paused();
        let pause_label: El<'_> = if paused {
            text(t(
                &format!("已暂停 · 丢弃 {} 条", self.rt.paused_dropped()),
                &format!("Paused · {} dropped", self.rt.paused_dropped()),
            ))
            .size(fs(14.0))
            .color(c.danger)
            .into()
        } else {
            Space::new().width(0).into()
        };
        let copy_note = self.copy_note(c);
        // Active subscription-row filter: click the chip to clear it.
        let sub_filter = self.rt.active_sub_topic();
        let filter_chip: El<'_> = if sub_filter.is_empty() {
            Space::new().width(0).into()
        } else {
            button(
                text(t(
                    &format!("筛选：{sub_filter}  ×"),
                    &format!("Filter: {sub_filter}  ×"),
                ))
                .size(fs(14.0)),
            )
            .padding(4)
            .style(c.button_kind(ButtonKind::Selected))
            .on_press(Msg::ClearSubFilter)
            .into()
        };

        let toolbar = column![
            row![
                text_input(
                    l(
                        "搜索 Topic / Payload  (Ctrl+F)",
                        "Search topic / payload  (Ctrl+F)"
                    ),
                    &prefs.log_filter
                )
                .id(iced::widget::Id::new("log-search"))
                .size(fs(14.0))
                .padding(4)
                .width(Length::Fill)
                .style(c.input_style())
                .on_input(Msg::LogFilter),
                pick(c, &kind_opts(), prefs.log_kind_filter, Msg::LogKind),
                pick(c, &format_opts(), prefs.log_format, Msg::LogFormat),
                checkbox(prefs.auto_scroll)
                    .label(t("自动滚动", "Auto-scroll"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle(Msg::AutoScroll),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            row![
                filter_chip,
                pause_label,
                Space::new().width(Length::Fill),
                copy_note,
                compact_button(
                    t("复制最新记录", "Copy latest record"),
                    c.ghost_button(),
                    Some(Msg::CopyRow),
                ),
                compact_button(
                    if paused {
                        t("继续", "Resume")
                    } else {
                        t("暂停", "Pause")
                    },
                    c.button_kind(if paused {
                        ButtonKind::Selected
                    } else {
                        ButtonKind::Ghost
                    }),
                    Some(Msg::TogglePause),
                ),
                compact_button(t("保存", "Save"), c.ghost_button(), Some(Msg::SaveLogs)),
                compact_button(
                    t("存筛选", "Save view"),
                    c.ghost_button(),
                    Some(Msg::SaveVisibleLogs),
                ),
                compact_button(t("清空", "Clear"), c.ghost_button(), Some(Msg::ClearLogs)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        ]
        .spacing(4);

        let logs = self.rt.visible_logs();
        // Frozen: render the snapshot taken when auto-scroll went off, so the
        // ring buffer filling up cannot drag the view along. Every row of the
        // snapshot stays scrollable; only the rows near the viewport are built.
        let hidden_after = if let Some(frozen) = &self.log_freeze {
            let last = frozen.last().map_or(0, |log| log.seq);
            logs.iter().filter(|log| log.seq > last).count()
        } else {
            0
        };
        let rows: Vec<&LogRecord> = if let Some(frozen) = &self.log_freeze {
            frozen.iter().collect()
        } else {
            logs
        };
        let first_seq = rows.first().map(|log| log.seq);
        let last_seq = rows.last().map(|log| log.seq);
        let heights: Vec<f32> = {
            let mut cache = self.log_heights.borrow_mut();
            cache.prepare(
                prefs.log_format,
                font_scale(),
                self.log_viewport_w,
                first_seq,
                last_seq,
            );
            rows.iter().map(|log| cache.height(log.seq)).collect()
        };
        let plan = log_list::plan_window(
            &heights,
            self.log_scroll_y.unwrap_or(0.0),
            self.log_viewport_h,
            log_list::LOG_OVERSCAN,
            4.0,
        );

        let mut list: log_list::VirtualColumn<'_, Msg, iced::Theme, iced::Renderer> =
            log_list::VirtualColumn::new();
        if rows.is_empty() {
            list = list.push(
                u64::MAX,
                container(self.hint(c, t("还没有日志", "No logs yet")))
                    .padding(4)
                    .center_x(Length::Fill),
            );
        } else {
            if plan.top_space > 0.0 {
                list = list.push(u64::MAX, Space::new().height(plan.top_space));
            }
            for log in rows
                .iter()
                .copied()
                .skip(plan.start)
                .take(plan.end.saturating_sub(plan.start))
            {
                let cell = container(self.log_bubble(c, log))
                    .width(Length::Fill)
                    .padding(Padding {
                        bottom: log_list::LOG_ROW_GAP,
                        ..Padding::ZERO
                    });
                list = list.push(
                    log.seq,
                    log_list::measured(cell, self.log_heights.clone(), log.seq),
                );
            }
            if plan.bottom_space > 0.0 {
                list = list.push(u64::MAX - 1, Space::new().height(plan.bottom_space));
            }
        }

        // The scrollable reserves its scrollbar lane once the bar is visible,
        // so the bar never covers SEND bubbles sitting on their row's right
        // edge; the toolbar and list keep their 4 px inset from the card.
        let toolbar = container(toolbar).width(Length::Fill).padding(4);
        let list = container(list).width(Length::Fill).padding(4);
        let mut card = column![toolbar].spacing(4).height(Length::Fill);
        if hidden_after > 0 {
            card = card.push(
                container(
                    row![
                        self.hint(
                            c,
                            t(
                                &format!(
                                    "下方还有 {hidden_after} 条新日志（仅保留最近 {} 条，更早的自动丢弃）",
                                    self.rt.config.log_limit
                                ),
                                &format!(
                                    "{hidden_after} newer entries below (only the latest {} are kept; older ones are dropped)",
                                    self.rt.config.log_limit
                                ),
                            ),
                        ),
                        compact_button(
                            t("回到最新", "Jump to latest"),
                            c.ghost_button(),
                            Some(Msg::AutoScroll(true)),
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding {
                    left: 4.0,
                    right: 4.0,
                    ..Padding::ZERO
                }),
            );
        }
        card = card.push(
            scrollable(list)
                .id(iced::widget::Id::new(LOG_SCROLL_ID))
                .spacing(4)
                .height(Length::Fill)
                .anchor_bottom()
                .auto_scroll(prefs.auto_scroll && !paused)
                .on_scroll(|viewport| {
                    let bounds = viewport.bounds();
                    Msg::LogScrolled(LogViewport {
                        offset_y: viewport.absolute_offset().y,
                        height: bounds.height,
                        width: bounds.width,
                    })
                }),
        );
        container(card)
            .padding(4)
            .height(Length::FillPortion(3))
            .style(c.inset())
            .into()
    }

    /// Inline preview with a per-row cache; JSON parsing and hex encoding are
    /// far too expensive to repeat for 200 bubbles on every 100 ms tick.
    fn preview_body(&self, log: &LogRecord, fmt: PayloadFormat) -> (String, bool) {
        let fmt_index = fmt.to_index();
        if let Some((cached_fmt, body)) = self.preview_cache.borrow().get(&log.seq) {
            if *cached_fmt == fmt_index {
                let truncated =
                    log.is_payload_kind() && log.payload.len() > payload::preview_limit(fmt);
                return (body.clone(), truncated);
            }
        }
        let (body, truncated) = if log.is_payload_kind() {
            payload::preview_payload(&log.payload, fmt, payload::preview_limit(fmt))
        } else {
            (String::from_utf8_lossy(&log.payload).into_owned(), false)
        };
        // Untrusted broker text must not reach the shaper verbatim, otherwise
        // RTL content plus a paragraph separator aborts cosmic-text.
        let body = payload::sanitize_display_text(&body).into_owned();
        let mut cache = self.preview_cache.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear();
        }
        cache.insert(log.seq, (fmt_index, body.clone()));
        (body, truncated)
    }

    fn log_bubble(&self, c: &Colors, log: &LogRecord) -> El<'_> {
        let c = *c;
        let fmt = PayloadFormat::from_index(self.rt.prefs.log_format);
        let (bg, topic_color, body_color, right) = match log.kind.as_str() {
            "RECV" => (c.recv_bg, c.recv_topic, c.text_body, false),
            "SEND" => (c.send_bg, c.send_topic, c.text_body, true),
            "ERR" => (c.inset_bg, c.danger, c.text_body, false),
            _ => (c.inset_bg, c.text_body, c.text_body, false),
        };
        let (body, truncated) = self.preview_body(log, fmt);
        let topic_line = if log.topic.is_empty() {
            format!("{} · {}", log.time, log.kind)
        } else {
            format!(
                "{} · {} · {}",
                log.time,
                log.kind,
                payload::sanitize_display_text(&log.topic)
            )
        };
        let bytes = human_bytes(log.payload.len());
        let detail_label = t("详情", "Detail");
        let seq = log.seq;

        let flags = log.flags();
        let props = log.props_text();
        let mut meta = flags;
        if !props.is_empty() {
            if !meta.is_empty() {
                meta.push_str(" · ");
            }
            meta.push_str(&props);
        }
        if truncated {
            if !meta.is_empty() {
                meta.push_str(" · ");
            }
            meta.push_str(&t("预览已截断", "preview truncated"));
        }
        let meta_line =
            (!meta.is_empty()).then(|| payload::sanitize_display_text(&meta).into_owned());

        // The bubble follows its content: `max_width` reads the width the row
        // offers during layout and caps the line at `LOG_BUBBLE_MAX` of it.
        // Short messages stay narrow instead of stretching into a wide block.
        // Right-click copies just the topic; the payload body below copies the
        // message itself. Left-click behaviour and wheel scrolling stay as-is.
        let topic_text = text(topic_line)
            .size(fs(14.0))
            .color(topic_color)
            .wrapping(Wrapping::WordOrGlyph);
        let topic_el: El<'_> = if log.topic.is_empty() {
            topic_text.into()
        } else {
            mouse_area(topic_text)
                .on_right_press(Msg::CopyTopic(seq))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        };
        let mut header = row![topic_el].spacing(4).align_y(Alignment::Center);
        header = header
            .push(Space::new().width(10.0))
            .push(text(bytes).size(fs(12.0)).color(c.text_faint))
            .push(compact_button(
                detail_label,
                c.ghost_button(),
                Some(Msg::OpenLog(seq)),
            ));
        if log
            .ack
            .as_ref()
            .is_some_and(|ack| ack.state == AckState::PendingAck)
        {
            header = header.push(compact_button(
                t("确认", "Ack"),
                c.primary_button(),
                Some(Msg::Ack(seq)),
            ));
        }
        let mut content = column![header].spacing(4);
        if let Some(meta) = meta_line {
            content = content.push(text(meta).size(fs(12.0)).color(c.text_faint));
        }
        content = content.push(
            mouse_area(
                text(body)
                    .size(fs(14.0))
                    .font(mono_font())
                    .color(body_color)
                    .wrapping(Wrapping::WordOrGlyph),
            )
            .on_right_press(Msg::CopyBody(seq))
            .interaction(iced::mouse::Interaction::Pointer),
        );
        let bubble = max_width::max_width(
            container(content).padding(4).style(c.bubble(bg)),
            LOG_BUBBLE_MAX,
            180.0,
        );

        let mut row_children: Vec<El> = Vec::new();
        if right {
            row_children.push(Space::new().width(Length::Fill).into());
            row_children.push(bubble.into());
        } else {
            row_children.push(bubble.into());
            row_children.push(Space::new().width(Length::Fill).into());
        }
        row(row_children).width(Length::Fill).into()
    }

    /// Transient confirmation after a copy action; empty when none is pending.
    fn copy_note(&self, c: &Colors) -> El<'static> {
        match self.copy_flash {
            Some((kind, until)) if Instant::now() < until => {
                let label = match kind {
                    CopyFlash::Topic => t("已复制 Topic", "Topic copied"),
                    CopyFlash::Payload => t("已复制 Payload", "Payload copied"),
                    CopyFlash::Message => t("已复制整条", "Message copied"),
                };
                text(label).size(fs(14.0)).color(c.accent).into()
            }
            _ => Space::new().width(0).into(),
        }
    }

    fn detail_back(&self, c: &Colors) -> El<'static> {
        compact_button(
            t("← 返回日志", "← Back to logs"),
            c.ghost_button(),
            Some(Msg::CloseLog),
        )
    }

    /// Full-ish payload view. Huge payloads are capped here too; `Save` exports
    /// the complete bytes, so the cap only affects on-screen text shaping.
    pub(super) fn log_detail(&self, c: &Colors) -> El<'_> {
        let seq = self.detail_seq.unwrap_or(0);
        let Some(log) = self.row_by_seq(seq) else {
            return container(
                column![
                    self.detail_back(c),
                    self.hint(
                        c,
                        t("该条日志已滚出缓冲区", "This entry is no longer buffered").to_string()
                    ),
                ]
                .spacing(4),
            )
            .padding(4)
            .height(Length::Fill)
            .style(c.inset())
            .into();
        };

        let fmt = PayloadFormat::from_index(self.detail_format);
        let (body, cut) = if log.is_payload_kind() {
            payload::preview_payload(&log.payload, fmt, payload::LOG_DETAIL_BYTES)
        } else {
            (String::from_utf8_lossy(&log.payload).into_owned(), false)
        };
        let body = payload::sanitize_display_text(&body).into_owned();
        let topic = payload::sanitize_display_text(&log.topic).into_owned();
        let mut header = row![
            self.detail_back(c),
            text(format!("{} · {}", log.time, log.kind))
                .size(fs(12.0))
                .color(c.text_faint),
            Space::new().width(Length::Fill),
            text(human_bytes(log.payload.len()))
                .size(fs(12.0))
                .color(c.text_faint),
            text(t("格式", "Format")).size(fs(12.0)).color(c.text_faint),
            pick(c, &format_opts(), self.detail_format, Msg::DetailFormat),
            compact_button(
                t("复制Topic", "Copy topic"),
                c.ghost_button(),
                Some(Msg::CopyTopic(log.seq)),
            ),
            compact_button(
                t("复制Payload", "Copy payload"),
                c.ghost_button(),
                Some(Msg::CopyLog(log.seq, self.detail_format)),
            ),
            compact_button(
                t("复制整条Msg", "Copy message"),
                c.ghost_button(),
                Some(Msg::CopyDetailRow),
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        if log
            .ack
            .as_ref()
            .is_some_and(|ack| ack.state == AckState::PendingAck)
        {
            header = header.push(compact_button(
                t("确认", "Ack"),
                c.primary_button(),
                Some(Msg::Ack(log.seq)),
            ));
        }

        let flags = log.flags();
        let props = log.props_text();
        let meta_line: El<'_> = if flags.is_empty() && props.is_empty() {
            Space::new().width(0).into()
        } else {
            let mut meta = flags;
            if !props.is_empty() {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(&props);
            }
            text(payload::sanitize_display_text(&meta).into_owned())
                .size(fs(12.0))
                .color(c.text_faint)
                .into()
        };
        let meta_row = row![
            meta_line,
            Space::new().width(Length::Fill),
            self.copy_note(c)
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let topic_line = text(topic)
            .size(fs(14.0))
            .color(c.text_body)
            .width(Length::Fill)
            .wrapping(Wrapping::WordOrGlyph);

        let mut panel = column![
            header,
            topic_line,
            meta_row,
            // Scrollable defaults to `Shrink`, which would pin the scrollbar to
            // the text's right edge instead of the panel's when the payload
            // renders narrow (e.g. pretty-printed JSON).
            scrollable(
                container(
                    text(body)
                        .size(fs(14.0))
                        .font(mono_font())
                        .color(c.text_body)
                        .wrapping(Wrapping::WordOrGlyph),
                )
                .padding(4)
            )
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .spacing(4)
        .height(Length::Fill);
        if cut {
            panel = panel.push(
                self.hint(
                    c,
                    t(
                        "内容较大，仅显示前 16 KB；完整内容可用“保存”导出",
                        "Large payload: showing the first 16 KB; use Save to export the full log",
                    )
                    .to_string(),
                ),
            );
        }
        container(panel)
            .padding(4)
            .height(Length::Fill)
            .style(c.inset())
            .into()
    }
}

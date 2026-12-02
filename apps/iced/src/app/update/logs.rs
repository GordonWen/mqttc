//! Log list interactions, clipboard copies and log export.

use std::time::Instant;

use iced::Task;

use mqttc_core::i18n::t;
use mqttc_core::model::{LogRecord, PayloadFormat};
use mqttc_core::runtime::LogExport;

use crate::app::{App, CopyFlash, Msg, COPY_FLASH, LOG_RENDER_ROWS, LOG_SCROLL_ID};

impl App {
    pub(super) fn logs_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::CopyLog(seq, fmt) => {
                let fmt = PayloadFormat::from_index(fmt);
                if let Some(text) = self
                    .row_by_seq(seq)
                    .map(|log| self.log_body_text_fmt(log, fmt))
                {
                    self.copy_flash = Some((CopyFlash::Payload, Instant::now() + COPY_FLASH));
                    return iced::clipboard::write(text);
                }
            }
            Msg::CopyTopic(seq) => {
                if let Some(log) = self.row_by_seq(seq) {
                    let topic = mqttc_core::payload::sanitize_display_text(&log.topic).into_owned();
                    if !topic.is_empty() {
                        self.copy_flash = Some((CopyFlash::Topic, Instant::now() + COPY_FLASH));
                        return iced::clipboard::write(topic);
                    }
                }
            }
            Msg::CopyBody(seq) => {
                if let Some(text) = self.row_by_seq(seq).map(|log| self.log_body_text(log)) {
                    self.copy_flash = Some((CopyFlash::Payload, Instant::now() + COPY_FLASH));
                    return iced::clipboard::write(text);
                }
            }
            Msg::CopyRow => {
                if let Some(text) = self.current_row_text() {
                    return iced::clipboard::write(text);
                }
            }
            Msg::CopyDetailRow => {
                let text = self.detail_seq.and_then(|seq| {
                    let log = self.row_by_seq(seq)?;
                    Some(self.row_text_fmt(log, PayloadFormat::from_index(self.detail_format)))
                });
                if let Some(text) = text {
                    self.copy_flash = Some((CopyFlash::Message, Instant::now() + COPY_FLASH));
                    return iced::clipboard::write(text);
                }
            }
            Msg::FocusSearch => {
                self.page = 1;
                self.session_tab = crate::app::SessionTab::Logs;
                self.detail_seq = None;
                return iced::widget::operation::focus(iced::widget::Id::new("log-search"));
            }
            Msg::SaveLogs => return self.start_log_export(false),
            Msg::SaveVisibleLogs => return self.start_log_export(true),
            Msg::LogsSaved(conn_id, result) => match result {
                Ok(path) => self.rt.note_known(
                    &conn_id,
                    "SYS",
                    t(
                        &format!("日志已保存到 {}", path.display()),
                        &format!("Logs saved to {}", path.display()),
                    )
                    .into_bytes(),
                ),
                Err(err) => self.rt.note_known(&conn_id, "ERR", err.into_bytes()),
            },
            Msg::TogglePause => {
                self.rt.toggle_logs_pause();
            }
            Msg::LogLimit(value) => {
                if value > 0 {
                    self.rt.set_log_limit(value as usize);
                    self.preview_cache.borrow_mut().clear();
                }
            }
            Msg::Ack(seq) => {
                self.rt.manual_ack(seq);
            }
            Msg::OpenLog(seq) => {
                self.detail_seq = Some(seq);
                self.detail_format = self.rt.prefs.log_format;
            }
            Msg::CloseLog => self.detail_seq = None,
            Msg::DetailFormat(value) => self.detail_format = value,
            Msg::ShowOlderLogs => {
                if let Some(rows) = self.log_freeze.as_mut() {
                    if let Some(first) = rows.first().map(|log| log.seq) {
                        let mut older: Vec<LogRecord> = self
                            .rt
                            .visible_logs()
                            .iter()
                            .filter(|log| log.seq < first)
                            .map(|log| (*log).clone())
                            .collect();
                        let drop_count = older.len().saturating_sub(LOG_RENDER_ROWS);
                        older.drain(..drop_count);
                        if !older.is_empty() {
                            older.append(rows);
                            *rows = older;
                        }
                    }
                } else {
                    self.log_window = self.log_window.saturating_add(LOG_RENDER_ROWS);
                }
            }
            Msg::ClearLogs => {
                self.detail_seq = None;
                self.log_window = LOG_RENDER_ROWS;
                self.log_freeze = None;
                self.preview_cache.borrow_mut().clear();
                self.rt.clear_logs();
            }
            Msg::LogFilter(value) => {
                self.rt.set_log_filter(value);
                self.reset_log_window();
            }
            Msg::LogKind(value) => {
                self.rt.set_log_kind_filter(value);
                self.reset_log_window();
            }
            Msg::LogFormat(value) => {
                self.rt.set_log_format(value);
                self.preview_cache.borrow_mut().clear();
            }
            Msg::AutoScroll(on) => {
                if on {
                    self.log_freeze = None;
                    self.log_scroll_y = Some(0.0);
                    self.rt.set_auto_scroll(true);
                    self.rt.maybe_persist();
                    return iced::widget::operation::scroll_to(
                        iced::widget::Id::new(LOG_SCROLL_ID),
                        iced::widget::operation::AbsoluteOffset {
                            x: None,
                            y: Some(0.0),
                        },
                    );
                }
                if self.log_freeze.is_none() {
                    self.freeze_logs(true);
                }
                self.rt.set_auto_scroll(false);
            }
            Msg::LogScrolled(y) => {
                let previous = self.log_scroll_y.replace(y);
                // The list is anchored to its end, so offset 0 is the newest
                // row and a growing offset means the user moved up by wheel or
                // scrollbar. Freeze the page they are reading and stop following.
                if self.rt.prefs.auto_scroll && previous.is_some_and(|previous| y > previous + 4.0)
                {
                    if self.log_freeze.is_none() {
                        self.freeze_logs(true);
                    }
                    self.rt.set_auto_scroll(false);
                }
            }
            Msg::ResetCounts => self.rt.reset_active_counts(),
            _ => {}
        }
        Task::none()
    }

    /// Snapshot on the UI thread, write the file on the executor: an export can
    /// hold the full log budget and must not block input.
    fn start_log_export(&mut self, only_visible: bool) -> Task<Msg> {
        match self.rt.export_snapshot(only_visible) {
            Ok(export) => {
                let LogExport {
                    conn_id,
                    logs,
                    format,
                    name,
                } = export;
                Task::perform(
                    async move {
                        mqttc_core::export::save_logs_to_file_named(&logs, format, &name)
                    },
                    move |result| Msg::LogsSaved(conn_id.clone(), result),
                )
            }
            Err(err) => {
                self.rt.push_log_active("ERR", "", err.into_bytes());
                Task::none()
            }
        }
    }
}

//! Message handling for [`App`], split by area.
//!
//! [`App::update`] is only the routing table; each child module below owns the
//! arms of one area. They are descendants of `crate::app`, so they reach the
//! UI state fields directly and `app.rs` stays free of page logic.

mod conn;
mod editor;
mod logs;
mod rules;
mod settings;
mod window;

use std::time::Instant;

use iced::Task;

use crate::app::{App, Msg, LOG_RENDER_ROWS};

impl App {
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        let task = match msg {
            Msg::Tick => self.on_tick(),
            msg @ (Msg::Select(_)
            | Msg::New
            | Msg::Delete(_)
            | Msg::ConfirmDelete
            | Msg::CancelDelete
            | Msg::Page(_)
            | Msg::SessionTab(_)
            | Msg::Connect
            | Msg::Disconnect
            | Msg::Subscribe
            | Msg::Unsubscribe(_)
            | Msg::FlipSubOption(..)
            | Msg::ToggleSub(_)
            | Msg::ClearSubFilter) => self.conn_msg(msg),
            msg @ (Msg::Publish
            | Msg::PublishShortcut
            | Msg::PublishPreset(_)
            | Msg::TogglePresetPalette
            | Msg::PresetMoveTop(_)
            | Msg::PresetMoveUp(_)
            | Msg::PresetMoveDown(_)
            | Msg::PresetMoveBottom(_)
            | Msg::Format
            | Msg::Timed
            | Msg::GenId
            | Msg::DroppedFile(_)
            | Msg::AddPreset
            | Msg::DelPreset(_)
            | Msg::PresetRetain(..)
            | Msg::PresetNum(..)
            | Msg::PresetFormat(..)
            | Msg::PresetText(..)
            | Msg::Field(..)
            | Msg::Num(..)
            | Msg::Flag(..)
            | Msg::PubEdit(_)) => self.editor_msg(msg),
            msg @ (Msg::SaveLogs
            | Msg::SaveVisibleLogs
            | Msg::LogsSaved(..)
            | Msg::TogglePause
            | Msg::LogLimit(_)
            | Msg::Ack(_)
            | Msg::OpenLog(_)
            | Msg::CloseLog
            | Msg::DetailFormat(_)
            | Msg::ShowOlderLogs
            | Msg::ClearLogs
            | Msg::CopyLog(..)
            | Msg::CopyTopic(_)
            | Msg::CopyBody(_)
            | Msg::CopyRow
            | Msg::CopyDetailRow
            | Msg::FocusSearch
            | Msg::LogFilter(_)
            | Msg::LogKind(_)
            | Msg::LogFormat(_)
            | Msg::AutoScroll(_)
            | Msg::LogScrolled(_)
            | Msg::ResetCounts) => self.logs_msg(msg),
            msg @ (Msg::Skin(_)
            | Msg::CustomColor(..)
            | Msg::ResetCustomColor(_)
            | Msg::CustomBase(_)
            | Msg::RefillCustom
            | Msg::ToggleMoreColors
            | Msg::SwatchPanel(_)
            | Msg::PickSwatch(_)
            | Msg::Language(_)
            | Msg::FontScale(_)) => self.settings_msg(msg),
            msg @ (Msg::AddRule
            | Msg::DelRule(_)
            | Msg::MoveRule(..)
            | Msg::MoveRuleTo(..)
            | Msg::RuleEnabled(..)
            | Msg::RuleRetain(..)
            | Msg::RuleResponseTopic(..)
            | Msg::RuleNum(..)
            | Msg::RuleFormat(..)
            | Msg::RuleText(..)
            | Msg::RuleInterval(..)
            | Msg::ResetRuleStats) => self.rules_msg(msg),
            msg @ (Msg::DragWindow
            | Msg::ToggleAlwaysOnTop
            | Msg::MinimizeWindow
            | Msg::ToggleMaximize
            | Msg::Maximized(_)
            | Msg::CloseWindow
            | Msg::ResizeWindow(_)
            | Msg::WindowReady
            | Msg::Noop
            | Msg::ToggleSidebar
            | Msg::OpenRepo) => self.window_msg(msg),
        };
        self.rt.maybe_persist();
        task
    }

    fn on_tick(&mut self) -> Task<Msg> {
        let summary = self.rt.poll();
        if let Some(page) = summary.page_request {
            self.page = page;
            self.reload_form();
        }

        if let Some(at) = self.dirty_at {
            if Instant::now() >= at {
                self.dirty_at = None;
                self.rt.apply_form();
                self.rt.persist();
            }
        }
        self.rt.maybe_persist();

        if let Some((_, until)) = self.copy_flash {
            if Instant::now() >= until {
                self.copy_flash = None;
            }
        }

        if self.rt.prefs.skin_choice == 0 && self.rt.refresh_system_skin() {
            // Palette changed; nothing else to do until the next frame.
        }

        // A session that starts with auto-scroll off keeps its first page: pin
        // a copy as soon as the page is full so eviction cannot slide it.
        if !self.rt.prefs.auto_scroll
            && self.log_freeze.is_none()
            && self.rt.visible_logs().len() >= LOG_RENDER_ROWS
        {
            self.freeze_logs(false);
        }

        let Some(bench) = self.bench.as_mut() else {
            return Task::none();
        };

        if !bench.announced {
            bench.announced = true;
            if bench.options.auto_connect() {
                self.rt.apply_form();
                self.rt.connect();
            }
            println!(
                "BENCH scenario={} connect={} timed={}",
                bench.options.scenario.as_deref().unwrap_or("s1"),
                bench.options.auto_connect(),
                bench.options.wants_timed()
            );
        }

        if bench.options.wants_timed() && !bench.timed_started {
            let connected = self
                .rt
                .active_id()
                .map(|id| self.rt.is_connected(&id))
                .unwrap_or(false);
            if connected {
                self.rt.toggle_timed();
                bench.timed_started = true;
            }
        }

        if !bench.finished {
            if let Some(quit_at) = bench.quit_at {
                if Instant::now() >= quit_at {
                    bench.finished = true;
                    let logs = self.rt.visible_logs();
                    let recv = logs.iter().filter(|log| log.kind == "RECV").count();
                    let send = logs.iter().filter(|log| log.kind == "SEND").count();
                    println!(
                        "BENCH_SUMMARY logs={} recv={} send={} status={:?}",
                        logs.len(),
                        recv,
                        send,
                        self.rt.status()
                    );
                    println!("BENCH_QUIT {:.2}", self.started.elapsed().as_secs_f64());
                    return iced::exit();
                }
            }
        }
        Task::none()
    }
}

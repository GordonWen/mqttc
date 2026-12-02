//! Connection lifecycle, connection list and session navigation.

use iced::Task;

use crate::app::{App, Msg, SessionTab};

impl App {
    pub(super) fn conn_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Select(id) => {
                // Clicking the already-active row still opens its session:
                // the sidebar is now the only entry point.
                let changed = self.rt.select_connection(&id);
                if changed || self.rt.active_id().as_deref() == Some(id.as_str()) {
                    self.page = 1;
                    self.session_tab = SessionTab::Logs;
                    self.detail_seq = None;
                    self.reset_log_window();
                    self.presets_open = false;
                    self.preview_cache.borrow_mut().clear();
                    if changed {
                        self.reload_form();
                    }
                }
            }
            Msg::New => {
                self.rt.new_connection();
                self.page = 0;
                self.detail_seq = None;
                self.presets_open = false;
                self.preview_cache.borrow_mut().clear();
                self.rt.persist();
                self.reload_form();
            }
            Msg::Delete(id) => {
                self.pending_delete = Some(id);
            }
            Msg::ConfirmDelete => {
                if let Some(id) = self.pending_delete.take() {
                    self.rt.delete_connection(&id);
                    self.page = 0;
                    self.detail_seq = None;
                    self.presets_open = false;
                    self.preview_cache.borrow_mut().clear();
                    self.rt.persist();
                    self.reload_form();
                }
            }
            Msg::CancelDelete => self.pending_delete = None,
            Msg::Page(p) => {
                if p == 1 {
                    self.reload_form();
                    self.rt.persist();
                }
                self.page = p;
            }
            Msg::SessionTab(tab) => {
                self.session_tab = tab;
                self.detail_seq = None;
            }
            Msg::Connect => {
                self.rt.apply_form();
                if self.rt.connect() {
                    self.page = 1;
                    self.session_tab = SessionTab::Logs;
                    self.detail_seq = None;
                }
            }
            Msg::Disconnect => self.rt.disconnect(),
            Msg::Subscribe => {
                self.rt.apply_form();
                self.rt.subscribe();
            }
            Msg::Unsubscribe(index) => self.rt.unsubscribe(index),
            Msg::FlipSubOption(index, no_local) => {
                self.rt.flip_sub_option(index, no_local);
            }
            Msg::ToggleSub(topic) => self.rt.toggle_sub_filter(&topic),
            Msg::ClearSubFilter => self.rt.clear_sub_filter(),
            _ => {}
        }
        Task::none()
    }
}

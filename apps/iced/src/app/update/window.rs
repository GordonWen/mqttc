//! Window chrome, sidebar toggle and platform links.

#[cfg(windows)]
use crate::win32;
use iced::{Size, Task};

use crate::app::{window_task, App, Msg, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, SIDEBAR_WIDTH};

impl App {
    pub(super) fn window_msg(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::DragWindow => return window_task(iced::window::drag),
            Msg::ToggleAlwaysOnTop => {
                let on = !self.rt.prefs.always_on_top;
                self.rt.set_always_on_top(on);
                return window_task(move |id| {
                    iced::window::set_level::<Msg>(
                        id,
                        if on {
                            iced::window::Level::AlwaysOnTop
                        } else {
                            iced::window::Level::Normal
                        },
                    )
                });
            }
            Msg::MinimizeWindow => return window_task(|id| iced::window::minimize(id, true)),
            Msg::ToggleMaximize => {
                #[cfg(windows)]
                {
                    if self.maximized {
                        self.maximized = false;
                        let rect = self.restore_rect.take();
                        if let Some(rect) = rect {
                            return window_task(move |id| {
                                iced::window::run(id, move |window| {
                                    win32::restore(window, rect);
                                    Msg::Maximized(None)
                                })
                            });
                        }
                        return Task::none();
                    }
                    self.maximized = true;
                    return window_task(|id| {
                        iced::window::run(id, |window| Msg::Maximized(win32::maximize(window)))
                    });
                }
                #[cfg(not(windows))]
                {
                    self.maximized = !self.maximized;
                    return window_task(iced::window::toggle_maximize);
                }
            }
            Msg::Maximized(rect) => self.restore_rect = rect,
            Msg::CloseWindow => return window_task(iced::window::close),
            Msg::WindowReady | Msg::Noop => {}
            Msg::OpenRepo => open_url("https://github.com/GordonWen/mqttc"),
            Msg::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                let show = self.sidebar_visible;
                // Maximized windows cannot shrink; the page takes the space.
                if !self.maximized {
                    return window_task(move |id| {
                        iced::window::is_maximized(id).then(move |maximized| {
                            if maximized {
                                return Task::none();
                            }
                            let min = if show {
                                MIN_WINDOW_WIDTH
                            } else {
                                MIN_WINDOW_WIDTH - SIDEBAR_WIDTH
                            };
                            iced::window::size(id).then(move |size: Size| {
                                let width = if show {
                                    size.width + SIDEBAR_WIDTH
                                } else {
                                    size.width - SIDEBAR_WIDTH
                                }
                                .max(min);
                                // Window effects never produce a message, so
                                // they cannot be chained with `.then` — the
                                // `set_min_size` step would silently never
                                // run. Batch both instead; the resize and the
                                // new minimum are then applied back to back,
                                // which keeps dragging continuous afterwards.
                                Task::batch([
                                    iced::window::resize::<Msg>(id, Size::new(width, size.height)),
                                    iced::window::set_min_size::<Msg>(
                                        id,
                                        Some(Size::new(min, MIN_WINDOW_HEIGHT)),
                                    ),
                                ])
                            })
                        })
                    });
                }
            }
            Msg::ResizeWindow(direction) => {
                return window_task(move |id| iced::window::drag_resize(id, direction));
            }
            _ => {}
        }
        Task::none()
    }
}

/// Opens a link in the platform browser. Only compile-time constants are
/// passed in, never user or broker supplied text.
fn open_url(url: &'static str) {
    #[cfg(windows)]
    win32::open_url(url);
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

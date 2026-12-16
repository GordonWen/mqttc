//! Window chrome: the root view, title bar, resize grips, sidebar and page
//! dispatch.

use std::time::Duration;

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, text, tooltip, Space, Stack,
};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;

use crate::app::{fs, set_font_scale, App, El, Msg, SIDEBAR_WIDTH};
use crate::icons::{Icon, IconCanvas};
use crate::style::{rgb, ButtonKind, Colors};

use super::compact_button;

impl App {
    pub fn view(&self) -> El<'_> {
        if self.first_frame_ms.get().is_none() {
            let ms = self.started.elapsed().as_secs_f64() * 1000.0;
            self.first_frame_ms.set(Some(ms));
            #[cfg(debug_assertions)]
            println!("FIRST_FRAME_MS {ms:.1}");
        }
        let c = Colors::from_palette(self.rt.palette());
        set_font_scale(self.rt.prefs.font_scale);
        let divider = container(Space::new().width(1).height(Length::Fill)).style(c.divider());
        let content: El<'_> = if self.sidebar_visible {
            row![self.sidebar(&c), divider, self.main_area(&c)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            row![self.main_area(&c)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        let page: El<'_> = column![
            self.title_bar(&c),
            container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(c.card()),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        let base: El<'_> = Stack::with_children([page, self.resize_grips()])
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        let Some(pending) = self.pending_delete.as_deref() else {
            return base;
        };
        let name = self
            .rt
            .config
            .connections
            .iter()
            .find(|conn| conn.id == pending)
            .map(|conn| conn.name.clone())
            .unwrap_or_default();
        let dialog = container(
            column![
                container(text(t("删除连接？", "Delete connection?")).size(fs(18.0)).color(c.text_primary))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                text(t(
                    &format!("“{name}”及其订阅、规则和预设将从 mqttc.json 中移除。"),
                    &format!("“{name}” and its subscriptions, rules and presets will be removed from mqttc.json."),
                ))
                .size(fs(14.0))
                .color(c.text_body)
                .wrapping(Wrapping::WordOrGlyph),
                container(
                    row![
                        compact_button(t("取消", "Cancel"), c.ghost_button(), Some(Msg::CancelDelete)),
                        compact_button(
                            t("删除", "Delete"),
                            c.danger_outline_button(),
                            Some(Msg::ConfirmDelete),
                        ),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            ]
            .spacing(4),
        )
        .padding(4)
        .width(380)
        .style(c.card());
        // A stack only stops event propagation at a widget that captures it, so
        // the scrim must own the mouse: outside clicks cancel, and a guard on
        // the dialog itself keeps its own padding/scroll from reaching the page.
        let scrim = mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(c.scrim()),
        )
        .on_press(Msg::CancelDelete)
        .on_right_press(Msg::Noop)
        .on_scroll(|_| Msg::Noop);
        let dialog_layer = container(
            mouse_area(dialog)
                .on_press(Msg::Noop)
                .on_right_press(Msg::Noop),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);
        Stack::with_children([base, scrim.into(), dialog_layer.into()])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Custom title strip: brand on the left (doubles as the drag handle),
    /// window buttons on the right. Replaces the OS caption bar.
    fn title_bar(&self, c: &Colors) -> El<'_> {
        /// One caption cell: identical box and hover for every title-strip
        /// button, so the whole set reads as native chrome. Glyph and cell
        /// height follow the title font size.
        fn control<'a>(c: &Colors, icon: Icon, color: iced::Color, msg: Msg) -> El<'a> {
            // 0.8× the earlier glyph box; IconCanvas scales radius and stroke
            // from the widget size, so the line weight shrinks with it.
            button(
                container(IconCanvas::new(icon, color).widget(fs(17.6)))
                    .width(Length::Fixed(fs(30.0)))
                    .height(Length::Fixed(fs(23.0)))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            // Vertical padding is zero so the strip stays two-thirds as tall;
            // horizontal padding matches the shared 4px rhythm.
            .padding([0, 4])
            .style(c.caption_button())
            .on_press(msg)
            .into()
        }

        let brand = mouse_area(
            Space::new()
                .width(Length::Fill)
                .height(Length::Fixed(fs(23.0))),
        )
        .on_press(Msg::DragWindow)
        .on_double_click(Msg::ToggleMaximize);
        let toggle = tooltip(
            control(c, Icon::Panel, c.text_muted, Msg::ToggleSidebar),
            container(
                text(t(
                    if self.sidebar_visible {
                        "隐藏侧栏"
                    } else {
                        "显示侧栏"
                    },
                    if self.sidebar_visible {
                        "Hide sidebar"
                    } else {
                        "Show sidebar"
                    },
                ))
                .size(fs(14.0))
                .color(c.text_primary),
            )
            .padding(4)
            .style(c.inset()),
            tooltip::Position::Bottom,
        )
        .delay(Duration::from_millis(300));
        let pinned = self.rt.prefs.always_on_top;
        let pin = tooltip(
            control(
                c,
                if pinned { Icon::PinDown } else { Icon::Pin },
                if pinned { c.accent } else { c.text_muted },
                Msg::ToggleAlwaysOnTop,
            ),
            container(
                text(t(
                    if pinned {
                        "取消置顶"
                    } else {
                        "窗口置顶"
                    },
                    if pinned {
                        "Stop staying on top"
                    } else {
                        "Always on top"
                    },
                ))
                .size(fs(14.0))
                .color(c.text_primary),
            )
            .padding(4)
            .style(c.inset()),
            tooltip::Position::Bottom,
        )
        .delay(Duration::from_millis(300));
        let controls = row![
            pin,
            control(c, Icon::Minus, c.text_muted, Msg::MinimizeWindow),
            control(
                c,
                if self.maximized {
                    Icon::Restore
                } else {
                    Icon::Square
                },
                c.text_muted,
                Msg::ToggleMaximize,
            ),
            control(c, Icon::Close, c.text_muted, Msg::CloseWindow),
        ];
        container(
            row![toggle, brand, controls]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(4)
        .width(Length::Fill)
        .into()
    }

    /// Thin invisible grips along every edge and corner, since a frameless
    /// window has no OS resize border.
    fn resize_grips(&self) -> El<'_> {
        use iced::mouse::Interaction;
        use iced::window::Direction;
        fn grip<'a>(
            direction: Direction,
            width: Length,
            height: Length,
            cursor: Interaction,
        ) -> El<'a> {
            mouse_area(Space::new().width(width).height(height))
                .interaction(cursor)
                .on_press(Msg::ResizeWindow(direction))
                .into()
        }
        let corner =
            |direction, cursor| grip(direction, Length::Fixed(5.0), Length::Fixed(5.0), cursor);
        let edge_h = Length::Fixed(5.0);
        let edge_v = Length::Fixed(5.0);
        let top = row![
            corner(Direction::NorthWest, Interaction::ResizingDiagonallyDown),
            grip(
                Direction::North,
                Length::Fill,
                edge_h,
                Interaction::ResizingVertically
            ),
            corner(Direction::NorthEast, Interaction::ResizingDiagonallyUp),
        ]
        .height(edge_h);
        let middle = row![
            grip(
                Direction::West,
                edge_v,
                Length::Fill,
                Interaction::ResizingHorizontally
            ),
            Space::new().width(Length::Fill).height(Length::Fill),
            grip(
                Direction::East,
                edge_v,
                Length::Fill,
                Interaction::ResizingHorizontally
            ),
        ]
        .height(Length::Fill);
        let bottom = row![
            corner(Direction::SouthWest, Interaction::ResizingDiagonallyUp),
            grip(
                Direction::South,
                Length::Fill,
                edge_h,
                Interaction::ResizingVertically
            ),
            corner(Direction::SouthEast, Interaction::ResizingDiagonallyDown),
        ]
        .height(edge_h);
        column![top, middle, bottom]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn sidebar(&self, c: &Colors) -> El<'_> {
        let mut list = column![].spacing(4);
        let active = self.rt.active_id();
        for conn in &self.rt.config.connections {
            let status = self.rt.status_of(&conn.id);
            let is_active = active.as_deref() == Some(conn.id.as_str());
            let dot = text("●").size(fs(14.0)).color(rgb(status.rgb()));
            let name = text(conn.name.as_str()).size(fs(14.0)).color(if is_active {
                c.text_primary
            } else {
                c.text_body
            });
            let label = row![dot, name]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            let pick = button(label)
                .width(Length::Fill)
                .padding(4)
                .style(c.button_kind(if is_active {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::Select(conn.id.clone()));
            let del = button(text("×").size(fs(14.0)))
                .padding(4)
                .style(c.danger_button())
                .on_press(Msg::Delete(conn.id.clone()));
            list = list.push(row![pick, del].spacing(4));
        }

        let nav = [
            (2, t("设置", "Settings"), Icon::Gear),
            (5, t("关于", "About"), Icon::Info),
        ];
        let mut links = column![].spacing(4);
        // New connection heads the same block as the page links, so the three
        // actions line up on one baseline grid at the bottom of the sidebar.
        links = links.push(
            button(
                row![
                    IconCanvas::new(Icon::Plus, c.text_muted).widget(fs(15.0)),
                    text(t("新建连接", "New connection"))
                        .size(fs(14.0))
                        .color(c.text_body),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(4)
            .style(c.ghost_button())
            .on_press(Msg::New),
        );
        for (page, label, icon) in nav {
            let selected = self.page == page;
            let tint = if selected {
                c.text_primary
            } else {
                c.text_muted
            };
            links = links.push(
                button(
                    row![
                        IconCanvas::new(icon, tint).widget(fs(15.0)),
                        text(label).size(fs(14.0)).color(if selected {
                            c.text_primary
                        } else {
                            c.text_body
                        }),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(4)
                .style(c.button_kind(if selected {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::Page(page)),
            );
        }

        container(
            column![
                scrollable(list).spacing(4).height(Length::Fill),
                Space::new().height(6),
                links,
            ]
            .spacing(4)
            .padding(4)
            .height(Length::Fill),
        )
        .width(SIDEBAR_WIDTH)
        .height(Length::Fill)
        .into()
    }

    fn main_area(&self, c: &Colors) -> El<'_> {
        let body: El<'_> = match self.page {
            0 => self.page_editor(c),
            1 => self.page_session(c),
            2 => self.page_settings(c),
            _ => self.page_about(c),
        };
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

//! Window chrome: the root view, title bar, resize grips, sidebar and page
//! dispatch.

use std::time::Duration;

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, text, tooltip, Space, Stack,
};
use iced::{Alignment, Length};
use iced_widget::image::Image;

use mqttc_core::i18n::t;

use crate::app::{fs, set_font_scale, App, El, Msg, SIDEBAR_WIDTH};
use crate::icons::{Icon, IconCanvas};
use crate::style::{rgb, ButtonKind, Colors};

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
        let divider =
            container(Space::new().width(1).height(Length::Fill)).style(c.divider());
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
                text(t("删除连接？", "Delete connection?")).size(fs(18.0)).color(c.text_title),
                text(t(
                    &format!("“{name}”及其订阅、规则和预设将从 mqttc.json 中移除。"),
                    &format!("“{name}” and its subscriptions, rules and presets will be removed from mqttc.json."),
                ))
                .size(fs(14.0))
                .color(c.text_body)
                .wrapping(Wrapping::WordOrGlyph),
                row![
                    button(text(t("取消", "Cancel")).size(fs(14.0)))
                        .padding([6, 14])
                        .style(c.ghost_button())
                        .on_press(Msg::CancelDelete),
                    button(text(t("删除", "Delete")).size(fs(14.0)))
                        .padding([6, 14])
                        .style(c.danger_outline_button())
                        .on_press(Msg::ConfirmDelete),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
        .padding(18)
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
        /// One caption cell: identical box for every glyph, so the three
        /// controls read as a set (VSCode/Qoder style) instead of tracking the
        /// glyph's own width.
        fn control<'a, S>(icon: Icon, color: iced::Color, style: S, msg: Msg) -> El<'a>
        where
            S: Fn(&iced::Theme, button::Status) -> button::Style + 'static,
        {
            button(
                container(IconCanvas::new(icon, color).widget(15.0))
                    .width(Length::Fixed(46.0))
                    .height(Length::Fixed(34.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .padding(0)
            .style(style)
            .on_press(msg)
            .into()
        }

        let mark: El<'_> = match &self.icon {
            Some(handle) => Image::new(handle.clone())
                .width(18)
                .height(18)
                .content_fit(iced::ContentFit::Contain)
                .into(),
            None => Space::new().width(0).into(),
        };

        let brand = mouse_area(
            row![
                mark,
                text("Mqtt Debug Client").size(fs(14.0)).color(c.text_title),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .on_press(Msg::DragWindow)
        .on_double_click(Msg::ToggleMaximize);
        let toggle = tooltip(
            button(
                container(IconCanvas::new(Icon::Panel, c.text_muted).widget(16.0))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(26.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .padding(0)
            .style(c.button_kind(ButtonKind::Ghost))
            .on_press(Msg::ToggleSidebar),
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
            .padding([5, 8])
            .style(c.inset()),
            tooltip::Position::Bottom,
        )
        .delay(Duration::from_millis(300));
        let pinned = self.rt.prefs.always_on_top;
        let pin = tooltip(
            control(
                if pinned { Icon::PinDown } else { Icon::Pin },
                if pinned { c.accent } else { c.text_muted },
                c.caption_button(),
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
            .padding([5, 8])
            .style(c.inset()),
            tooltip::Position::Bottom,
        )
        .delay(Duration::from_millis(300));
        let controls = row![
            pin,
            Space::new().width(4),
            control(
                Icon::Minus,
                c.text_muted,
                c.caption_button(),
                Msg::MinimizeWindow
            ),
            control(
                Icon::Square,
                c.text_muted,
                c.caption_button(),
                Msg::ToggleMaximize
            ),
            control(
                Icon::Close,
                c.text_muted,
                c.caption_button(),
                Msg::CloseWindow
            ),
        ];
        container(
            row![toggle, brand, controls]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 10.0,
        })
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
        let mut list = column![].spacing(3);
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
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            let pick = button(label)
                .width(Length::Fill)
                .padding([6, 8])
                .style(c.button_kind(if is_active {
                    ButtonKind::Selected
                } else {
                    ButtonKind::Ghost
                }))
                .on_press(Msg::Select(conn.id.clone()));
            let del = button(text("×").size(fs(14.0)))
                .padding([3, 5])
                .style(c.danger_button())
                .on_press(Msg::Delete(conn.id.clone()));
            list = list.push(row![pick, del].spacing(2));
        }

        let nav = [
            (2, t("设置", "Settings"), Icon::Gear),
            (5, t("关于", "About"), Icon::Info),
        ];
        let mut links = column![].spacing(2);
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
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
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
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([5, 8])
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
                scrollable(list).height(Length::Fill),
                Space::new().height(6),
                links,
            ]
            .spacing(5)
            .padding(8)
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

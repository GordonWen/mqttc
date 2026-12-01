//! About page: version, license and repository links.

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;

use crate::app::{fs, App, El, Msg};
use crate::style::Colors;

impl App {
    pub(crate) fn page_about(&self, c: &Colors) -> El<'_> {
        let link = button(text("github.com/GordonWen/mqttc").size(fs(12.0)))
            .padding([2, 4])
            .style(c.link_button())
            .on_press(Msg::OpenRepo);

        container(
            column![
                text("MQTT Debug Client").size(fs(22.0)).color(c.text_title),
                text(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .size(fs(12.0))
                    .color(c.text_faint),
                Space::new().height(8),
                text(t(
                    "轻量级跨平台 MQTT 调试客户端，支持 Windows、Linux 和 macOS。",
                    "A lightweight, cross-platform MQTT debug client for Windows, Linux and macOS."
                ))
                .size(fs(13.0))
                .color(c.text_body)
                .width(Length::Fill)
                .wrapping(Wrapping::WordOrGlyph),
                text(t(
                    "支持 MQTT 3.1.1 / 5.0、TLS、订阅与发布、遗嘱消息、自动回复、定时发布，以及日志筛选和导出。",
                    "MQTT 3.1.1 / 5.0, TLS, subscribe and publish, last will, auto reply, timed publish, plus log filtering and export."
                ))
                .size(fs(12.0))
                .color(c.text_muted)
                .width(Length::Fill)
                .wrapping(Wrapping::WordOrGlyph),
                text(t(
                    "设计以轻量、易用为主：单个可执行文件，无需安装，配置和日志都保存在 exe 同目录。",
                    "Designed to stay light and simple: one executable, no installer, with config and logs stored next to it."
                ))
                .size(fs(12.0))
                .color(c.text_muted)
                .width(Length::Fill)
                .wrapping(Wrapping::WordOrGlyph),
                Space::new().height(8),
                row![
                    text("GitHub").size(fs(12.0)).color(c.text_faint),
                    link,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                self.hint(
                    c,
                    t(
                        "遇到问题或有建议，欢迎到 GitHub Issues 反馈。",
                        "Found an issue or have an idea? Open a GitHub Issue."
                    )
                    .to_string(),
                ),
                Space::new().height(4),
                self.hint(c, "License: MIT".to_string()),
            ]
            .spacing(8)
            .padding(8),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

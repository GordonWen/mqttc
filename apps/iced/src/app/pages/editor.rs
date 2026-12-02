//! Connection editor page: profile fields, TLS and will settings.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input,
};
use iced::{Alignment, Length};

use mqttc_core::i18n::t;

use crate::app::{fs, pick, proto_opts, qos_opts, App, El, Field, Flag, Msg, Num, Opt};
use crate::style::Colors;

impl App {
    fn input(&self, c: &Colors, field: Field, placeholder: &'static str) -> El<'_> {
        // A connected session owns these values; a disabled text input is the
        // only way to keep protocol switches from invalidating its labels.
        let mut widget = text_input(placeholder, field.get(&self.rt.form))
            .size(fs(14.0))
            .padding([7, 9])
            .width(Length::Fill)
            .style(c.input_style());
        if !self.settings_locked() {
            widget = widget.on_input(move |v| Msg::Field(field, v));
        }
        widget.into()
    }

    fn pick_setting<'a, F>(
        &self,
        c: &Colors,
        options: &[Opt],
        current: i32,
        locked: bool,
        on: F,
    ) -> El<'a>
    where
        F: Fn(i32) -> Msg + 'a,
    {
        if !locked {
            return pick(c, options, current, on);
        }
        let c = *c;
        let label = options
            .iter()
            .find(|o| o.value == current)
            .map(|o| o.label.clone())
            .unwrap_or_default();
        container(text(label).size(fs(14.0)).color(c.text_faint))
            .padding([6, 8])
            .style(c.disabled_field())
            .into()
    }

    fn labelled<'a>(&'a self, c: &Colors, label: &str, input: El<'a>) -> El<'a> {
        column![
            text(label.to_string()).size(fs(14.0)).color(c.text_faint),
            input
        ]
        .spacing(3)
        .into()
    }

    pub(super) fn page_editor(&self, c: &Colors) -> El<'_> {
        let f = &self.rt.form;
        let locked = self.settings_locked();
        let connected = locked;

        let general = column![
            row![
                self.labelled(
                    c,
                    &t("名称", "Name"),
                    self.input(c, Field::Name, "Local bench")
                ),
                self.labelled(
                    c,
                    &t("协议", "Protocol"),
                    self.pick_setting(c, &proto_opts(), f.protocol, locked, |v| Msg::Num(
                        Num::Protocol,
                        v
                    ))
                ),
            ]
            .spacing(10),
            row![
                self.labelled(
                    c,
                    &t("主机", "Host"),
                    self.input(c, Field::Host, "127.0.0.1")
                ),
                column![
                    text(t("端口", "Port")).size(fs(14.0)).color(c.text_faint),
                    {
                        let mut port = text_input("1883", &f.port)
                            .size(fs(14.0))
                            .padding([7, 9])
                            .width(120)
                            .style(c.input_style());
                        if !locked {
                            port = port.on_input(|v| Msg::Field(Field::Port, v));
                        }
                        port
                    },
                ]
                .spacing(3)
                .width(120),
            ]
            .spacing(10),
            row![
                self.labelled(
                    c,
                    &t("客户端 ID", "Client ID"),
                    self.input(c, Field::ClientId, "auto")
                ),
                {
                    let generate = button(text(t("生成", "Generate")).size(fs(14.0)))
                        .padding([7, 10])
                        .style(c.ghost_button());
                    if locked {
                        generate
                    } else {
                        generate.on_press(Msg::GenId)
                    }
                },
            ]
            .spacing(8)
            .align_y(Alignment::End),
            row![
                self.labelled(
                    c,
                    &t("用户名", "Username"),
                    self.input(c, Field::Username, "")
                ),
                self.labelled(c, &t("密码", "Password"), {
                    let mut password = text_input("", &f.password)
                        .secure(true)
                        .size(fs(14.0))
                        .padding([7, 9])
                        .width(Length::Fill)
                        .style(c.input_style());
                    if !locked {
                        password = password.on_input(|v| Msg::Field(Field::Password, v));
                    }
                    password.into()
                }),
            ]
            .spacing(10),
        ]
        .spacing(10);

        // MQTT 5 exposes CONNECT properties that 3.1.1 has no field for; the
        // form hides them entirely so the same page cannot send ignored options.
        let v5 = f.protocol == 1;
        let clean_label = if v5 {
            t("Clean Start", "Clean start")
        } else {
            t("Clean session", "Clean session")
        };
        let clean_hint = if v5 {
            t(
                "开启时丢弃旧会话；关闭时配合“会话过期”恢复订阅与未确认消息",
                "On discards the old session; off plus session expiry restores subs and pending messages",
            )
        } else {
            t(
                "3.1.1 只有 Clean Session：开启时丢弃旧会话",
                "3.1.1 has only Clean Session: on discards the old session",
            )
        };
        let mut advanced = column![
            self.section(c, &t("高级", "Advanced")),
            row![
                self.labelled(
                    c,
                    &t("Keep Alive (s)", "Keep alive (s)"),
                    self.input(c, Field::KeepAlive, "60")
                ),
                self.labelled(
                    c,
                    &t("连接超时 (s)", "Connect timeout (s)"),
                    self.input(c, Field::Timeout, "10")
                ),
                column![
                    text(clean_label).size(fs(14.0)).color(c.text_faint),
                    checkbox(f.clean_session)
                        .size(fs(15.0))
                        .style(c.checkbox_style())
                        .on_toggle_maybe(
                            (!locked).then_some(|v| Msg::Flag(Flag::CleanSession, v)),
                        ),
                ]
                .spacing(3),
                column![
                    text(t("自动重连", "Auto reconnect"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    checkbox(f.auto_reconnect)
                        .size(fs(15.0))
                        .style(c.checkbox_style())
                        .on_toggle_maybe(
                            (!locked).then_some(|v| Msg::Flag(Flag::AutoReconnect, v)),
                        ),
                ]
                .spacing(3),
            ]
            .spacing(10),
            self.hint(c, clean_hint.to_string()),
        ]
        .spacing(10);
        if v5 {
            advanced = advanced.push(
                row![
                    self.labelled(
                        c,
                        &t("会话过期 (s)", "Session expiry (s)"),
                        self.input(c, Field::SessionExpiry, "0 / empty"),
                    ),
                    self.labelled(
                        c,
                        &t("接收上限", "Receive maximum"),
                        self.input(c, Field::ReceiveMax, "65535"),
                    ),
                    self.labelled(
                        c,
                        &t("最大报文 (B)", "Max packet (B)"),
                        self.input(c, Field::MaxPacket, "1 MiB"),
                    ),
                    self.labelled(
                        c,
                        &t("Topic Alias 上限", "Topic alias max"),
                        self.input(c, Field::TopicAlias, "0"),
                    ),
                ]
                .spacing(10),
            );
            advanced = advanced.push(self.hint(
                c,
                t(
                    "以上为 MQTT 5 CONNECT 属性，留空表示不携带；由 Broker 在 CONNACK 中确认最终值",
                    "MQTT 5 CONNECT properties; empty omits them. Final values arrive in CONNACK",
                )
                .to_string(),
            ));
        }
        advanced = advanced.push(
            row![
                checkbox(f.manual_acks)
                    .label(t("手动确认 RECV", "Manual ack RECV"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle_maybe(
                        (!locked).then_some(|v| Msg::Flag(Flag::ManualAcks, v)),
                    ),
                self.hint(
                    c,
                    t(
                        "QoS 1/2 消息先标记“待手动确认”，点日志行的“确认”后才回复 PUBACK/PUBREC",
                        "QoS 1/2 rows wait as “manual ack pending”; press Ack on the row to send PUBACK/PUBREC",
                    )
                    .to_string(),
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
        let advanced = advanced;

        let tls_note = if !f.ssl {
            t(
                "证书设置仅在启用 SSL 后生效",
                "Certificate settings apply only when SSL is enabled",
            )
        } else if !f.ssl_verify {
            t(
                "已关闭校验：接受任意服务器证书，CA 不生效，存在中间人风险",
                "Verification off: any certificate is accepted and the CA is ignored — MITM risk",
            )
        } else if f.ssl_ca.trim().is_empty() {
            t(
                "使用系统根证书校验服务器证书",
                "Server certificates are verified against the system root store",
            )
        } else {
            t(
                "仅信任所填 CA 证书，不再加载系统根证书",
                "Only the listed CA is trusted; system roots are not loaded",
            )
        };

        let ssl = column![
            self.section(c, &t("SSL / TLS", "SSL / TLS")),
            row![
                checkbox(f.ssl)
                    .label(t("启用 SSL", "Enable SSL"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle_maybe((!locked).then_some(|v| Msg::Flag(Flag::Ssl, v))),
                checkbox(f.ssl_verify)
                    .label(t("校验服务器证书", "Verify certificate"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle_maybe((!locked).then_some(|v| Msg::Flag(Flag::SslVerify, v))),
                checkbox(f.tls_keylog)
                    .label(t("TLS 密钥日志", "TLS key log"))
                    .size(fs(15.0))
                    .text_size(fs(14.0))
                    .style(c.checkbox_style())
                    .on_toggle_maybe((!locked).then_some(|v| Msg::Flag(Flag::TlsKeylog, v))),
                // Keep the current trust behaviour in sight, right next to the
                // checkbox that controls it.
                text(tls_note)
                    .size(fs(14.0))
                    .color(c.text_muted)
                    .width(Length::Fill)
                    .wrapping(Wrapping::WordOrGlyph),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            self.hint(
                c,
                t(
                    "TLS 密钥日志写入 logs/tls-keys.log（SSLKEYLOGFILE 格式），可配合 Wireshark 解密本机流量；文件含会话密钥，请勿外传",
                    "TLS key log writes logs/tls-keys.log (SSLKEYLOGFILE format) for Wireshark; it contains session secrets — do not share it",
                )
                .to_string(),
            ),
            self.labelled(c, &t("CA 证书", "CA certificate"), self.input(c, Field::Ca, "path/to/ca.pem")),
            row![
                self.labelled(c, &t("客户端证书", "Client certificate"), self.input(c, Field::Cert, "path/to/cert.pem")),
                self.labelled(c, &t("客户端私钥", "Client key"), self.input(c, Field::Key, "path/to/key.pem")),
            ]
            .spacing(10),
            self.hint(
                c,
                t(
                    "可把 .pem / .crt / .key 文件拖到窗口自动填入；连接前会检查文件是否存在",
                    "Drop a .pem / .crt / .key file anywhere to fill a slot; paths are checked before connecting",
                )
                .to_string(),
            ),
        ]
        .spacing(10);

        let will = column![
            self.section(c, &t("遗嘱消息", "Last will")),
            row![
                self.labelled(
                    c,
                    &t("Will Topic", "Will topic"),
                    self.input(c, Field::WillTopic, "mqttc/status")
                ),
                self.labelled(
                    c,
                    &t("Will Payload", "Will payload"),
                    self.input(c, Field::WillPayload, "offline")
                ),
                column![
                    text(t("Will QoS", "Will QoS"))
                        .size(fs(14.0))
                        .color(c.text_faint),
                    self.pick_setting(c, &qos_opts(), f.will_qos, locked, |v| Msg::Num(
                        Num::WillQos,
                        v
                    )),
                ]
                .spacing(3)
                .width(100),
            ]
            .spacing(10),
            checkbox(f.will_retain)
                .label(t("Retain", "Retain"))
                .size(fs(15.0))
                .text_size(fs(14.0))
                .style(c.checkbox_style())
                .on_toggle_maybe((!locked).then_some(|v| Msg::Flag(Flag::WillRetain, v))),
        ]
        .spacing(10);

        // Page title, note and actions share one header row, matching the
        // session page; the scrolling form below carries fields only.
        let header = row![
            text(t("连接设置", "Connection settings"))
                .size(fs(18.0))
                .color(c.text_title)
                .width(Length::Fill)
                .wrapping(Wrapping::WordOrGlyph),
            self.hint(
                c,
                if locked {
                    t(
                        "连接中：设置已锁定，断开后可编辑",
                        "Session active: settings are locked; disconnect to edit",
                    )
                } else {
                    t(
                        "修改会保存到 exe 同目录的 mqttc.json",
                        "Changes are saved to mqttc.json next to the exe",
                    )
                }
                .to_string(),
            ),
            button(text(t("会话页", "Session")).size(fs(14.0)))
                .padding([6, 12])
                .style(c.ghost_button())
                .on_press(Msg::Page(1)),
            if connected {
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
        .align_y(Alignment::Center);

        container(
            column![
                header,
                scrollable(column![general, advanced, ssl, will].spacing(12)).height(Length::Fill),
            ]
            .spacing(8),
        )
        .padding(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

}

//! mqttc · Iced shell.
//!
//! All business state lives in `mqttc-core`'s `AppRuntime`; this module maps
//! widget messages onto runtime actions. The sidebar holds connection/settings
//! pages; subscription, auto-reply and preset panels live in the session tabs.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use iced::widget::{pick_list, text, text_editor};
use iced::Task;
use iced_widget::image::Handle;
use mqttc_core::cli::BenchOptions;
use mqttc_core::config::{FONT_SCALE_MAX, FONT_SCALE_MIN};
use mqttc_core::form::{FormState, PresetRow};
use mqttc_core::i18n::{is_en, t};
use mqttc_core::model::{ConnStatus, LogRecord, PayloadFormat, Skin};
use mqttc_core::payload;
use mqttc_core::runtime::AppRuntime;
use mqttc_core::theme::{PaletteField, Rgb};

use crate::log_list::LogHeights;
use crate::metrics::ellipsize;
use crate::style::Colors;
#[cfg(windows)]
use crate::win32;

mod pages;
mod update;

pub(crate) type El<'a> = iced::Element<'a, Msg>;

/// Sidebar width in logical pixels. Collapsing the sidebar shrinks the window
/// by the same amount so the page keeps its width instead of being stretched.
const SIDEBAR_WIDTH: f32 = 180.0;
/// Window minimum, shared with `main.rs` where the window is first created; the
/// hidden-sidebar minimum drops by the sidebar width so the window really can
/// get narrower.
pub(crate) const MIN_WINDOW_WIDTH: f32 = 760.0;
pub(crate) const MIN_WINDOW_HEIGHT: f32 = 480.0;

/// Rows needed in a session that starts with auto-scroll off before the first
/// page is pinned as a snapshot. Once pinned, the snapshot is scrollable in
/// full; only the rows in view are built into the widget tree (see
/// [`crate::log_list`]).
const LOG_FREEZE_ROWS: usize = 80;

/// Placeholder log-list viewport used until the scrollable reports its real
/// bounds on the first frame. Generous on purpose so the initial frame never
/// renders fewer rows than the viewport can show.
const LOG_VIEWPORT_FALLBACK_H: f32 = 720.0;
const LOG_VIEWPORT_FALLBACK_W: f32 = 720.0;

/// Geometry reported by the log list's scrollable; drives the virtual window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LogViewport {
    /// Anchor-bottom offset: 0 is the newest row, growing values scroll up.
    pub(crate) offset_y: f32,
    pub(crate) height: f32,
    pub(crate) width: f32,
}

/// Widget id of the log list: scroll events identify a manual review, and
/// "回到最新" snaps this list back to the end.
const LOG_SCROLL_ID: &str = "log-scroll";
/// Widget id of the payload editor's viewport. Wheel lines are translated to
/// this list so its scrollbar mirrors the log list instead of scrolling text
/// inside the editor's own fixed-height field.
const PUB_SCROLL_ID: &str = "pub-scroll";
/// Payload editor text size; wheel translation uses the matching line height.
const PUB_EDITOR_TEXT_SIZE: f32 = 14.0;

/// Widest share of the log list a bubble may reach. Bubbles shrink to their
/// content below this, so short messages stay narrow while long payloads get
/// a line length the whole panel can offer.
const LOG_BUBBLE_MAX: f32 = 0.85;

/// How long the toolbar confirms a right-click copy before clearing it.
const COPY_FLASH: Duration = Duration::from_millis(1600);

// ------------------------------------------------------------- font scale

thread_local! {
    /// Set once per frame from `PrefsState::font_scale`; every text size goes
    /// through [`fs`] so all pages share one scaled type scale.
    static FONT_SCALE: Cell<f32> = const { Cell::new(1.0) };
}

/// Scales a design-time font size (or checkbox box) by the user preference.
pub(crate) fn fs(size: f32) -> f32 {
    FONT_SCALE.with(|scale| size * scale.get())
}

fn set_font_scale(scale: f32) {
    FONT_SCALE.with(|cell| cell.set(scale.clamp(FONT_SCALE_MIN, FONT_SCALE_MAX)));
}

/// Current text-size multiplier, for caches keyed by rendered dimensions.
pub(crate) fn font_scale() -> f32 {
    FONT_SCALE.with(|cell| cell.get())
}

/// Runs a window action against the latest window (the shell only opens one).
fn window_task(action: impl Fn(iced::window::Id) -> Task<Msg> + Send + 'static) -> Task<Msg> {
    iced::window::latest().and_then(action)
}

// ------------------------------------------------------------ vector icons

// ---------------------------------------------------------------- fields

/// Every single-line string in `FormState` that a text input can edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Host,
    Port,
    ClientId,
    Username,
    Password,
    KeepAlive,
    Timeout,
    /// MQTT 5 CONNECT options (3.1.1 hides these inputs).
    SessionExpiry,
    ReceiveMax,
    MaxPacket,
    TopicAlias,
    SubTopic,
    WillTopic,
    WillPayload,
    PubTopic,
    TimedInterval,
    PubProps,
    PubExpiry,
    Ca,
    Cert,
    Key,
}

impl Field {
    fn get(self, f: &FormState) -> &str {
        match self {
            Self::Name => &f.name,
            Self::Host => &f.host,
            Self::Port => &f.port,
            Self::ClientId => &f.client_id,
            Self::Username => &f.username,
            Self::Password => &f.password,
            Self::KeepAlive => &f.keep_alive,
            Self::Timeout => &f.connect_timeout,
            Self::SessionExpiry => &f.session_expiry,
            Self::ReceiveMax => &f.receive_max,
            Self::MaxPacket => &f.max_packet_size,
            Self::TopicAlias => &f.topic_alias_max,
            Self::SubTopic => &f.sub_topic,
            Self::WillTopic => &f.will_topic,
            Self::WillPayload => &f.will_payload,
            Self::PubTopic => &f.pub_topic,
            Self::TimedInterval => &f.timed_interval,
            Self::PubProps => &f.pub_props,
            Self::PubExpiry => &f.pub_expiry,
            Self::Ca => &f.ssl_ca,
            Self::Cert => &f.ssl_cert,
            Self::Key => &f.ssl_key,
        }
    }

    fn set(self, f: &mut FormState, value: String) {
        match self {
            Self::Name => f.name = value,
            Self::Host => f.host = value,
            Self::Port => f.port = value,
            Self::ClientId => f.client_id = value,
            Self::Username => f.username = value,
            Self::Password => f.password = value,
            Self::KeepAlive => f.keep_alive = value,
            Self::Timeout => f.connect_timeout = value,
            Self::SessionExpiry => f.session_expiry = value,
            Self::ReceiveMax => f.receive_max = value,
            Self::MaxPacket => f.max_packet_size = value,
            Self::TopicAlias => f.topic_alias_max = value,
            Self::SubTopic => f.sub_topic = value,
            Self::WillTopic => f.will_topic = value,
            Self::WillPayload => f.will_payload = value,
            Self::PubTopic => f.pub_topic = value,
            Self::TimedInterval => f.timed_interval = value,
            Self::PubProps => f.pub_props = value,
            Self::PubExpiry => f.pub_expiry = value,
            Self::Ca => f.ssl_ca = value,
            Self::Cert => f.ssl_cert = value,
            Self::Key => f.ssl_key = value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Num {
    Protocol,
    SubQos,
    PubQos,
    PubFormat,
    WillQos,
    Echo,
}

impl Num {
    fn set(self, f: &mut FormState, value: i32) {
        match self {
            Self::Protocol => f.protocol = value,
            Self::SubQos => f.sub_qos = value,
            Self::PubQos => f.pub_qos = value,
            Self::PubFormat => f.pub_format = value,
            Self::WillQos => f.will_qos = value,
            Self::Echo => f.auto_reply_echo = value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    CleanSession,
    AutoReconnect,
    Ssl,
    SslVerify,
    /// Write TLS session keys to logs/tls-keys.log.
    TlsKeylog,
    /// Hold inbound QoS 1/2 acks until the row's Ack button.
    ManualAcks,
    WillRetain,
    PubRetain,
    SubNoLocal,
    SubRap,
}

impl Flag {
    fn set(self, f: &mut FormState, value: bool) {
        match self {
            Self::CleanSession => f.clean_session = value,
            Self::AutoReconnect => f.auto_reconnect = value,
            Self::Ssl => f.ssl = value,
            Self::SslVerify => f.ssl_verify = value,
            Self::TlsKeylog => f.tls_keylog = value,
            Self::ManualAcks => f.manual_acks = value,
            Self::WillRetain => f.will_retain = value,
            Self::PubRetain => f.pub_retain = value,
            Self::SubNoLocal => f.sub_no_local = value,
            Self::SubRap => f.sub_retain_as_published = value,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Select(String),
    New,
    /// Asks for confirmation instead of deleting immediately.
    Delete(String),
    ConfirmDelete,
    CancelDelete,
    Page(i32),
    SessionTab(SessionTab),
    Connect,
    Disconnect,
    Subscribe,
    Unsubscribe(usize),
    FlipSubOption(usize, bool),
    ToggleSub(String),
    /// Cancel the subscription-row topic filter from the log toolbar.
    ClearSubFilter,
    Publish,
    /// Ctrl+Enter from anywhere, including the payload editor. The editor also
    /// turns Enter into a newline, so the shortcut restores the pre-edit text.
    PublishShortcut,
    PublishPreset(usize),
    /// Fold the remaining preset buttons open below the publish form.
    TogglePresetPalette,
    /// Reorder one preset row: to the top, one step up, one step down, bottom.
    PresetMoveTop(usize),
    PresetMoveUp(usize),
    PresetMoveDown(usize),
    PresetMoveBottom(usize),
    Format,
    Timed,
    GenId,
    SaveLogs,
    SaveVisibleLogs,
    /// Background log export finished for this connection.
    LogsSaved(String, Result<PathBuf, String>),
    TogglePause,
    LogLimit(i32),
    /// Manual ack for one inbound QoS 1/2 row.
    Ack(u64),
    OpenLog(u64),
    CloseLog,
    /// Detail-page format picker (local to the open row, not persisted).
    DetailFormat(i32),
    ClearLogs,
    /// Render the full payload only when the user actually copies it.
    CopyLog(u64, i32),
    /// Right-click on a bubble's topic line: copy just the topic.
    CopyTopic(u64),
    /// Right-click on a bubble's payload: copy the rendered body.
    CopyBody(u64),
    CopyRow,
    /// Copy the open detail row as one exported log line.
    CopyDetailRow,
    FocusSearch,
    DroppedFile(PathBuf),
    Skin(i32),
    /// Custom palette slot edited: raw text is kept while the user types.
    CustomColor(PaletteField, String),
    ResetCustomColor(PaletteField),
    CustomBase(i32),
    RefillCustom,
    ToggleMoreColors,
    /// Open (or close with `None`) the preset chip panel for one slot.
    SwatchPanel(Option<PaletteField>),
    PickSwatch(Rgb),
    Language(i32),
    /// Global text-size multiplier chosen in Settings → Appearance.
    FontScale(f32),
    /// Continuously append captured logs to daily files under `logs/`.
    LogToFile(bool),
    /// Start moving the undecorated window from the title strip.
    DragWindow,
    /// Pin / unpin the window above other applications.
    ToggleAlwaysOnTop,
    MinimizeWindow,
    ToggleMaximize,
    /// Result of a custom maximize: the pre-maximize rect to restore later.
    #[cfg_attr(not(windows), allow(dead_code))]
    Maximized(Option<[i32; 4]>),
    CloseWindow,
    /// Start a native resize from one of the invisible window edges.
    ResizeWindow(iced::window::Direction),
    /// The window exists and platform chrome (rounded corners) has been applied.
    WindowReady,
    /// Consumed by the delete dialog's input guards; must never reach the page.
    Noop,
    /// Fold the connection list away; the window shrinks by its width.
    ToggleSidebar,
    /// Open the project page in the default browser.
    OpenRepo,
    AddRule,
    DelRule(usize),
    MoveRule(usize, isize),
    MoveRuleTo(usize, usize),
    RuleEnabled(usize, bool),
    RuleRetain(usize, bool),
    RuleResponseTopic(usize, bool),
    RuleNum(usize, i32),
    RuleFormat(usize, i32),
    RuleText(usize, RuleTextField, String),
    RuleInterval(usize, String),
    ResetRuleStats,
    AddPreset,
    DelPreset(usize),
    PresetRetain(usize, bool),
    PresetNum(usize, i32),
    PresetFormat(usize, i32),
    PresetText(usize, PresetTextField, String),
    LogFilter(String),
    LogKind(i32),
    LogFormat(i32),
    AutoScroll(bool),
    /// Viewport geometry reported by the log list. Scrolling away from the end
    /// switches auto-scroll off so the stream stops moving the view.
    LogScrolled(LogViewport),
    ResetCounts,
    Field(Field, String),
    Num(Num, i32),
    Flag(Flag, bool),
    PubEdit(text_editor::Action),
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleTextField {
    MatchTopic,
    Contains,
    ReplyTopic,
    ReplyPayload,
    Props,
    Expiry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetTextField {
    Name,
    Topic,
    Payload,
    Props,
    Expiry,
}

/// Connection-scoped panels shown below the session header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionTab {
    Logs,
    Subs,
    Rules,
    Presets,
}

// ---------------------------------------------------------------- options

/// A pick-list option. Labels are built per frame so switching language
/// re-localizes every dropdown instead of freezing the startup strings.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Opt {
    value: i32,
    label: String,
}

impl fmt::Display for Opt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn opt(value: i32, label: impl Into<String>) -> Opt {
    Opt {
        value,
        label: label.into(),
    }
}

pub(crate) fn qos_opts() -> Vec<Opt> {
    vec![opt(0, "QoS 0"), opt(1, "QoS 1"), opt(2, "QoS 2")]
}

pub(crate) fn format_opts() -> Vec<Opt> {
    PayloadFormat::ALL
        .iter()
        .map(|f| {
            let label = match f {
                PayloadFormat::Text => "Text",
                PayloadFormat::Json => "JSON",
                PayloadFormat::Base64 => "Base64",
                PayloadFormat::Hex => "Hex",
            };
            opt(f.to_index(), label)
        })
        .collect()
}

fn proto_opts() -> Vec<Opt> {
    vec![opt(0, "3.1.1"), opt(1, "5.0")]
}

fn skin_opts() -> Vec<Opt> {
    Skin::ALL
        .iter()
        .map(|s| {
            let label = match s {
                Skin::System => t("跟随系统", "System"),
                Skin::Black => t("黑", "Black"),
                Skin::White => t("白", "White"),
                Skin::Custom => t("自定义", "Custom"),
            };
            opt(s.to_index(), label)
        })
        .collect()
}

/// Native language names stay untranslated on purpose.
fn lang_opts() -> Vec<Opt> {
    vec![opt(0, "中文"), opt(1, "English")]
}

/// Text-size presets shown in Settings → Appearance. The multiplier applies
/// to every text size and is persisted as `AppConfig::font_scale`.
const FONT_CHOICES: [(f32, &str, &str); 4] = [
    (0.9, "小", "Small"),
    (1.0, "标准", "Default"),
    (1.15, "大", "Large"),
    (1.3, "特大", "Extra large"),
];

fn font_opts() -> Vec<Opt> {
    FONT_CHOICES
        .iter()
        .enumerate()
        .map(|(index, (_, zh, en))| opt(index as i32, t(zh, en)))
        .collect()
}

/// Nearest preset for a persisted scale (hand-edited configs may hold any value).
fn font_index(scale: f32) -> i32 {
    let mut best = 1i32;
    let mut distance = f32::MAX;
    for (index, (value, _, _)) in FONT_CHOICES.iter().enumerate() {
        let delta = (value - scale).abs();
        if delta < distance {
            distance = delta;
            best = index as i32;
        }
    }
    best
}

/// Concrete skins only: these seed and back-fill the custom palette.
fn base_skin_opts() -> Vec<Opt> {
    skin_opts()
        .into_iter()
        .filter(|o| o.value != Skin::System.to_index() && o.value != Skin::Custom.to_index())
        .collect()
}

/// Preset chips for the custom palette: neutrals first, then warm-to-cool
/// hues, ending with the soft bubble fills used by the default skins.
const SWATCHES: [Rgb; 48] = [
    (0x16, 0x18, 0x1d),
    (0x1e, 0x22, 0x29),
    (0x24, 0x28, 0x30),
    (0x2b, 0x32, 0x40),
    (0x3a, 0x3f, 0x49),
    (0x52, 0x58, 0x5f),
    (0x6d, 0x73, 0x7c),
    (0x8b, 0x91, 0x9a),
    (0xb8, 0xc0, 0xcc),
    (0xd7, 0xe6, 0xf8),
    (0xe7, 0xec, 0xf3),
    (0xff, 0xff, 0xff),
    (0xe8, 0x5d, 0x5d),
    (0xc6, 0x28, 0x28),
    (0x7a, 0x1f, 0x1f),
    (0xff, 0x8a, 0x80),
    (0xff, 0x9f, 0x43),
    (0xe6, 0x7e, 0x22),
    (0xf4, 0xd3, 0x5e),
    (0xff, 0xf3, 0xb0),
    (0x1f, 0x8a, 0x4c),
    (0x4e, 0xcf, 0x7a),
    (0x0c, 0x6b, 0x45),
    (0x13, 0x4e, 0x40),
    (0x58, 0xef, 0xc8),
    (0x35, 0xd4, 0xae),
    (0x22, 0xb8, 0xcf),
    (0x72, 0xe4, 0xf6),
    (0x1d, 0x5f, 0xbf),
    (0x2f, 0x6f, 0xd0),
    (0x5a, 0xa7, 0xff),
    (0x7a, 0xb8, 0xff),
    (0x12, 0x3a, 0x68),
    (0x0d, 0x2d, 0x5c),
    (0x07, 0x20, 0x48),
    (0xd5, 0xe4, 0xf7),
    (0x46, 0x25, 0x73),
    (0x75, 0x47, 0xb5),
    (0xb0, 0x96, 0xff),
    (0xd9, 0xc2, 0xf8),
    (0xf0, 0x65, 0x95),
    (0xff, 0x8f, 0xab),
    (0x32, 0x19, 0x56),
    (0xf8, 0xf2, 0xff),
    (0xe4, 0xf6, 0xea),
    (0xe4, 0xee, 0xfc),
    (0xfd, 0xe8, 0xe8),
    (0xf3, 0xf6, 0xfa),
];

fn kind_opts() -> Vec<Opt> {
    vec![
        opt(0, t("全部", "All")),
        opt(1, t("收", "Recv")),
        opt(2, t("发", "Send")),
        opt(3, t("系统", "System")),
        opt(4, t("错误", "Errors")),
    ]
}

pub(crate) fn echo_opts() -> Vec<Opt> {
    vec![
        opt(0, t("显示", "Show")),
        opt(1, t("隐藏", "Hide")),
        opt(2, t("跳过", "Skip")),
    ]
}

fn log_limit_opts() -> Vec<Opt> {
    vec![
        opt(200, "200"),
        opt(500, "500"),
        opt(1000, "1000"),
        opt(2000, "2000"),
    ]
}

pub(crate) fn pick<'a, F>(c: &Colors, options: &[Opt], current: i32, on: F) -> El<'a>
where
    F: Fn(i32) -> Msg + 'a,
{
    let selected = options.iter().find(|o| o.value == current).cloned();
    pick_list(options.to_vec(), selected, move |o: Opt| on(o.value))
        .text_size(fs(14.0))
        .padding(4)
        .style(c.pick_list_style())
        .into()
}

// ---------------------------------------------------------------- app

struct Bench {
    options: BenchOptions,
    quit_at: Option<Instant>,
    timed_started: bool,
    finished: bool,
    announced: bool,
}

/// Which right-click copy a toolbar notice is confirming.
#[derive(Clone, Copy, PartialEq)]
enum CopyFlash {
    Topic,
    Payload,
    Message,
}

/// What the payload editor's last Enter edit changed, so the Ctrl+Enter
/// shortcut can undo it before publishing. The focused editor sees the
/// keystroke first, so its newline must be rolled back.
struct EnterUndo {
    at: Instant,
    text: String,
    /// Enter replaced a selection; a plain Backspace cannot restore it.
    replaced_selection: bool,
}

pub struct App {
    pub(crate) rt: AppRuntime,
    page: i32,
    session_tab: SessionTab,
    editor: text_editor::Content,
    started: Instant,
    first_frame_ms: Cell<Option<f64>>,
    bench: Option<Bench>,
    /// UI-side debounce; set on every edit so we only tick briefly after typing.
    dirty_at: Option<Instant>,
    /// Inline previews keyed by `LogRecord::seq` (format tag, rendered text).
    /// Cleared on connection switch / clear / format change.
    preview_cache: RefCell<HashMap<u64, (i32, String)>>,
    /// Undo record for the payload editor's last Enter edit; see [`EnterUndo`].
    editor_enter: Option<EnterUndo>,
    /// Expanded row shown instead of the log list. Cleared on tab / connection change.
    detail_seq: Option<u64>,
    /// Format index for the open detail page; reseeded from the global log
    /// format each time a row is opened.
    detail_format: i32,
    /// Rows pinned on screen while auto-scroll is off: a full snapshot of the
    /// rows visible at that moment. Payloads are shared `Arc`s, so cloning the
    /// rows is cheap while the ring buffer may evict them and the stream keeps
    /// running; new rows wait below until "回到最新".
    log_freeze: Option<Vec<LogRecord>>,
    /// Last anchor-bottom offset of the log list. Offset 0 follows the stream;
    /// a growing offset means the user scrolled up (wheel or scrollbar) and
    /// auto-scroll must stop.
    log_scroll_y: Option<f32>,
    /// Viewport bounds reported by the log list scrollable.
    log_viewport_h: f32,
    log_viewport_w: f32,
    /// Measured row heights shared with the per-row measuring wrapper.
    log_heights: Rc<RefCell<LogHeights>>,
    /// Transient toolbar confirmation for a right-click copy, with its expiry.
    copy_flash: Option<(CopyFlash, Instant)>,
    /// Connection id waiting for a delete confirmation.
    pending_delete: Option<String>,
    /// “更多颜色” folded open in the custom-palette editor.
    more_colors: bool,
    /// Slot whose preset chip panel is open.
    swatch_field: Option<PaletteField>,
    /// “More presets” folded open below the publish form.
    presets_open: bool,
    /// App mark shown beside the About title; built once so the renderer can
    /// cache the decode.
    icon: Option<Handle>,
    /// Connection list / page links column in the content panel.
    sidebar_visible: bool,
    /// Whether the window is maximized; the title strip swaps square/restore
    /// from it. Windows maximizes through `win32` because native toggle
    /// overshoots a frameless window by the DPI factor.
    maximized: bool,
    /// Outer window rect in physical pixels captured before maximizing.
    #[cfg_attr(not(windows), allow(dead_code))]
    restore_rect: Option<[i32; 4]>,
}

impl App {
    pub fn new() -> Self {
        let options = mqttc_core::cli::parse(std::env::args().skip(1));
        let rt = AppRuntime::load(&options, None);
        Self::with_runtime(rt, options)
    }

    /// Boot hook: iced runs this task only after the window has opened, which
    /// lets us apply native chrome that has no iced setting (Windows 11 rounds
    /// the frameless window like any other app).
    pub fn boot() -> (Self, Task<Msg>) {
        let app = Self::new();
        let level = if app.rt.prefs.always_on_top {
            iced::window::Level::AlwaysOnTop
        } else {
            iced::window::Level::Normal
        };
        (
            app,
            Task::batch([
                window_task(|id| {
                    iced::window::run(id, |window| {
                        // Windows 11 rounds the frameless window like any other app;
                        // no other platform has native chrome to apply here, so the
                        // parameter is deliberately unused off Windows.
                        #[cfg(windows)]
                        win32::round_corners(window);
                        #[cfg(not(windows))]
                        let _ = window;
                        Msg::WindowReady
                    })
                }),
                window_task(move |id| iced::window::set_level::<Msg>(id, level)),
            ]),
        )
    }

    /// Tests run from `target/debug/deps`, where the portable `mqttc.json` may
    /// hold filters or settings left by an earlier run. Build from defaults so
    /// assertions never depend on that file.
    #[cfg(test)]
    fn for_test() -> Self {
        // The i18n switch is process-wide and runtime construction applies the
        // config language; serialize against tests that pin a language globally.
        let _lang = tests::LANG_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        Self::with_runtime(AppRuntime::new(None, None, None), BenchOptions::default())
    }

    fn with_runtime(rt: AppRuntime, options: BenchOptions) -> Self {
        let editor = text_editor::Content::with_text(&rt.form.pub_payload);
        let started = Instant::now();
        let bench = options.bench.then(|| Bench {
            quit_at: options
                .quit_after
                .map(|secs| started + Duration::from_secs(secs)),
            options,
            timed_started: false,
            finished: false,
            announced: false,
        });
        Self {
            rt,
            page: 0,
            session_tab: SessionTab::Logs,
            editor,
            started,
            first_frame_ms: Cell::new(None),
            bench,
            dirty_at: None,
            preview_cache: RefCell::new(HashMap::new()),
            editor_enter: None,
            detail_seq: None,
            detail_format: 0,
            log_freeze: None,
            log_scroll_y: None,
            log_viewport_h: LOG_VIEWPORT_FALLBACK_H,
            log_viewport_w: LOG_VIEWPORT_FALLBACK_W,
            log_heights: Rc::new(RefCell::new(LogHeights::new())),
            copy_flash: None,
            pending_delete: None,
            more_colors: false,
            swatch_field: None,
            presets_open: false,
            icon: crate::icon_rgba()
                .map(|(width, height, pixels)| Handle::from_rgba(width, height, pixels)),
            sidebar_visible: true,
            maximized: false,
            restore_rect: None,
        }
    }

    pub fn theme(&self) -> iced::Theme {
        Colors::from_palette(self.rt.palette()).theme()
    }

    pub fn subscription(&self) -> iced::Subscription<Msg> {
        let timer = match self.poll_interval() {
            Some(period) => iced::time::every(period).map(|_| Msg::Tick),
            None => iced::Subscription::none(),
        };
        iced::Subscription::batch([timer, iced::event::listen_with(event_message)])
    }

    /// Any session can be live: background connections and their retries share
    /// the runtime event queue, so polling must continue for them too.
    fn poll_interval(&self) -> Option<Duration> {
        let busy = self.bench.is_some()
            || self.rt.any_session_active()
            || self.dirty_at.is_some()
            || self.copy_flash.is_some();
        if busy {
            Some(Duration::from_millis(100))
        } else if self.rt.prefs.skin_choice == 0 {
            // The System skin follows the OS appearance, which is re-read on tick.
            Some(Duration::from_secs(1))
        } else {
            None
        }
    }

    fn touched(&mut self) -> Task<Msg> {
        self.dirty_at = Some(Instant::now() + Duration::from_millis(420));
        self.rt.mark_dirty();
        Task::none()
    }

    fn reload_form(&mut self) {
        self.rt.apply_form();
        self.editor = text_editor::Content::with_text(&self.rt.form.pub_payload);
    }

    /// Reset the log list to an unpinned first view. With auto-scroll off, pin
    /// the rows visible now so a filter or session switch does not slide with
    /// the incoming stream.
    fn reset_log_view(&mut self) {
        self.log_scroll_y = None;
        self.log_heights.borrow_mut().clear();
        if self.rt.prefs.auto_scroll {
            self.log_freeze = None;
        } else {
            self.freeze_logs();
        }
    }

    /// Snapshot every filter-visible row so later ring-buffer eviction cannot
    /// move or drop what the user is reading. The snapshot stays fully
    /// scrollable; the visible-window planner only builds rows near the view.
    fn freeze_logs(&mut self) {
        let rows: Vec<LogRecord> = self
            .rt
            .visible_logs()
            .into_iter()
            .cloned()
            .collect();
        self.log_freeze = (!rows.is_empty()).then_some(rows);
    }

    /// Rows shown in the frozen window are no longer guaranteed to be in the
    /// store, so detail and copy look them up here as a fallback.
    fn row_by_seq(&self, seq: u64) -> Option<&LogRecord> {
        self.rt
            .active_log(seq)
            .or_else(|| self.log_freeze.as_ref()?.iter().find(|log| log.seq == seq))
    }

    /// One row in the same shape as the exported log, for the clipboard.
    fn row_text(&self, log: &LogRecord) -> String {
        self.row_text_fmt(log, PayloadFormat::from_index(self.rt.prefs.log_format))
    }

    fn row_text_fmt(&self, log: &LogRecord, fmt: PayloadFormat) -> String {
        mqttc_core::export::log_line(log, fmt)
    }

    /// Ctrl+Shift+C: the open detail row, else the newest visible row.
    fn current_row_text(&self) -> Option<String> {
        if let Some(seq) = self.detail_seq {
            if let Some(log) = self.row_by_seq(seq) {
                return Some(self.row_text_fmt(log, PayloadFormat::from_index(self.detail_format)));
            }
        }
        self.rt
            .visible_logs()
            .last()
            .map(|log| self.row_text(log))
            .or_else(|| self.rt.last_log().map(|log| self.row_text(&log)))
    }

    pub(crate) fn section(&self, c: &Colors, title: &str) -> El<'static> {
        text(title.to_string())
            .size(fs(14.0))
            .color(c.text_muted)
            .into()
    }

    pub(crate) fn hint(&self, c: &Colors, text_value: String) -> El<'static> {
        text(text_value).size(fs(12.0)).color(c.text_faint).into()
    }

    fn settings_locked(&self) -> bool {
        self.rt
            .active_id()
            .map(|id| self.rt.status_of(&id) != ConnStatus::Disconnected)
            .unwrap_or(false)
    }

    /// Full display text of one row's payload (no preview cap).
    fn log_body_text(&self, log: &LogRecord) -> String {
        self.log_body_text_fmt(log, PayloadFormat::from_index(self.rt.prefs.log_format))
    }

    fn log_body_text_fmt(&self, log: &LogRecord, fmt: PayloadFormat) -> String {
        if log.is_payload_kind() {
            payload::render_payload(&log.payload, fmt)
        } else {
            String::from_utf8_lossy(&log.payload).into_owned()
        }
    }
}

/// Global shortcuts + window file drops. Ctrl-modified keys are handled even
/// while an input has focus.
fn event_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Msg> {
    use iced::keyboard::{key::Named, Event as KeyEvent, Key};

    if let iced::Event::Window(iced::window::Event::FileDropped(path)) = event {
        return Some(Msg::DroppedFile(path));
    }
    let iced::Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };

    if key == Key::Named(Named::Escape) {
        return Some(Msg::CancelDelete);
    }
    if modifiers.command() {
        if modifiers.shift() && matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("c")) {
            return Some(Msg::CopyRow);
        }
        if matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("f")) {
            return Some(Msg::FocusSearch);
        }
        if matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("l")) {
            return Some(Msg::ClearLogs);
        }
        if key == Key::Named(Named::Enter) {
            return Some(Msg::PublishShortcut);
        }
    }
    None
}

/// Display caption plus the full text when the caption had to be shortened.
fn preset_caption(preset: &PresetRow, index: usize, max_units: usize) -> (String, Option<String>) {
    let base = if preset.name.trim().is_empty() {
        format!("{} {}", t("预设", "Preset"), index + 1)
    } else {
        preset.name.trim().to_string()
    };
    let (shown, truncated) = ellipsize(&base, max_units);
    (shown, truncated.then_some(base))
}

/// `t()` returns an owned `String`; `text_input` placeholders must borrow a
/// `&'static str`, so the small helper keeps both strings in the binary.
pub(crate) fn l(zh: &'static str, en: &'static str) -> &'static str {
    if is_en() {
        en
    } else {
        zh
    }
}

pub fn mono_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Monospace,
        ..iced::Font::DEFAULT
    }
}

pub fn ui_font() -> iced::Font {
    #[cfg(target_os = "windows")]
    const FAMILY: &str = "Microsoft YaHei UI";
    #[cfg(target_os = "macos")]
    const FAMILY: &str = "PingFang SC";
    #[cfg(all(unix, not(target_os = "macos")))]
    const FAMILY: &str = "Noto Sans CJK SC";
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    const FAMILY: &str = "sans-serif";

    iced::Font {
        family: iced::font::Family::Name(FAMILY),
        ..iced::Font::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::{caption_button_width, pack_button_count};

    /// The i18n switch is process-wide, so tests that pin a language and tests
    /// that construct an app (which applies the config language) take turns.
    pub(super) static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Widget construction has no renderer dependency; building every page
    /// catches layout/borrow panics that the bench (always on page 0) misses.
    #[test]
    fn every_page_builds() {
        let mut app = App::for_test();
        for page in [0, 1, 2, 5] {
            app.page = page;
            let _page = app.view();
        }
    }

    /// A live session locks the connection editor; the locked build must still
    /// lay out (disabled inputs, static pick labels, top-right actions).
    #[test]
    fn editor_page_builds_while_connected() {
        let mut app = App::for_test();
        let id = app.rt.active_id().unwrap();
        assert!(!app.settings_locked());
        app.rt.runtime_mut(&id).status = ConnStatus::Connected;
        assert!(app.settings_locked());
        app.page = 0;
        let _page = app.view();
    }

    /// The four presets must map back to their own index even after a
    /// hand-edited config lands between two of them.
    #[test]
    fn font_choices_round_trip() {
        for (index, (scale, _, _)) in FONT_CHOICES.iter().enumerate() {
            assert_eq!(font_index(*scale), index as i32);
        }
        assert_eq!(font_index(0.5), 0);
        assert_eq!(font_index(2.0), 3);
    }

    /// Every page must build at the largest preset without overflowing or
    /// tripping the scaled-size helpers.
    #[test]
    fn every_page_builds_at_large_text() {
        let mut app = App::for_test();
        app.rt.prefs.font_scale = FONT_SCALE_MAX;
        for page in [0, 1, 2, 5] {
            app.page = page;
            let _page = app.view();
        }
        assert_eq!(fs(14.0), 14.0 * FONT_SCALE_MAX);
        app.rt.prefs.font_scale = 1.0;
        let _ = app.view();
        assert_eq!(fs(14.0), 14.0);
    }

    /// Each session tab has its own body builder; exercise all of them with
    /// non-empty connection-level lists so the list branches are covered.
    #[test]
    fn every_session_tab_builds() {
        use mqttc_core::config::{AutoReplyRule, ConnectionConfig, SubscriptionConfig};
        use mqttc_core::form::FormState;

        let mut app = App::for_test();
        let mut conn = ConnectionConfig::new("test".into());
        conn.subscriptions.push(SubscriptionConfig {
            topic: "mqttc/test/#".into(),
            qos: 1,
            ..Default::default()
        });
        conn.publish_presets.push(Default::default());
        conn.auto_reply_rules.push(AutoReplyRule::default());
        app.rt.config.active_id = conn.id.clone();
        app.rt.config.connections.push(conn);
        app.rt.form = FormState::from_config(app.rt.active().unwrap());
        app.page = 1;
        for tab in [
            SessionTab::Logs,
            SessionTab::Subs,
            SessionTab::Rules,
            SessionTab::Presets,
        ] {
            app.session_tab = tab;
            let _page = app.view();
        }
    }

    /// Preset captions shorten by display width and keep the full text for the
    /// hover tooltip.
    #[test]
    fn preset_caption_ellipsizes_long_names() {
        let mut preset = PresetRow {
            name: "battery-voltage-report".into(),
            ..Default::default()
        };
        let (shown, full) = preset_caption(&preset, 0, 12);
        assert!(shown.ends_with('…'));
        assert!(shown.chars().count() < preset.name.chars().count());
        assert_eq!(full.as_deref(), Some("battery-voltage-report"));

        preset.name = "OTA".into();
        let (shown, full) = preset_caption(&preset, 0, 12);
        assert_eq!(shown, "OTA");
        assert!(full.is_none());
    }

    /// With the fold open, every preset (including the empty-name fallback)
    /// must build without touching the runtime.
    #[test]
    fn preset_palette_builds() {
        let mut app = App::for_test();
        app.rt.form.presets = (0..8)
            .map(|index| PresetRow {
                name: if index == 3 {
                    String::new()
                } else {
                    format!("preset-{index}")
                },
                topic: format!("demo/{index}"),
                payload: "x".into(),
                ..Default::default()
            })
            .collect();
        app.presets_open = true;
        app.page = 1;
        app.session_tab = SessionTab::Logs;
        let _page = app.view();
    }

    /// Folding open/closed is independent of how many presets fit the header.
    #[test]
    fn toggle_palette_with_three_presets() {
        let mut app = App::for_test();
        app.rt.form.presets = (0..3).map(|_| PresetRow::default()).collect();
        let _ = app.update(Msg::TogglePresetPalette);
        assert!(app.presets_open);
        let _ = app.update(Msg::TogglePresetPalette);
        assert!(!app.presets_open);
    }

    /// The four row arrows act on the shared form state and keep plain list
    /// order (no special pinned-first pass).
    #[test]
    fn preset_move_messages_reorder_the_list() {
        let mut app = App::for_test();
        app.rt.form.presets = ["a", "b", "c"]
            .iter()
            .map(|name| PresetRow {
                name: (*name).into(),
                ..Default::default()
            })
            .collect();
        let names = |app: &App| -> Vec<String> {
            app.rt.form.presets.iter().map(|p| p.name.clone()).collect()
        };

        let _ = app.update(Msg::PresetMoveTop(2));
        assert_eq!(names(&app), ["c", "a", "b"]);
        let _ = app.update(Msg::PresetMoveDown(0));
        assert_eq!(names(&app), ["a", "c", "b"]);
        let _ = app.update(Msg::PresetMoveUp(2));
        assert_eq!(names(&app), ["a", "b", "c"]);
        let _ = app.update(Msg::PresetMoveBottom(0));
        assert_eq!(names(&app), ["b", "c", "a"]);
    }

    /// The auto-reply page uses the same four arrows as the preset list.
    #[test]
    fn rule_move_messages_reorder_the_list() {
        let mut app = App::for_test();
        app.rt.form.rules = ["a", "b", "c"]
            .iter()
            .map(|name| mqttc_core::form::RuleRow {
                match_topic: (*name).into(),
                ..Default::default()
            })
            .collect();
        let names = |app: &App| -> Vec<String> {
            app.rt
                .form
                .rules
                .iter()
                .map(|rule| rule.match_topic.clone())
                .collect()
        };

        let _ = app.update(Msg::MoveRuleTo(2, 0));
        assert_eq!(names(&app), ["c", "a", "b"]);
        let _ = app.update(Msg::MoveRule(0, 1));
        assert_eq!(names(&app), ["a", "c", "b"]);
        let _ = app.update(Msg::MoveRule(2, -1));
        assert_eq!(names(&app), ["a", "b", "c"]);
        let _ = app.update(Msg::MoveRuleTo(0, 2));
        assert_eq!(names(&app), ["b", "c", "a"]);
    }

    /// MQTT 5 property edits on preset and rule rows reach the saved config.
    #[test]
    fn preset_and_rule_props_reach_the_config() {
        let mut app = App::for_test();
        app.rt.form.presets = vec![PresetRow::default()];
        app.rt.form.rules = vec![mqttc_core::form::RuleRow::default()];

        let _ = app.update(Msg::PresetText(0, PresetTextField::Props, "k=v".into()));
        let _ = app.update(Msg::PresetText(0, PresetTextField::Expiry, "30".into()));
        let _ = app.update(Msg::RuleText(0, RuleTextField::Props, "role=echo".into()));
        let _ = app.update(Msg::RuleText(0, RuleTextField::Expiry, "15".into()));

        let idx = app
            .rt
            .active_index()
            .expect("test runtime has a connection");
        let cfg = &app.rt.config.connections[idx];
        assert_eq!(cfg.publish_presets[0].props, "k=v");
        assert_eq!(cfg.publish_presets[0].expiry, 30);
        assert_eq!(cfg.auto_reply_rules[0].props, "role=echo");
        assert_eq!(cfg.auto_reply_rules[0].expiry, 15);
    }

    /// Both rows render with the property line shown only for MQTT 5.
    #[test]
    fn rule_and_preset_pages_build_for_both_versions() {
        let mut app = App::for_test();
        app.rt.form.presets = vec![PresetRow::default()];
        app.rt.form.rules = vec![mqttc_core::form::RuleRow::default()];
        app.page = 1;
        for protocol in [0, 1] {
            app.rt.form.protocol = protocol;
            for tab in [SessionTab::Rules, SessionTab::Presets] {
                app.session_tab = tab;
                let _page = app.view();
            }
        }
    }

    /// Buttons follow their names: two-character names stay narrow, long ones
    /// stop at the capped budget instead of widening the strip.
    #[test]
    fn preset_buttons_size_to_their_names() {
        let short = PresetRow {
            name: "报警".into(),
            ..Default::default()
        };
        let long = PresetRow {
            name: "这是一条特别长的预设名称用来验证八到九个中文字符之后会被省略".into(),
            ..Default::default()
        };
        let (short_caption, short_full) = preset_caption(&short, 0, 18);
        let (long_caption, long_full) = preset_caption(&long, 0, 18);
        assert!(short_full.is_none());
        assert!(long_full.is_some());
        let short_width = caption_button_width(&short_caption);
        let long_width = caption_button_width(&long_caption);
        assert!(short_width < 70.0);
        assert!(long_width > short_width);
        assert!(long_width <= 140.0);
    }

    /// Header packing uses each button's own width, so short names leave room
    /// for more buttons than the old fixed slot did.
    #[test]
    fn pack_buttons_uses_each_natural_width() {
        let widths = [44.0, 44.0, 70.0, 122.0, 44.0];
        assert_eq!(pack_button_count(&widths, 100.0), 2);
        assert_eq!(pack_button_count(&widths, 92.0), 2);
        assert_eq!(pack_button_count(&widths, 91.0), 1);
        assert_eq!(pack_button_count(&widths, 0.0), 0);
        assert_eq!(pack_button_count(&[44.0, 44.0, 44.0], 140.0), 3);
        assert_eq!(pack_button_count(&[140.0], 120.0), 0);
    }

    /// Deleting the last preset while folded open must return to the form.
    #[test]
    fn deleting_last_open_preset_closes_palette() {
        let mut app = App::for_test();
        app.rt.form.presets = vec![PresetRow::default()];
        app.presets_open = true;
        let _ = app.update(Msg::DelPreset(0));
        assert!(!app.presets_open);
        assert!(app.rt.form.presets.is_empty());
    }

    /// A fixed skin has nothing to re-check, so an idle window stops ticking.
    #[test]
    fn idle_fixed_skin_window_stops_polling() {
        let mut app = App::for_test();
        app.rt.prefs.skin_choice = 1;
        assert_eq!(app.poll_interval(), None);
    }

    /// Background sessions share the event queue, so their live state must
    /// keep the fast tick even when the visible skin needs no refresh.
    #[test]
    fn background_session_keeps_polling_on_a_fixed_skin() {
        let mut app = App::for_test();
        app.rt.prefs.skin_choice = 1;
        let id = app.rt.active_id().expect("a default connection");
        app.rt.runtime_mut(&id).status = ConnStatus::Connecting;
        assert_eq!(app.poll_interval(), Some(Duration::from_millis(100)));
    }

    /// Pick-list labels are rebuilt from the active language, so switching
    /// language must not leave "全部 / 黑" frozen in the dropdowns.
    #[test]
    fn option_labels_follow_language() {
        use mqttc_core::i18n::{set_lang, Lang};

        let _lang = LANG_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        set_lang(Lang::Zh);
        let skins: Vec<String> = skin_opts().into_iter().map(|o| o.label).collect();
        assert_eq!(skins, ["跟随系统", "黑", "白", "自定义"]);
        assert_eq!(kind_opts()[0].label, "全部");
        assert_eq!(echo_opts()[0].label, "显示");
        assert_eq!(font_opts()[3].label, "特大");

        set_lang(Lang::En);
        let skins: Vec<String> = skin_opts().into_iter().map(|o| o.label).collect();
        assert_eq!(skins, ["System", "Black", "White", "Custom"]);
        assert_eq!(kind_opts()[0].label, "All");
        assert_eq!(kind_opts()[4].label, "Errors");
        assert_eq!(echo_opts()[0].label, "Show");
        assert_eq!(font_opts()[3].label, "Extra large");

        set_lang(Lang::Zh);
    }

    /// Exercise the truncation path, the expanded detail panel, and the paused
    /// toolbar state without needing a broker.
    #[test]
    fn big_payload_detail_and_pause_build() {
        let mut app = App::for_test();
        let id = app.rt.active_id().unwrap();
        app.rt.push_log(&id, "RECV", "demo/large", vec![b'x'; 4096]);
        app.rt.push_log(&id, "SYS", "", b"system".to_vec());
        app.page = 1;
        app.session_tab = SessionTab::Logs;

        {
            let _page = app.view();
        }
        let seq = app.rt.visible_logs().last().unwrap().seq;

        app.detail_seq = Some(seq);
        {
            let _page = app.view();
        }
        // Detail-page format switching (Hex) must render without the global pref.
        app.detail_format = 2;
        {
            let _page = app.view();
        }

        // A row that was evicted / belongs to another connection.
        app.detail_seq = Some(u64::MAX);
        {
            let _page = app.view();
        }

        app.detail_seq = None;
        app.rt.toggle_logs_pause();
        {
            let _page = app.view();
        }
        app.rt.toggle_logs_pause();
        {
            let _page = app.view();
        }
    }

    /// Ctrl+Enter publishes; the focused editor handles the same keystroke
    /// first (inserting a newline), so the shortcut must undo that edit.
    #[test]
    fn publish_shortcut_undoes_the_editor_enter() {
        let mut app = App::for_test();
        let before = app.editor.text();
        let _ = app.update(Msg::PubEdit(text_editor::Action::Edit(
            text_editor::Edit::Enter,
        )));
        assert_ne!(app.editor.text(), before);
        let _ = app.update(Msg::PublishShortcut);
        assert_eq!(app.editor.text(), before);

        // A stale Enter is a real line break and must stay.
        let _ = app.update(Msg::PubEdit(text_editor::Action::Edit(
            text_editor::Edit::Enter,
        )));
        app.editor_enter = Some(EnterUndo {
            at: Instant::now() - Duration::from_secs(1),
            text: before.clone(),
            replaced_selection: false,
        });
        let _ = app.update(Msg::PublishShortcut);
        assert_ne!(app.editor.text(), before);

        // A selection replaced by the editor's Enter is restored as well.
        app.editor = text_editor::Content::with_text("hello");
        let _ = app.update(Msg::PubEdit(text_editor::Action::SelectAll));
        let _ = app.update(Msg::PubEdit(text_editor::Action::Edit(
            text_editor::Edit::Enter,
        )));
        assert_eq!(app.editor.text(), "\n");
        let _ = app.update(Msg::PublishShortcut);
        assert_eq!(app.editor.text(), "hello");
    }

    /// Auto-scroll off pins the visible page by value, not by index: once the
    /// ring buffer evicts those rows the page must stay put instead of sliding
    /// to the newest row, and the detail panel must still find them.
    #[test]
    fn frozen_log_page_survives_eviction() {
        let mut app = App::for_test();
        let id = app.rt.active_id().unwrap();
        app.rt.set_auto_scroll(false);
        for n in 0..LOG_FREEZE_ROWS {
            app.rt
                .push_log(&id, "RECV", "demo", format!("row {n}").into_bytes());
        }
        app.freeze_logs();
        let frozen: Vec<u64> = app
            .log_freeze
            .as_ref()
            .expect("page should be pinned")
            .iter()
            .map(|log| log.seq)
            .collect();
        assert_eq!(frozen.len(), LOG_FREEZE_ROWS);

        // Push past the ring-buffer limit so every pinned seq gets evicted.
        for n in 0..600 {
            app.rt
                .push_log(&id, "RECV", "demo", format!("later {n}").into_bytes());
        }
        let after: Vec<u64> = app
            .log_freeze
            .as_ref()
            .expect("page should stay pinned")
            .iter()
            .map(|log| log.seq)
            .collect();
        assert_eq!(after, frozen, "pinned page must not slide with the stream");

        let first = frozen[0];
        assert!(app.rt.active_log(first).is_none(), "row should be evicted");
        assert!(app.row_by_seq(first).is_some(), "freeze keeps it reachable");
        {
            let _page = app.view();
        }
    }

    /// Scrolling up by wheel or scrollbar while following the stream must
    /// turn auto-scroll off and pin the page the user moved to.
    #[test]
    fn scrolling_up_stops_auto_scroll() {
        let mut app = App::for_test();
        let id = app.rt.active_id().unwrap();
        app.rt.set_auto_scroll(true);
        for n in 0..10 {
            app.rt
                .push_log(&id, "RECV", "demo", format!("row {n}").into_bytes());
        }
        app.log_freeze = None;

        let at = |y: f32| LogViewport {
            offset_y: y,
            height: 300.0,
            width: 600.0,
        };
        // Scrolling down to the end (offset 0 with anchor_bottom) keeps following.
        let _ = app.update(Msg::LogScrolled(at(0.0)));
        assert!(app.rt.prefs.auto_scroll);
        assert!(app.log_freeze.is_none());

        let _ = app.update(Msg::LogScrolled(at(40.0)));
        assert!(!app.rt.prefs.auto_scroll);
        assert_eq!(app.log_freeze.as_ref().map(Vec::len), Some(10));
        {
            let _page = app.view();
        }
    }

    /// Deleting a connection must go through a confirmation dialog; the modal
    /// must build for both an existing and an already-removed id.
    #[test]
    fn delete_confirmation_builds() {
        let mut app = App::for_test();
        let id = app.rt.active_id().unwrap();

        app.pending_delete = Some(id);
        {
            let _page = app.view();
        }

        app.pending_delete = Some("does-not-exist".into());
        {
            let _page = app.view();
        }

        let _ = app.update(Msg::CancelDelete);
        assert!(app.pending_delete.is_none());
    }
}

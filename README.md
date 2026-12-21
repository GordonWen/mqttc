# mqttc

简体中文 | [English](README.en.md)

轻量级跨平台 MQTT 调试客户端，支持 Windows、Linux 和 macOS。

<p align="center">
  <img src="docs/assets/screenshot-iced.png" width="49%" alt="mqttc 会话页">
  <img src="docs/assets/screenshot-settings.png" width="49%" alt="mqttc 设置页">
</p>

## 下载

前往 [Releases](https://github.com/GordonWen/mqttc/releases/latest)：

| 平台 | 文件 | 说明 |
|---|---|---|
| Windows 10/11 x64 | `mqttc-v1.6.0-windows-x64.zip` | 解压运行 `mqttc.exe` |
| Linux x64 | `mqttc-v1.6.0-linux-x64.tar.gz` | 解压后运行 `mqttc`；可选 `./install.sh` 注册桌面图标 |
| macOS 11+ | `mqttc-v1.6.0-macos-universal.zip` | Apple Silicon + Intel 通用；未签名 |

配置 `mqttc.json` 与导出的 `logs/` 都在可执行文件同目录，不写注册表、不写用户目录，
整个文件夹可以放在 U 盘里带走。密码按原样保存在本地 `mqttc.json` 中，该文件是明文且会
随目录一起复制，请注意保管。

macOS 构建未签名，首次打开请右键 `mqttc.app` → 打开，或执行：

```bash
xattr -dr com.apple.quarantine mqttc.app
```

Linux 运行需要 glibc 2.35+ 与 libxkbcommon，Wayland 或 X11 均可。桌面图标不再依赖
单独安装：包内 `mqttc/install.sh` 会把程序装到 `~/.local`，并注册应用菜单项和
16–512px 全套 hicolor 图标；`PREFIX=/usr/local sudo ./install.sh` 为全系统安装，
`./install.sh --uninstall` 可移除。不执行该脚本也能直接运行解压出的二进制，只是
桌面环境没有可关联的图标与菜单项。

## 功能

- 多连接管理：新增 / 编辑 / 删除 / 切换，每条连接独立会话
- MQTT 3.1.1 与 5.0；QoS 0/1/2、Clean Session、Keep Alive、连接超时、Last Will
- TLS：系统根证书、自定义 CA（仅信任该 CA）、客户端证书 / 私钥、跳过证书校验
- 会话页标签：日志 / 订阅 / 自动回复 / 预设发布，均只作用于当前连接
- 订阅管理：`+` / `#` 通配符，按 QoS 订阅，列表显示 QoS，点击订阅项按 Topic 筛选日志，
  过滤条可一键清除
- 发布：文本 / JSON / Base64 / Hex 四种格式互转，JSON 美化，QoS 与保留标志；长文本
  自动换行，超出四行后出现滚动条；Ctrl+Enter 发布，Enter 换行
- 定时发布：1–3600s 间隔
- 预设发送：多条发布预设一键发送，可按上移 / 下移 / 置顶 / 置底调整顺序；预设条按名称
  宽度自动折叠
- 自动回复：按订阅主题 / 关键字 / 负载内容匹配，按规则顺序首条命中即回复
- 聊天式日志：收发气泡、系统事件、错误提示；气泡宽度随内容自适应；日志列表按可视区域
  虚拟化渲染，只排版屏幕附近的条目，上下滚动即可浏览完整历史；搜索、类型筛选、显示格式
  切换、自动滚动、上滚冻结（有新日志时提示“回到最新”）、导出、清空；气泡右键复制主题
  或内容，详情页可切换格式并分别复制主题 / Payload / 整条消息；大负载预览自动截断，可
  展开查看完整内容（上限 16 KB）
- 会话标题行显示当前连接的收 / 发计数，可一键清零；日志缓冲可暂停接收、可在设置中调整
  历史上限；导出支持当前筛选结果或全部记录，文件名带连接名与毫秒时间戳
- 自动保存日志到文件：开启后所有收发与系统日志实时追加到 exe 同目录的 `logs/`，每条连接
  按天一个 `mqttc-<连接名>-YYYYMMDD.log`（系统日志为 `mqttc-YYYYMMDD.log`），单文件
  64 MB 自动分卷为 `-1`、`-2`……；独立于历史上限与暂停状态，适合 7×24 长时间运行。
  界面日志缓冲受历史上限约束，高速收发场景请在「设置 → Logs」中直接开启自动保存到文件，
  将完整记录实时落盘
- 重叠订阅只记录一条：同一条消息匹配多条订阅时，日志、计数与自动回复都只处理一次
- 中英文界面；4 套皮肤：跟随系统 / 黑 / 白 / 自定义（15 个颜色槽可调）
- 4 档界面字号，整窗文字等比缩放；无边框窗口配自绘标题栏、缩放手柄与置顶图钉

## 从源码构建

需要 Rust stable 与平台工具链（仓库跟随 stable，`rust-toolchain.toml` 不固定具体版本）。
发布版只构建 iced：

```bash
cargo build --release -p mqttc-iced
# 产物：target/release/mqttc-iced（Windows 为 mqttc-iced.exe）
```

把产物重命名为 `mqttc`（Windows 为 `mqttc.exe`），与可选的 `mqttc.json` 放在同一目录即可运行。

Windows 脚本（产物都落在不入库的 `dist\`）：

```powershell
# 发布资产：dist\release\mqttc-v<version>-windows-x64.zip 与 .sha256
powershell -ExecutionPolicy Bypass -File scripts\release-windows.ps1

# 基准与体积对照用的 dist\mqttc-iced.exe；加 -Size 另出 release-size 版本
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
```

Linux（Ubuntu 22.04+）：

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libx11-dev libxcb1-dev libxrandr-dev libxi-dev libxcursor-dev \
  libfontconfig1-dev libfreetype6-dev
cargo build --release -p mqttc-iced
```

macOS（Xcode Command Line Tools）：

```bash
cargo build --release -p mqttc-iced
```

复现 CI 的 Linux / macOS 打包（版本号默认读 `Cargo.toml`，可用 `VERSION=` 覆盖）：

```bash
bash scripts/package-unix.sh target/release/mqttc-iced linux-x64          # tar.gz
bash scripts/package-unix.sh target/release/mqttc-iced macos-universal --app  # mqttc.app
```

## 测试

```bash
cargo test -p mqttc-core        # 编解码、通配符、筛选、配置迁移、自动回复、表单钳制
cargo test -p mqttc-iced        # 21 个页面构建冒烟
cargo test -p mqttc-core --test broker_roundtrip   # 内嵌 rumqttd Broker 端到端
cargo test -p mqttc-core --test fault_injection    # 延迟/丢失/乱序 PUBACK、重复投递、手动 ACK
```

本地集成测试使用 `tools/test-broker`（内嵌 rumqttd），不依赖公网服务。

## 发布

- Windows 版由本地 `scripts/release-windows.ps1` 构建并上传；
- Linux x64 与 macOS universal 由 [`.github/workflows/release.yml`](.github/workflows/release.yml)
  在推送 `v*` tag 时构建，并附加到同一个 GitHub Release。

维护者步骤见 [docs/RELEASING.md](docs/RELEASING.md)。

## 目录

```text
core/                mqttc-core：配置、MQTT、日志、筛选、i18n、表单与运行时（UI 无关）
apps/iced/           发布版 UI（Iced）
archive/egui/        已归档的 egui/eframe 实现（不参与构建）
archive/gpui/        已归档的 GPUI 实现（不参与构建）
tools/test-broker/   内嵌 rumqttd 的本地测试 Broker + 故障注入服务端
tools/bench/         基准场景、采样脚本与 fixture
scripts/             构建、打包与发布脚本
assets/              图标与来源说明
docs/                BENCHMARK / ARCHITECTURE / PARITY / PROTOCOL / RELEASING / release-notes
```

## UI 选择缘由

Release 使用 iced + tiny-skia 软件渲染，不依赖 GPU，也不打包 CJK 字体。
Windows x64 release 实测（v0.2.0 阶段构建，3 次独立进程中位数，详见
[基准报告](docs/BENCHMARK.md)）：

| 场景 | 工作集 | 对比 |
|---|---|---|
| 启动空闲 | 28.8 MB | 同作者早期 Slint 版 32.2 MB |
| 连接 + 200 条日志 | 30.8 MB | Slint 38.4 MB / egui 107.9 MB（历史对照） |
| 10 msg/s 流式接收 | 30.8 MB | — |
| 1 Hz 定时发布 | 31.2 MB | — |

- exe 约 6 MB，portable zip 约 2.8 MB（当前值以 Release 资产为准）
- 空闲 CPU 接近 0%；10 msg/s 接收时最高 0.03%（按 16 逻辑核归一）
- 每连接日志默认 200 条，可在设置中调到 2000 条；单连接另设 16 MB 字节预算

同一份与 UI 无关的核心 `mqttc-core`（配置、MQTT、日志、筛选、i18n、运行时）之上，
发布版只维护 iced；egui / gpui 作为早期横向比较的实现已归档到 `archive/`，不参与构建：

| 程序 | UI 框架 | 渲染 | 工作集 | exe | 状态 |
|---|---|---|---|---|---|
| `mqttc-iced` | Iced 0.14 | tiny-skia 软件 | 28.8–31.2 MB | ≈6 MB | **发布版** |
| `mqttc-egui` | egui / eframe 0.37 | OpenGL | 96–111 MB | 8.22 MB | 已归档（`archive/egui`） |
| `mqttc-gpui` | GPUI 0.2.2 | Direct3D 11 | 47–49 MB | 9.38 MB | 已归档（`archive/gpui`） |

表中内存与体积为 v0.2.0 阶段的横向实测值，仅作历史对照。

GPUI 的差异见 [docs/PARITY.md](docs/PARITY.md)；各实现的架构、构建与测试说明见
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)；协议校验、确认状态与手动 ACK 见
[docs/PROTOCOL.md](docs/PROTOCOL.md)；完整对比数据见
[docs/BENCHMARK.md](docs/BENCHMARK.md)。

## 许可

MIT。图标资产来源见 [assets/NOTICE.md](assets/NOTICE.md)。

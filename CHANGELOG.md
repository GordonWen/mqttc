# 更新日志

本文件只保留每个版本的一句话摘要；完整明细见 `docs/release-notes/` 下对应的双语发版说明，
同一份内容也发布在 GitHub Release 上。

## 未发布

自 v1.3.0 起的改动：

- 会话进行中锁定该连接的连接设置，禁用态复选框标签同步变淡，避免运行中误改配置
- 仓库整理：egui / gpui 外壳移到 `archive/` 并退出 workspace（各自改为独立 Cargo 包），
  发版说明归入 `docs/release-notes/`，构建脚本与基准脚本改用归档路径
- `core` 死代码与可见性清理：删掉全仓库零调用点的 `startup_error()` / `sink()` /
  `manual_acks_enabled()` / `last_sent()`（配置加载失败改为在 `new()` 里直接落一条 ERR 日志，
  不再存只写字段），`apply_prefs()` / `push_log_meta()` 收回私有，`EventSink` 的方法改为
  crate 内可见（sink 只能由创建它的 `AppRuntime` 拿到）；顺带清掉 `runtime.rs` 的 3 条
  clippy 告警，iced 的最小窗口尺寸不再在 `main.rs` 里写死第二份
- iced 客户端拆分：`app.rs`（原 5261 行）里三块无状态代码外迁为独立模块——canvas 描边图标
  `icons.rs`、尺寸与文本度量 `metrics.rs`、Windows 窗口几何 `win32.rs`（仍带
  `#[cfg(windows)]`）；代码搬移与随后的 rustfmt 规范化分成两次提交，行为与测试不变
- iced 视图层拆分：四个只读页面（订阅、自动回复、发布预设、关于）连同只被它们使用的
  `reorder_controls` / `reorder_text_button` 迁进新的 `apps/iced/src/view/`，一页一个文件，
  `app.rs` 再减 601 行；状态、消息处理与运行时仍留在 `app.rs`，只把跨模块要用的 `rt` 字段
  和 `El` / `pick` / `l` / `section` / `hint` 等助手放开到 crate 内可见。搬移内容与原文逐块
  比对一致，行为与测试不变
- `core` 出站确认逻辑收拢：`pending_pub` / `queued_at` / `pub_by_pkid` / `ack_at` 四张表与两处
  超时扫描从 `runtime.rs` 移进新的 `core/src/acks.rs`，封装成 `AckTracker`——表保持私有，
  `runtime.rs` 只负责把结果写成日志行，不必为了搬代码把它们放开成 crate 可见。位置匹配、
  迟到的 packet id、超时不误伤后续行这些约束，现在由 5 个不依赖 broker 的单元测试直接覆盖
- 发送确认不再卡在「排队中」：rumqttc 收下发布请求只代表入队，报文可能因 inflight 窗口占满或
  链路停滞而始终没写出，此前这种行永远停在 `Queued`（`ack_at` 只在收到 packet id 时才写，
  `mark_acks_lost` 又只处理已拿到 id 的行）。现在 `ack_tick` 对超过 15 秒仍无 packet id 的行
  标记 `Timeout`，断链时同样把 `Queued` 归入结果未知；行仍留在匹配队列里，迟到的 id 还能绑回
  自己那一行。同时把 `docs/PROTOCOL.md` 里「FIFO 匹配可避免挂错行」的说法改成准确表述
  （`Outgoing::Publish` 只带 packet id，没有关联键，只能按位置匹配），并补 4 个回归测试
- 文档口径统一：README / ARCHITECTURE / PARITY / BENCHMARK 标明归档状态与数据采集版本，
  去掉写死的测试数量与体积数字；发布流程改成可执行清单，历史性的仓库重建操作移入附录
- 构建与发布流水线整理：工具链统一跟随 stable（去掉 CI 里会被 `rust-toolchain.toml`
  覆盖的 1.98.1 假 pin，以及从未校验过的 `rust-version`），`release.yml` 增加
  `cargo test --workspace` 兜底 job，`release` 等它通过后才发布
- 代码风格门禁：全仓库跑通 `cargo fmt`（纯排版，逐文件核对标识符序列与字符串字面量一致），
  并清掉剩余的 12 条 clippy 告警——`enumerate` / `derive(Default)` / `is_multiple_of` /
  `Vec::append` / `as_chunks` 换成惯用写法，两个配置归一化函数改收 `&mut [T]`；
  新增 `check.yml`，每次推 `main` 都跑 `fmt --check` 与
  `clippy --workspace --all-targets -- -D warnings`，用 windows + ubuntu 双 runner
  （`win32.rs` 与 `#[cfg(windows)]` 分支在 Linux 上根本不参与编译），`release.yml` 的
  兜底 job 也加上这两条；行为与测试不变
- 脚本收敛：删掉与 `package-unix.sh` 重复且从未运行过的 `build-linux.sh` /
  `build-macos.sh`；`build-windows.ps1` 只负责基准与体积构建，不再产出不是发布资产的
  portable zip；打包脚本的版本号改为从 `[workspace.package]` 段读取；根 `Cargo.toml`
  移除已无人使用的 `release-unwind`（归档的 gpui 自带该 profile）
- 新增 `docs/TODO.md`，记录「界面语言跟随系统 locale」等待办事项
- 基准脚本整理：Slint 基线三件套收进 `tools/bench/baseline/`，三份重复的 Win32 P/Invoke
  合并到新的 `tools/bench/win32.ps1`；端口统一为一套编号（1883 retained / 1884 空闲 /
  1885 流式）；`run-all.ps1` 增加 `-Reset`，先把上一轮 `summary.csv` 归档再重跑
- `external.ps1` 每轮生成的临时配置带明文密码，跑完立即删除（`-KeepConfig` 才保留），
  脚本头部同步写明这一约定
- `mqttc-test-broker` 增加 `--help`；未知参数、缺少参数值、值无法解析统一以退出码 2 报错，
  不再静默回退默认值（静默回退会让基准数据失真）
- 修掉 `run-all.ps1` 写场景夹具时带上的 UTF-8 BOM：Windows PowerShell 5.1 的
  `Set-Content -Encoding UTF8` 会写 BOM，程序解析失败后回退到内置默认连接，S3 / S4 实测的
  并不是目标 Broker；改为无 BOM 写入并实测确认（`status=Connected`、`recv=20`），
  `docs/BENCHMARK.md` 的 S3 / S4 两列同时标注为待重跑
- `run-all.ps1` / `external.ps1` 启动时同步 `[Environment]::CurrentDirectory`，
  避免从其他目录启动时 .NET 写文件与输出重定向落到错误位置
- 文档：`PROTOCOL.md` 补记 rumqttd 0.20 转发 retained 时按 QoS>0 inflight 窗口截断
  （实测 100 条）的已知限制，以及夹具为何统一用 QoS 0 订阅

## v1.3.0 — 2026-11-25

MQTT 5.0 发布属性与协议可观测性：预设发布与自动回复支持用户属性和消息过期，自动回复可
跟随 Response Topic 并回传 Correlation Data；SEND 记录跟踪确认状态（含 15 秒超时与断链
标记），连接后打印 CONNACK 能力摘要，发布 / 订阅前按 Broker 声明的能力预检；新增手动 ACK
与可选的 TLS 密钥日志，以及协议说明文档和故障注入测试服务端。

详见 [发版说明](docs/release-notes/v1.3.0.md)。

## v1.2.0 — 2026-11-23

发布与日志交互细节：发布预设改为手动排序（置顶 / 上移 / 下移 / 置底）并去掉 `pinned`
标记，发布框固定四行视口、长文本自动换行、只用 Ctrl+Enter 发布；日志详情页可切换显示
格式并分别复制 Topic / Payload / 整条消息，气泡支持右键复制，订阅筛选增加可清除的过滤
标签。核心侧完成重叠订阅去重与筛选视图的增量缓存。

详见 [发版说明](docs/release-notes/v1.2.0.md)。

## v1.1.0 — 2026-11-21

日志阅读体验与流式性能：日志列表改为窗口化（只绘制最新 80 条，配合“显示更早”与“回到
最新”），10 msg/s 流式接收的单核 CPU 从约 34% 降到 1% 以下；气泡宽度随内容自适应，会话
标题行新增收 / 发计数与清零，标题栏新增置顶图钉。另修复 U+2029 负载导致的排版崩溃等
问题，并补齐 README 与 ARCHITECTURE / PARITY / RELEASING / BENCHMARK 的英文版。

详见 [发版说明](docs/release-notes/v1.1.0.md)。

## v1.0.0 — 2026-11-21

首个稳定版：无边框窗口配自绘标题栏与缩放手柄（Windows 下按显示器工作区最大化），新增
4 档界面字号与 27 色槽的自定义配色，蓝 / 绿 / 紫皮肤重新调色；发布预设支持置顶并在放不
下时折叠为“更多预设”；TLS 信任策略明确化（关闭校验时完全忽略 CA、开启且填 CA 时只信任
该 CA，并在界面上内联显示当前策略）；启用全新的多尺寸应用图标。

详见 [发版说明](docs/release-notes/v1.0.0.md)。

## v0.2.3 — 2026-11-20

自 v0.2.2 起的改动集中在交互与协议细节：每条日志常驻「复制 / 详情」入口，断线后按
1/2/4/8/16/30 秒退避自动重连（最多 8 次，成功后恢复订阅），证书文件可拖拽导入，日志
时间精确到毫秒并追加 QoS / Retain / DUP 与 MQTT 5 属性；补齐快捷键与删除确认弹窗，
自动回复改为按序匹配并可设最小间隔；MQTT 5 支持用户属性、消息过期、No Local、
Retain As Published 与原因码日志；最小窗口降到 980×640。

详见 [发版说明](docs/release-notes/v0.2.3.md)。

## v0.2.2 — 2026-11-20

自 v0.2.1 起的改动集中在大负载与容量：文本 / JSON 预览截断为 1024 字符（Hex 512、
Base64 768），超出可展开至单条 16 KB 上限并按记录缓存渲染结果；日志可暂停接收并在恢复
时提示丢弃条数；历史上限可调至 2000 条，每条连接另设 16 MB 字节预算；导出分流为
「全部 / 筛选」，文件名带连接名与毫秒时间戳；界面卡片、字号与下拉框语言跟随统一。

详见 [发版说明](docs/release-notes/v0.2.2.md)。

## v0.2.1 — 2026-11-20

自 v0.2.0 起的改动集中在会话页整合：Windows 可执行文件内嵌应用图标，订阅 / 自动回复 /
预设收进会话页标签且只作用于当前连接，订阅面板改为全宽并显示 QoS，侧栏精简为
连接编辑 / 会话 / 设置 / 关于。

详见 [发版说明](docs/release-notes/v0.2.1.md)。

## v0.2.0 — 2026-11-20

首个公开发布版本，定位为「简单轻便易用的 MQTT 调试客户端」：多连接管理，MQTT 3.1.1 与
5.0，TLS（系统根证书 / 自定义 CA / 客户端证书 / 跳过校验），订阅与通配符筛选，
文本 / JSON / Base64 / Hex 四种格式发布与定时发布，按主题 / 关键字 / 负载自动回复，
聊天式日志（每连接 200 条环形缓冲，只保留原始字节），中英双语与 6 套皮肤；配置与导出
日志都落在可执行文件同目录，不写注册表与用户目录。同期搭好三平台便携包与 GitHub
Actions 发布流水线，并完成 iced / egui / gpui / 早期 Slint 版的横向性能对比
（数据见 [基准报告](docs/BENCHMARK.md)）。

详见 [发版说明](docs/release-notes/v0.2.0.md)。

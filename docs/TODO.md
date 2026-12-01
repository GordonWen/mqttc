# 待办

本轮仓库整理中记下、当轮没有实现的事项。做完一项就删掉一项；对外可见的改动照旧写进
`CHANGELOG.md` 的「未发布」小节。

## 界面语言跟随系统 locale

- 现状：`core/src/config.rs` 的 `default_language()` 恒为 `"zh"`，`core/src/platform.rs`
  只探测系统深色模式、没有 locale 探测；发行包还自带一份 `language: "zh"` 的
  `mqttc.json`（来自 `tools/bench/fixtures/mqttc.json`）。所以英文系统的 macOS / Linux
  用户解压后看到的仍然是中文界面，要自己去设置里切。
- 期望：首次启动（没有配置文件，或配置里缺 `language` 字段）时按系统 locale 在 zh / en
  之间选择，其余 locale 回退到 en；用户手动切换过的语言仍然持久化并优先。
- 涉及：`core/src/config.rs`（默认值与加载时的判定）、`core/src/platform.rs`（新增按平台
  的 locale 探测，与 `detect_dark()` 同样的三平台结构）、发行包默认配置。
- 备注：皮肤已经有「跟随系统」这一档，语言目前没有对应能力；两处口径值得保持一致。

## test-broker 的包描述没写全职责

- 现状：`tools/test-broker/Cargo.toml` 的 `description` 是
  “Reproducible local MQTT broker and fixture generator for benchmarks”，只提了基准夹具。
  实际上这个 crate 还承担两件事：`core/tests/broker_roundtrip.rs`、`core/tests/broker_e2e.rs`
  的内嵌 Broker，以及 `src/fault.rs` 里那个刻意不合规的故障注入服务端
  （`core/tests/fault_injection.rs` 用）。
- 期望：描述点明「基准夹具 + 集成测试 Broker + 故障注入服务端」三重身份，并注明它不是
  发布物，读者一眼能看出它只服务本仓库的测试与压测。
- 涉及：`tools/test-broker/Cargo.toml` 的 `description` 字段。文档不用改：
  `docs/PROTOCOL.md` §6 / §7 已经分别说明故障注入与本地 Broker 限制。
- 备注：这个 crate 不发布到 crates.io，改描述没有兼容风险，只是本轮按“描述与实现一致”
  的口径没顺手改，留到有下一次实质改动时一起做。

## 用修好的 run-all.ps1 重跑 S3 / S4 基准

- 现状：采集时 `run-all.ps1` 写的场景夹具带 UTF-8 BOM，程序解析失败后回退到内置默认连接
  （`127.0.0.1:1883`、订阅 `mqttc/mvp/#`）。S1 不连接不受影响，S2 恰好连到同一台带
  200 条 retained 的 Broker，S3 实测到的是 retained 突发而不是 1885 上的 10 msg/s 持续流，
  S4 也在 1883 上定时发布并顺带收下那 200 条。脚本已改为写无 BOM UTF-8，并实测确认程序
  读到了夹具（`status=Connected`、`recv=20`）。
- 期望：用修好的脚本重跑 S3 / S4（若还要 egui / gpui 对照，需先在 `archive/` 下各自构建），
  用新数据替换 `docs/BENCHMARK.md` §3 对应两列，然后删掉 §6 里那条采集缺陷说明。
- 涉及：`tools/bench/run-all.ps1`、`bench/out/summary.csv`、`docs/BENCHMARK.md`、
  `docs/BENCHMARK.en.md`。
- 备注：重跑前加 `-Reset` 把旧 `summary.csv` 归档，避免新旧数据混进同一张中位数表。

## 配置文件是否容忍 UTF-8 BOM

- 现状：`core/src/config.rs` 的 `load_from` 直接 `fs::read_to_string` + `serde_json::from_str`，
  文件开头有 BOM 就报“解析配置失败: expected value at line 1 column 1”，然后回退到默认配置。
  Windows 记事本另存为 UTF-8、`Set-Content -Encoding UTF8` 都会写出带 BOM 的文件，
  用户手改 `mqttc.json` 后很容易踩到——本次基准脚本的缺陷正是同一条路径。
- 期望（待确认）：`load_from` 读到文本后先剥掉开头的 `\u{feff}` 再解析，并补一个单元测试；
  保存路径继续写无 BOM UTF-8。
- 涉及：`core/src/config.rs`（`load_from`、`save`）与 `core` 的测试。
- 备注：这属于发布版本的行为变更，本轮仓库整理不动 `core` 代码，等确认后再做。

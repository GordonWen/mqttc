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

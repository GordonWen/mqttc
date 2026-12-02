# 待办

本轮仓库整理中记下、当轮没有实现的事项。做完一项就删掉一项；对外可见的改动照旧写进
`CHANGELOG.md` 的「未发布」小节。

## 配置文件是否容忍 UTF-8 BOM

- 现状：`core/src/config.rs` 的 `load_from` 直接 `fs::read_to_string` + `serde_json::from_str`，
  文件开头有 BOM 就报“解析配置失败: expected value at line 1 column 1”，然后回退到默认配置。
  Windows 记事本另存为 UTF-8、`Set-Content -Encoding UTF8` 都会写出带 BOM 的文件，
  用户手改 `mqttc.json` 后很容易踩到——本次基准脚本的缺陷正是同一条路径。
- 期望（待确认）：`load_from` 读到文本后先剥掉开头的 `\u{feff}` 再解析，并补一个单元测试；
  保存路径继续写无 BOM UTF-8。
- 涉及：`core/src/config.rs`（`load_from`、`save`）与 `core` 的测试。
- 备注：这属于发布版本的行为变更，本轮仓库整理不动 `core` 代码，等确认后再做。

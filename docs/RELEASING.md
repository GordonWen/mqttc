# 发布流程（维护者）

简体中文 | [English](RELEASING.en.md)

本文记录如何发布新版本到 GitHub。正式发布版本为 **iced 版**（打包后命名为 `mqttc`）；
egui / gpui 已归档到 `archive/`，不参与构建与发布。

GitHub 端的一次性设置与首次仓库重建分别见文末附录 A / 附录 B，两者均已于 2026-11-20
完成，正常发版不需要再执行。

## 1. 发布新版本

1. 更新版本号与相关文档：

   - `Cargo.toml` 的 `version`（工作区级）；
   - `CHANGELOG.md`：把顶部「未发布」小节改名为本次版本号与日期，摘要与发版说明保持一致，
     并补上指向 `docs/release-notes/v<version>.md` 的链接；
   - `README.md` / `README.en.md` 下载表中的三个资产文件名（`mqttc-v<version>-...`）；
   - 新建 `docs/release-notes/v<version>.md`，格式参照最近一版：中文在前，`---` 分隔，
     英文在后，文件顶部放 `[中文](#中文) | [English](#english)` 导航。

2. 本地跑门禁并打包 Windows：

   ```powershell
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   powershell -ExecutionPolicy Bypass -File scripts\release-windows.ps1
   ```

   前两条与 `.github/workflows/check.yml` 的门禁完全一致，在本机（Windows）跑才能覆盖
   `apps/iced/src/win32.rs` 与 `#[cfg(windows)]` 分支——CI 的 Linux runner 看不到它们。

   反过来是更容易踩的一半：本机 clippy **完全覆盖不到 `#[cfg(not(windows))]` 分支**，那部分
   只有 CI 的 ubuntu runner 会编译。v1.4.0 就因此漏掉两条告警（`app.rs` 中未使用的闭包参数
   与冗余闭包），直到 `check.yml` 首次实跑才暴露。补装 `x86_64-unknown-linux-gnu` target
   也不够——`ring` 的 build script 需要 `x86_64-linux-gnu-gcc`，Windows 上没有交叉 C 工具链
   时会直接失败。所以改动非 Windows 分支后，以推 `main` 触发的 `check.yml` 结果为准；本机
   clippy 通过不代表 CI 会通过。

   `cargo test --workspace` 覆盖 `mqttc-core` 单元测试、三个集成套件
   （`broker_e2e` / `broker_roundtrip` / `fault_injection`，使用 `tools/test-broker`
   内嵌的 rumqttd，不依赖公网服务）与 `mqttc-iced` 的页面构建冒烟；TLS 用例需要证书，
   默认 `#[ignore]`。

   产物：`dist\release\mqttc-v<version>-windows-x64.zip` 与 `.sha256`。

3. 提交、打 tag、推送。发版说明必须包含在这一提交里，否则会漏到下一个版本；
   按文件添加而不是 `git add -A`，先确认没有夹带无关改动：

   ```powershell
   git status
   git add Cargo.toml Cargo.lock CHANGELOG.md README.md README.en.md `
     docs\release-notes\v<version>.md
   git commit -m "mqttc <version>: <一句话英文摘要>"
   git tag -a v<version> -m "mqttc <version>"
   git push origin main
   git push origin v<version>
   ```

   提交主题与 tag 形态沿用 v1.0.0 以来的惯例：主题是 `mqttc <version>: <摘要>`
   （不是 `release: v<version>`），tag 是**附注 tag**、消息为 `mqttc <version>`。
   上面 `git add` 的文件清单只是最小集合——本次改动若还碰了 `docs/BENCHMARK.md`
   之类的文档，一并加进来，但不要用 `git add -A`。

4. `.github/workflows/release.yml` 自动构建：

   - `test`：在 `ubuntu-22.04` 上依次跑 `cargo fmt --all --check`、
     `cargo clippy --workspace --all-targets -- -D warnings` 和 `cargo test --workspace`，
     与构建 job 并行；这是第 2 步本地门禁的兜底，`release` job 要等它通过。
     （`check.yml` 在每次推 `main` 时跑同样的门禁，这里是发布路径的独立副本，
     直接推 tag 绕过 `main` 也拦得住。）
   - Linux x64：`ubuntu-22.04` → `mqttc-v<version>-linux-x64.tar.gz`
   - macOS universal（arm64 + x64）：`macos-15` / `macos-15-intel` 分别构建后 `lipo` 合并
     → `mqttc-v<version>-macos-universal.zip`（内含 `mqttc.app`）
   - `release` job 在 `test`、`linux-x64`、`macos-universal` 都通过后创建 GitHub Release，
     并上传两个产物与 `SHA256SUMS.txt`。

   工具链跟随 stable：`rust-toolchain.toml` 只写 `channel = "stable"`，workflow 不再固定
   具体版本（目录级 toolchain 文件会覆盖 CI 里的 `rustup default`，pin 只会看起来生效）。

   用 `gh run watch` 或 Actions 页面确认通过。

5. 上传 Windows 产物，并把它的哈希并入汇总文件：

   ```powershell
   gh release upload v<version> dist\release\mqttc-v<version>-windows-x64.zip `
     dist\release\mqttc-v<version>-windows-x64.zip.sha256 --clobber

   $tmp = Join-Path $env:TEMP "SHA256SUMS.txt"
   gh release download v<version> -p SHA256SUMS.txt -O $tmp --clobber
   Get-Content dist\release\mqttc-v<version>-windows-x64.zip.sha256 |
     Add-Content $tmp
   gh release upload v<version> $tmp --clobber
   ```

6. 用第 1 步写好的双语说明替换 CI 生成的占位正文：

   ```powershell
   gh release edit v<version> --title "mqttc v<version>" `
     --notes-file docs\release-notes\v<version>.md
   ```

   Release 标题固定为 `mqttc v<version>`，不添加“ — 简单轻便的 MQTT 调试客户端”等副标题。
   CI 通过 `--generate-notes` 创建的正文只是临时占位，发布前必须替换。

7. 发布后核对 Release 页面：三个平台的产物、各自的 `.sha256`，以及合并后的
   `SHA256SUMS.txt`（应包含 Windows 那一行）。

## 2. 产物与兼容性

| 平台 | 产物 | 运行要求 |
|---|---|---|
| Windows x64 | zip（`mqttc.exe` + `mqttc.json` + READ-ME） | Win10 1809+ / Win11；VC++ 运行库 |
| Linux x64 | tar.gz（`mqttc/`） | glibc 2.35+；libxkbcommon、Wayland/X11、fontconfig；包内含 `.desktop` + hicolor 图标 + 可选 `install.sh` |
| macOS universal | zip（`mqttc.app`） | macOS 11+；未签名，首次右键→打开 |

- Linux 在 Ubuntu 22.04 上构建，以兼容较老的 glibc。
- macOS 未签名、未公证；如用户遇到 Gatekeeper 拦截，执行
  `xattr -dr com.apple.quarantine mqttc.app`。
- 每个资产都有独立的 `.sha256`，Release 另有合并的 `SHA256SUMS.txt`。

## 3. 回滚

- 发布错误时可 `gh release delete v<version> -y --cleanup-tag` 后重新打 tag。
- 工作流失败不会影响已推送的代码；修复后可用
  `gh workflow run release.yml -f tag=v<version>` 重跑。
- 旧仓库（v0.1.1 及更早）的完整 mirror 备份未完成，如需那些版本，见附录 B 的说明。

## 附录 A：GitHub 端一次性设置

**状态：2026-11-20 已完成。仅在更换仓库或更换机器时需要重做。**

本机：

```powershell
winget install GitHub.cli        # 如尚未安装
gh auth login                    # 浏览器授权，不要把 token 写进任何文件
gh auth status
```

GitHub 仓库 `GordonWen/mqttc`：

1. Settings → Actions → General：启用 Actions；Workflow permissions 选择
   **Read and write permissions**（工作流内也声明了 `permissions: contents: write`）。
2. Settings → General → Default branch 设为 `main`。
3. 仓库描述：`A lightweight, cross-platform MQTT debugging client for Windows, Linux and macOS`。
   Topics：`mqtt`、`mqtt-client`、`rust`、`iced`、`portable`、`desktop`。
4. 未签名构建不需要任何 secret；后续做 macOS 签名/公证时再加 Apple 相关 secrets。

## 附录 B：首次仓库重建（历史操作，切勿重跑）

**状态：2026-11-20 已完成。以下操作不可逆——会丢弃现有 git 历史，并删除远端全部
Release 与 tag。正常发版绝对不要执行；此处仅作历史记录保留。**

当时的做法，按顺序是：

1. 尝试镜像备份旧仓库（`git clone --mirror` 到仓库外的目录）。因旧仓库约 172 MB、
   GitHub 下载持续超时，该备份**未完成**；v0.1.1 的源码与二进制完整保留在本地
   `参考实现/` 目录（已被 `.gitignore` 忽略）。
2. 如 `main` 有分支保护，临时允许 force-push。
3. 在工作区丢弃旧历史、重建首个提交，并 force-push 到 `origin/main`
   （首个提交为 `mqttc 0.2.0: lightweight portable MQTT debug client (iced)`）。
4. 删除远端旧分支、旧 tag 与旧 Release（`gh release delete ... --cleanup-tag`，
   孤立 tag 用 `git push origin :refs/tags/<tag>` 清理）。
5. 恢复分支保护。

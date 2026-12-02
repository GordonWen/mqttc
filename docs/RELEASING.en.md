# Release process (maintainers)

[简体中文](RELEASING.md) | English

This document describes how to publish a new version to GitHub. The official release is
the **iced build** (packaged as `mqttc`); egui and gpui are archived under `archive/` and
take no part in building or releasing.

The one-time GitHub setup and the first repository rebuild are in Appendix A and Appendix B
at the end. Both were completed on 2026-11-20 and are not part of a normal release.

## 1. Releasing a new version

1. Bump the version and update the related documents:

   - `version` in `Cargo.toml` (workspace level);
   - `CHANGELOG.md`: rename the leading "未发布" (unreleased) section to this version and
     date, keep its summary consistent with the release notes, and add the link to
     `docs/release-notes/v<version>.md`;
   - the three asset file names in the download tables of `README.md` / `README.en.md`
     (`mqttc-v<version>-...`);
   - create `docs/release-notes/v<version>.md`, following the most recent one: Chinese
     first, then `---`, then English, with `[中文](#中文) | [English](#english)` navigation
     at the top.

2. Run the gates and package Windows locally:

   ```powershell
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   powershell -ExecutionPolicy Bypass -File scripts\release-windows.ps1
   ```

   The first two are exactly the `.github/workflows/check.yml` gates. They have to run on
   this machine (Windows) to cover `apps/iced/src/win32.rs` and the `#[cfg(windows)]`
   branches — the Linux CI runners never see them.

   The other half is the easier trap: a local clippy run covers **none** of the
   `#[cfg(not(windows))]` branches — only the ubuntu CI runner compiles them. v1.4.0 carried
   two such warnings (an unused closure parameter and a redundant closure in `app.rs`) until
   the first `check.yml` run exposed them. Adding the `x86_64-unknown-linux-gnu` target does
   not help either: `ring`'s build script needs `x86_64-linux-gnu-gcc` and fails outright on
   Windows without a cross C toolchain. After touching a non-Windows branch, trust the
   `check.yml` run triggered by pushing `main`; a clean local clippy does not mean CI passes.

   `cargo test --workspace` covers the `mqttc-core` unit tests, the three integration
   suites (`broker_e2e` / `broker_roundtrip` / `fault_injection`, which use the rumqttd
   broker embedded in `tools/test-broker` and never depend on public services) and the
   `mqttc-iced` page-build smoke tests. The TLS case needs certificates and is `#[ignore]`
   by default.

   Artifacts: `dist\release\mqttc-v<version>-windows-x64.zip` and `.sha256`.

3. Commit, tag and push. The release notes must be part of this commit, or they slip into
   the next release; add files explicitly instead of `git add -A` and check first that
   nothing unrelated is included:

   ```powershell
   git status
   git add Cargo.toml Cargo.lock CHANGELOG.md README.md README.en.md `
     docs\release-notes\v<version>.md
   git commit -m "mqttc <version>: <one-line English summary>"
   git tag -a v<version> -m "mqttc <version>"
   git push origin main
   git push origin v<version>
   ```

   The subject line and the tag form follow the convention used since v1.0.0: the subject is
   `mqttc <version>: <summary>` (not `release: v<version>`), and the tag is an **annotated**
   tag whose message is `mqttc <version>`. The `git add` list above is only the minimum — if
   this release also touched a doc such as `docs/BENCHMARK.md`, add that too, but still avoid
   `git add -A`.

4. `.github/workflows/release.yml` builds automatically:

   - `test`: runs `cargo fmt --all --check`, then
     `cargo clippy --workspace --all-targets -- -D warnings`, then
     `cargo test --workspace` on `ubuntu-22.04`, in parallel with the build jobs. It is the
     safety net for the local gates in step 2, and the `release` job waits for it.
     (`check.yml` runs the same gates on every push to `main`; this copy is independent of
     that path, so it still catches a tag pushed without going through `main`.)
   - Linux x64: `ubuntu-22.04` → `mqttc-v<version>-linux-x64.tar.gz`
   - macOS universal (arm64 + x64): `macos-15` / `macos-15-intel` build separately, then
     `lipo` merges them → `mqttc-v<version>-macos-universal.zip` (contains `mqttc.app`)
   - The `release` job runs once `test`, `linux-x64` and `macos-universal` all pass: it
     creates the GitHub Release and uploads both artifacts plus `SHA256SUMS.txt`.

   The toolchain tracks stable: `rust-toolchain.toml` only sets `channel = "stable"` and the
   workflow pins no version. A directory-level toolchain file overrides whatever
   `rustup default` CI sets, so a pin there would only look effective.

   Confirm success with `gh run watch` or the Actions page.

5. Upload the Windows artifact and merge its hash into the summary file:

   ```powershell
   gh release upload v<version> dist\release\mqttc-v<version>-windows-x64.zip `
     dist\release\mqttc-v<version>-windows-x64.zip.sha256 --clobber

   $tmp = Join-Path $env:TEMP "SHA256SUMS.txt"
   gh release download v<version> -p SHA256SUMS.txt -O $tmp --clobber
   Get-Content dist\release\mqttc-v<version>-windows-x64.zip.sha256 |
     Add-Content $tmp
   gh release upload v<version> $tmp --clobber
   ```

6. Replace the placeholder body generated by CI with the bilingual notes written in step 1:

   ```powershell
   gh release edit v<version> --title "mqttc v<version>" `
     --notes-file docs\release-notes\v<version>.md
   ```

   The release title is always `mqttc v<version>`; do not add a subtitle such as
   “ — 简单轻便的 MQTT 调试客户端”. The `--generate-notes` body created by CI is only a
   temporary placeholder and must be replaced before publishing.

7. After publishing, check the Release page: the artifacts for all three platforms, their
   individual `.sha256` files, and the merged `SHA256SUMS.txt` (which must contain the
   Windows line).

## 2. Artifacts and compatibility

| Platform | Artifact | Requirements |
|---|---|---|
| Windows x64 | zip (`mqttc.exe` + `mqttc.json` + READ-ME) | Win10 1809+ / Win11; VC++ runtime |
| Linux x64 | tar.gz (`mqttc/`) | glibc 2.35+; libxkbcommon, Wayland/X11, fontconfig; includes `.desktop` + hicolor icons + optional `install.sh` |
| macOS universal | zip (`mqttc.app`) | macOS 11+; unsigned, first launch via right-click → Open |

- Linux is built on Ubuntu 22.04 for compatibility with older glibc.
- macOS builds are unsigned and not notarized. If Gatekeeper blocks the app, run
  `xattr -dr com.apple.quarantine mqttc.app`.
- Each asset has its own `.sha256`, and the Release also provides a merged
  `SHA256SUMS.txt`.

## 3. Rollback

- If a release is wrong, run `gh release delete v<version> -y --cleanup-tag` and re-tag.
- A workflow failure does not affect pushed code; after fixing it, rerun with
  `gh workflow run release.yml -f tag=v<version>`.
- The full mirror backup of the old repository (v0.1.1 and earlier) was never completed;
  see Appendix B for what is available.

## Appendix A: One-time GitHub setup

**Status: completed on 2026-11-20. Redo this only when switching repositories or
machines.**

Local machine:

```powershell
winget install GitHub.cli        # if not installed
gh auth login                    # browser authorization; never write the token to any file
gh auth status
```

GitHub repository `GordonWen/mqttc`:

1. Settings → Actions → General: enable Actions; set Workflow permissions to
   **Read and write permissions** (the workflow also declares `permissions: contents: write`).
2. Settings → General → Default branch: set to `main`.
3. Repository description:
   `A lightweight, cross-platform MQTT debugging client for Windows, Linux and macOS`.
   Topics: `mqtt`, `mqtt-client`, `rust`, `iced`, `portable`, `desktop`.
4. Unsigned builds need no secrets; add Apple-related secrets later if macOS
   signing/notarization is introduced.

## Appendix B: The first repository rebuild (historical, never rerun)

**Status: completed on 2026-11-20. These operations are irreversible — they discard the
existing git history and delete every Release and tag on the remote. Never run them as part
of a normal release; they are kept here only as a historical record.**

What was done at the time, in order:

1. Attempted a mirror backup of the old repository (`git clone --mirror` into a directory
   outside the repo). Because the old repository was about 172 MB and GitHub downloads kept
   timing out, that backup **never completed**. The v0.1.1 source and binaries are fully
   preserved in the local `参考实现/` directory (ignored by `.gitignore`).
2. Temporarily allowed force-push if `main` was protected.
3. Discarded the old history in the workspace, created a fresh initial commit and
   force-pushed it to `origin/main` (the initial commit was
   `mqttc 0.2.0: lightweight portable MQTT debug client (iced)`).
4. Deleted the old remote branches, tags and Releases
   (`gh release delete ... --cleanup-tag`; orphan tags via
   `git push origin :refs/tags/<tag>`).
5. Restored branch protection.

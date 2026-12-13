# 发布新版本

每个版本都有唯一版本号（语义化版本 `主.次.修订`），macOS（Apple 芯片 / Intel）和 Windows 安装包永久保留在本仓库（公开）的
[Releases](https://github.com/jonasjiang8972-netizen/meeting-recorder-ai/releases)。

## 一次性准备

应用内更新的签名私钥按“密钥编号”存成 Actions secret：k1 存 `TAURI_SIGNING_PRIVATE_KEY_K1`，k2 存 `TAURI_SIGNING_PRIVATE_KEY_K2`，以此类推（无密码）。
公钥记在 `src-tauri/updater-keys.json`，由 `node scripts/updater-keys.mjs apply` 写进 `tauri.conf.json`。
**私钥要另外备份。** 丢了当前私钥，已安装的用户就收不到自动更新，只能手动下载安装一次新版本。
发布用 Actions 自带的 `GITHUB_TOKEN`，不需要别的 token。

## 每次发布

```bash
node scripts/version.mjs set 0.2.0     # 同步改 Cargo.toml / tauri.conf.json / package.json，CHANGELOG 加新段
# 编辑 CHANGELOG.md 的 [0.2.0] 段落，提交
git tag v0.2.0 && git push origin main v0.2.0
```

不方便推 tag 时：提交推到 main 后，在 [Actions → Release](https://github.com/jonasjiang8972-netizen/meeting-recorder-ai/actions/workflows/release.yml)
点 Run workflow（分支选 main），流程会自己创建 tag `v<版本号>`。

`.github/workflows/release.yml` 会：

1. 检查 tag、三个版本号、CHANGELOG 一致；该版本已发布过则拒绝（版本不覆盖）。
2. 建草稿 Release，并行构建 macOS arm64、macOS x64、Windows x64。
3. 上传 `.dmg`、`.app.tar.gz`、`-setup.exe`、`.msi` 及其 `.sig` 签名。
4. 全部成功后生成 `latest-k<编号>.json` 并正式发布，同时把旧编号的清单带到新版本里；任一失败则删除草稿，已发布的旧版本不受影响。

应用启动时（可在设置中关闭）和点“检查更新”时读取
`releases/latest/download/latest-k<本版本信任的编号>.json`，用内置公钥校验签名后下载安装；正在录音时不会安装。

## 密钥轮换

每个安装版本内置它信任的密钥编号和公钥（`updater-keys.json` 的 `trusted`），只接受这把密钥签名的更新。换密钥（例如 k1 → k2）：

1. 生成新密钥：`npx @tauri-apps/cli signer generate --ci -p "" -w k2.key`，私钥存为 secret `TAURI_SIGNING_PRIVATE_KEY_K2`。
2. `node scripts/updater-keys.mjs set-key 2 "$(cat k2.key.pub)"`，再 `node scripts/updater-keys.mjs rotate 2`。
   这一版是**过渡版本**：内置 k2 公钥，但用 k1 签名，发布为 `latest-k1.json`。改版本号、写 CHANGELOG、打 tag 发布。
3. `node scripts/updater-keys.mjs finish`，再发下一个版本：用 k2 签名，发布为 `latest-k2.json`。过渡版本发布后尽快发这一版。

老用户（信任 k1）读 `latest-k1.json` 升到过渡版本，之后信任 k2，读 `latest-k2.json` 继续升到最新版，全程自动。
以后每次发版都会把 `latest-k1.json` 带上，所以很久没打开过应用的老用户也能先到过渡版本再到最新版。
旧私钥泄露也按这个流程换；旧私钥丢失则无法签过渡版本，老用户需要手动装一次新版本。

## 用户数据

程序安装目录和用户数据目录分开（macOS `~/Library/Application Support/ai.meetingrecorder.desktop`，Windows `%APPDATA%\ai.meetingrecorder.desktop`），
更新只替换程序。数据库用 `PRAGMA user_version` 记录结构版本：新版本需要升级结构时，先把旧库备份到 `backups/meetings-v{旧版本}-{时间}.db` 再迁移；
数据库比程序新（装回旧版本）时拒绝打开而不是改坏数据。改表结构的版本：把 `crates/core/src/db.rs` 的 `SCHEMA_VERSION` 加 1，并在 `MIGRATIONS` 末尾追加一步，已发布的步骤不改。

## 回退到旧版本

在 Releases 页下载旧版本安装包直接安装即可。如果新版本已升级过数据库结构，旧版本会提示数据库过新：
从 `backups/` 把对应备份复制回 `meetings.db` 再打开（备份之后的新会议需重新导入）。

## 尚未具备

- macOS 没有 Developer ID 签名与公证（目前是 ad-hoc 签名）：首次打开需在“系统设置 → 隐私与安全性”点“仍要打开”。
- Windows 没有代码签名证书：SmartScreen 会提示“未知发布者”，点“更多信息 → 仍要运行”。
  两者都需要付费证书，拿到后在 release.yml 加对应 secret 即可，流程不变。

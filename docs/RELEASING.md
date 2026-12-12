# 发布新版本

每个版本都有唯一版本号（语义化版本 `主.次.修订`），macOS（Apple 芯片 / Intel）和 Windows 安装包永久保留在公开仓库
[meeting-recorder-ai-releases](https://github.com/jonasjiang8972-netizen/meeting-recorder-ai-releases/releases)，代码仓库保持私有。

## 一次性准备

1. 公开仓库 `meeting-recorder-ai-releases`（可以是空的，首次发布会自动写入 README）。
2. 代码仓库 Settings → Secrets and variables → Actions 中两个 secret：
   - `RELEASE_TOKEN`：fine-grained token，只授权 `meeting-recorder-ai-releases`，Contents: Read and write。
   - `TAURI_SIGNING_PRIVATE_KEY`：应用内更新的签名私钥（无密码）。公钥已写在 `src-tauri/tauri.conf.json`。
     **私钥丢失后，已安装的版本将无法再自动更新**（只能手动下载安装一次新版本），请另外备份。
3. 可选：仓库变量 `RELEASE_REPO` 改发布仓库（默认 `<owner>/meeting-recorder-ai-releases`）。

## 每次发布

```bash
node scripts/version.mjs set 0.2.0     # 同步改 Cargo.toml / tauri.conf.json / package.json，CHANGELOG 加新段
# 编辑 CHANGELOG.md 的 [0.2.0] 段落，提交
git tag v0.2.0 && git push origin main v0.2.0
```

`.github/workflows/release.yml` 会：

1. 检查 tag、三个版本号、CHANGELOG 一致；该版本已发布过则拒绝（版本不覆盖）。
2. 在发布仓库建草稿 Release，并行构建 macOS arm64、macOS x64、Windows x64。
3. 上传 `.dmg`、`.app.tar.gz`、`-setup.exe`、`.msi` 及其 `.sig` 签名。
4. 全部成功后生成 `latest.json` 并正式发布；任一失败则删除草稿，已发布的旧版本不受影响。

应用启动时（可在设置中关闭）和点“检查更新”时读取
`releases/latest/download/latest.json`，校验签名后下载安装；正在录音时不会安装。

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

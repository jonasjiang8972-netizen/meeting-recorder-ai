# Meeting Recorder AI（AI 会议纪要助手）

桌面端会议录音与纪要工具：本地双轨录音、本地多语种转写、用户自带 Key 的云端精修与纪要，以及无网络、无 Key 时的本地规则分析。按 PRD 的 MVP 范围实现，并已把亚太语言包（亚洲扩展包、南亚包）纳入 MVP。

技术栈：Tauri 2 + Rust + sherpa-onnx 2.0.4（官方 Rust 绑定）+ React/TypeScript + SQLite。

## 目录

| 路径 | 内容 |
| --- | --- |
| `crates/core` (`mra-core`) | 与平台无关的核心：SQLite 存储、行业词库、分块、补丁式精修校验、纪要 Map/Reduce 与出处校验、脱敏、离线规则分析、语言包目录与按语种路由、Markdown/Docx 导出、任务流水线（断点续跑、不重复计费） |
| `crates/asr` (`mra-asr`) | 本地识别：Silero VAD、Whisper 语种识别、按语言包分派到 SenseVoice / Qwen3-ASR-0.6B / Omnilingual CTC 300M；WAV 读取与离线切段 |
| `src-tauri` | 桌面应用：双轨采集（macOS Core Audio Process Tap、Windows WASAPI 回环、麦克风）、录音线程与对齐、模型下载（断点续传、SHA-256、国内镜像）、系统钥匙串、托盘与全局快捷键、Tauri 命令 |
| `src-tauri/macos/ProcessTap.swift` | macOS 14.2+ 系统声音采集桥接（构建时由 `build.rs` 用 swiftc 编译） |
| `ui` | React 界面：首次引导、录音、会议列表与详情（纪要/逐字稿/分析）、词库、设置 |
| `crates/server` (`mra-server`) | 自托管 Web 版：浏览器录音/上传，服务器转写、说话人分离（含男女声）、BYOK 纪要；Docker Compose 部署，1 核 2 GB 可跑。见 [deploy/README.md](deploy/README.md) |
| `resources` | 语言包目录 `langpacks.json`、内置行业词库种子 `domains.json`、纪要模板 `templates.json` |

## 开发

前置：Rust 1.85+、Node 22 + pnpm 10；macOS 需 Xcode 命令行工具（编译 Swift 桥接）；Linux 只用于跑测试和开发（不支持系统声音采集）。

```bash
pnpm install
cargo test --workspace     # 单元测试（不需要声卡和模型）
pnpm tauri dev             # 启动桌面应用
node scripts/sidecar.mjs    # 编译本地小模型的辅助程序
pnpm tauri build --config src-tauri/tauri.sidecar.json   # 打包 dmg / msi / nsis
```

`sherpa-onnx-sys` 构建时会从 GitHub Releases 下载预编译静态库。网络受限时先手动下载对应的 `sherpa-onnx-v2.0.4-<平台>-static-lib.tar.bz2`，再设置 `SHERPA_ONNX_ARCHIVE_DIR=<所在目录>`。

### 用真实模型测试识别

```bash
# 模型目录结构与应用下载后的结构一致（见 resources/langpacks.json）
cargo run --release -p meeting-recorder-ai --example asr_smoke -- <models_dir> a.wav b.wav
```

## 安装与更新

下载安装包：[全部版本](https://github.com/jonasjiang8972-netizen/meeting-recorder-ai/releases)（macOS 14.2+ 的 `.dmg`，Windows 的 `-setup.exe` 或 `.msi`）。
每个版本都保留，可随时装回旧版本。应用内“设置 → 版本与更新”可检查并安装新版本，会议和设置不受影响。
发布流程见 [docs/RELEASING.md](docs/RELEASING.md)，变更见 [CHANGELOG.md](CHANGELOG.md)。

## 数据与隐私

- 会议数据只在本机：`<应用数据目录>/meetings.db` 与 `meetings/<日期_主题_id>/`（`mic.wav`、`system.wav`、`transcript.txt`、`minutes.md`、`minutes.docx`）。
- 每场会议独立的“仅本地 / 允许上云”开关；“仅本地”时不会发起任何模型调用（有单元测试覆盖）。
- 上云只发文字，不发音频；发送前替换电话、邮箱、金额和用户自定义的敏感词，返回后在本地还原。
- API Key 存在系统钥匙串，界面只显示末 4 位。

## 状态

完成情况、与 PRD 的差异和已知问题见 [docs/STATUS.md](docs/STATUS.md)。

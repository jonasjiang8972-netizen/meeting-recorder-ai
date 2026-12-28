# MVP 实现状态

对照产品 PRD 第 3、5 节的 MVP 范围。“已验证”指在 Linux 容器里跑过单元测试或真实模型；macOS 与 Windows 的录音路径已写好但还没有在真机上跑过。

## 已实现

| 模块 | 功能 | 验证情况 |
| --- | --- | --- |
| 录音 | F-01 一键录音（按钮、托盘、⌘/Ctrl+Shift+R）；F-02 双轨分别存盘，缺口补静音保持对齐；F-03 默认设备变化时 0.5 秒轮询重建；F-04 首次录音告知与可复制话术；F-05 每 10 秒落盘，崩溃后重启从最后一句续转；F-06 两轨互相关检测外放 | 编译通过、对齐与回声算法有单测；真机未测 |
| 系统声音 | macOS 14.2+ Core Audio Process Tap（排除自身进程）；Windows WASAPI 回环 | CI 中 macOS（arm64、x64）和 Windows 编译打包通过；未在真机录音测试 |
| 本地转写 | F-10 录音中按语音段出草稿；F-11 离线可用；F-12 点句回放；F-13 每段先语种识别再分派引擎，可锁定主语种；F-14 我/对方标签 | 真实模型已测，见下文 |
| 语言包（已提前到 MVP） | 核心包 SenseVoice、亚洲扩展包 Qwen3-ASR-0.6B、南亚/长尾包 Omnilingual CTC 300M、Whisper-tiny 语种识别；按需下载、删除、断点续传、国内镜像回退；覆盖率显示（达标 / 可用） | 路由已用真实模型测过 |
| 词库与模板 | F-20 三套内置行业配置（种子词条）；F-21 txt/csv 导入（1 万条 < 5 秒，有单测）；F-22 四个模板，会后切换可重新生成 | 单测 |
| 云端 | F-30 自带 Key、按地区预设、连接测试；F-31 补丁式纠错、高亮、逐条撤销与全部撤销；F-32 摘要/决策/待办/风险/未决问题，每条可跳转出处；F-33 分块并发、断点续跑、已完成块不重复计费；F-34 上云开关、脱敏、发送前预览；F-35 用量与费用估算 | 用模拟模型服务的单测覆盖；未接真实服务商 |
| 交付 | F-40 纪要卡片、可勾选待办、一键复制；F-41 Markdown/Docx 导出，归档按“日期_主题”；F-44 会议列表；F-46 一键删除 | 单测 + 应用在 Xvfb 下启动成功 |
| 离线分析 | 关键词、发言占比、章节、待办候选（中日英句式）、问题列表、决策和风险候选；无网络无 Key 时自动出结果 | 单测 |

## 归档与卡死（PRD 5.12 S8–S10，issue #5）

- `scripts/windows-archive-check.ps1` 在 CI 的 Windows 机器上启动打包好的程序，让会议分别在最小化和前台时完成归档，检查文件、窗口响应和日志。
- 真实录音后最小化、再恢复并开始下一次录音，未在真机上验证。

## 真实模型测试结果（Linux x64，sherpa-onnx 2.0.4）

| 测试音频 | 识别语种 | 引擎 | 结果 |
| --- | --- | --- | --- |
| zh / ja / en / ko / 粤语 | zh / ja / en / ko / yue | SenseVoice | 完整正确 |
| 印尼语 | id | Qwen3-ASR-0.6B | 正确 |
| 菲律宾语 | fil | Qwen3-ASR-0.6B | 正确 |
| 泰米尔语 | ta | Omnilingual CTC | 基本正确 |
| 印地语 | 误判为 ur | Omnilingual CTC | 文字混入乌尔都字母，见已知问题 |

## 与 PRD 的差异

- 归档音频暂存为 16 kHz 16-bit WAV（约 115 MB/小时/轨），PRD 要求 Opus 32 kbps，待补编码。
- 内置词库只有 36 条种子词条（带来源网址），PRD 要求每套中日文各 ≥300 条。
- 中文拼音、日文假名的同音模糊匹配暂用二字重合近似。
- 全文搜索暂用 LIKE，未用 FTS5 MATCH 排序。
- 未做：远程配置下发、数据库 SQLCipher 加密、签名公证、企业 policy.json、云端语音识别兜底（Azure）。

## 桌面版同步（v0.2.0，PRD 5.11）

- 共享核心：`crates/core` 的 ai / insight / translate / storage / store 与网页版同一份代码；说话人分离在 `crates/asr/src/diarize.rs`
- 桌面命令在 `src-tauri/src/ai_cmds.rs`、`speakers.rs`（说话人模型下载与会后分离）、`live.rs`（实时字幕保存与翻译）
- 界面：会议详情新增“AI 处理 / 翻译 / 实时字幕”页签和说话人卡片，新增“跨会议汇总”“AI 用量”页，设置里新增说话人模型
- 未在真机上验证：说话人分离在 macOS / Windows 的速度和内存、实时翻译的延迟；界面只做了编译检查

## V1（v0.3.0，PRD 5.13）

| 项 | 代码 | 验证情况 |
| --- | --- | --- |
| 跨会议认人 | `crates/core/src/voiceprint.rs`、`src-tauri/src/voices.rs` | 单测；一段四人中文录音上同一人片段得分 0.47–0.78，不同人最高 0.23，混有两人声音的片段 0.50；阈值取 0.50。PRD 的准确率（≥90%）和误认率（≤2%）要用真实多场会议验证 |
| 本地小模型纪要 | `crates/local-llm`（llama.cpp）、`crates/core/src/local_minutes.rs`、`src-tauri/src/local_ai.rs` | 单测；模型在独立程序 `mra-local-llm` 里运行。真实模型的质量、速度和内存未测 |
| PDF 导出 | `crates/pdf` | 单测；中日韩英文字可提取。使用系统字体 |
| 发送纪要 | `crates/core/src/push.rs`、`src-tauri/src/push_cmds.rs` | 签名、分段、重试、拒发“仅本地”有单测；没有向真实的群或邮箱发过 |
| 导入音视频 | `crates/media`、`src-tauri/src/import.rs` | 解码有单测（mp3 / m4a / flac / ogg / mp4）；用真实语音模型导入过 2 小时 m4a，约 8 分钟转写完，内存峰值约 450 MB（Linux 4 核） |
| 词库自学习、合并说话人、录音清理 | `commands.rs`、`ai_cmds.rs`、`cleanup.rs` | 单测 |
| 字幕悬浮窗 | `src-tauri/src/overlay.rs`、`ui/src/Overlay.tsx` | Linux 真实程序里能打开、置顶并收到字幕；macOS / Windows 的置顶、透明和 CPU 占用（≤5%）未在真机测 |
| 搜索 | `Db::search` | 1,000 场一小时会议，最慢 44 毫秒（Linux） |

本地小模型在 x86 上需要支持 AVX2 的处理器；不支持时设置页会说明，并继续使用规则版分析。

## 网页版同步（PRD 5.15 / 架构 4.16）

| 项 | 代码 | 验证情况 |
| --- | --- | --- |
| 跨会议认人 | `crates/server/src/voices.rs`、`jobs.rs` | 真实模型：从 56 秒四人录音前 20 秒记住的人，在后 36 秒里被认出（得分 0.76），没有认错的人；重新转写整段时 4 人记住 2 人，均认出。多场真实会议的准确率未测 |
| 合并说话人、词库自学习、自动清理 | `api.rs`、`insight.rs`、`manage.rs` | 单测和浏览器检查 |
| PDF 与批量 zip | `crates/pdf`、`crates/server/src/api.rs` | 服务里导出 2 小时会议（2,400 句）0.7 秒，内存多占 39 MB；单独生成的峰值从 246 MB 降到 48 MB |
| 发送纪要 | `crates/server/src/push.rs`、`secrets.rs` | 用本机模拟服务测过重试、失败和拒发；没有向真实的群或邮箱发过 |
| 上云前脱敏 | `crates/core/src/redact.rs` 及包装客户端 | 桌面版和网页版所有大模型调用都经过；用模拟模型服务核对过发出的内容 |

已知限制：中文数字金额不隐藏；译文里被隐藏的内容保持原文；云端语音识别的音频不脱敏。

## 收音自检（PRD 5.14）

| 项 | 代码 | 验证情况 |
| --- | --- | --- |
| 判定规则、静音告警 | `crates/core/src/selfcheck.rs`，用例在 `resources/selfcheck_cases.json`（网页版共用） | 单测 |
| 桌面版自检流程 | `src-tauri/src/selfcheck.rs`、`src-tauri/src/audio/tone.rs` | 用模拟设备的单测；没有在 Windows / macOS 真机上测过声卡、权限弹窗和设置页链接 |
| 界面 | `ui/src/components/SelfCheck.tsx` | 用模拟后端在 Chromium 里检查过 |

“音量过低”的阈值是估计值，要用真实录音校准。

## 已知问题

1. Whisper-tiny 语种识别会把印地语判成乌尔都语（两者口语几乎相同），导致走错引擎。可选方案：换更大的语种识别模型，或在会议内对 hi/ur 做多数投票。M0 评测时定。
2. 扩展语言全部标“实验”，要等会议评测集测出错误率 ≤15% 才能标“达标”并计入覆盖率。
3. 一段带背景音乐的多语混说测试音频没有切出语音段，需要在真实会议录音上调 VAD 阈值。

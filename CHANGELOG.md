# 更新日志 / Changelog

版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)：`主版本.次版本.修订号`。每个版本的 macOS / Windows 安装包都永久保留在
[meeting-recorder-ai-releases](https://github.com/jonasjiang8972-netizen/meeting-recorder-ai-releases/releases)。
应用内更新只替换程序本身，会议、录音、词库、设置都保存在用户数据目录，不受影响；数据库结构升级前会自动备份到 `backups/`。

## [0.1.0] - 2026-12-12

首个 MVP 版本。

- 双轨录音（麦克风 = 我 / 系统声音 = 对方），macOS 14.2+ Core Audio Process Tap，Windows WASAPI loopback
- 本地语音识别：核心包 SenseVoice（中/粤/英/日/韩），亚太语言包 Qwen3-ASR-0.6B，南亚语言包 Omnilingual CTC，自动语种识别
- 领域词库（IT/项目管理、金融、医疗种子词，含来源链接），导入 CSV/TXT
- 自带模型 Key（BYOK）的分块纠错和会议纪要，只发脱敏文字，补丁式修改可逐条撤销
- 无网络 / 无 Key 时的本地规则分析
- 导出 Markdown / Word / 文本；全文搜索；崩溃后自动恢复处理
- 版本号统一管理，打 tag 自动构建并发布安装包；应用内检查更新；数据库升级前自动备份

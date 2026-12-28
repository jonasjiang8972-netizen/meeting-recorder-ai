# Web 版：部署到自己的 VPS

浏览器里录音或上传录音文件，服务器上完成转写、说话人分离（含男声/女声标注）、本地规则分析，以及用你自己的大模型 Key（BYOK）做纠错和纪要。单用户、自托管，数据只在你的服务器和你选的模型服务商之间流动。

代码在 `crates/server`（`mra-server`），复用桌面端的 `mra-core`（存储、纪要流水线、导出）和 `mra-asr`（识别引擎与语言包路由）。

## 选哪种配置

| 配置 | 适合的服务器 | 转写在哪 | 支持的语言 | 实测 / 估算 |
| --- | --- | --- | --- | --- |
| `MRA_PROFILE=lite` + `MRA_ASR=local`（默认） | 1 核 2 GB | 本机 SenseVoice | 中文、粤语、英语、日语、韩语 | **实测**（限制在 1 个 CPU 核）：30 分钟录音 3 分 22 秒处理完（转写 110 秒 + 说话人分离 86 秒），进程内存峰值 635 MB，空闲约 60 MB |
| `MRA_PROFILE=lite` + `MRA_ASR=cloud` | 1 核 1–2 GB | 你自己的云端 ASR Key（OpenAI 兼容 `/audio/transcriptions`） | 取决于服务商 | 估算：内存峰值约 300 MB（解码后的音频 + 说话人分离），处理时间主要是上传和服务商耗时 |
| `MRA_PROFILE=full` + `MRA_ASR=local` | 4 核 8 GB 起 | 本机，按语种自动分派 SenseVoice / Qwen3-ASR-0.6B / Omnilingual | 亚太约 90% 人口的会议语言（与桌面版相同） | 估算：模型常驻约 3–4 GB；比 lite 多 1.6 GB 模型下载 |

说明：

- lite 一次只处理一场会议，模型用完就释放；默认单场上限 120 分钟（`MRA_MAX_MINUTES`）。每多 1 小时录音，解码后的音频多占约 230 MB 内存。
- 大模型纠错和纪要始终走你的 Key，服务器不跑本地大模型，所以 1 核 2 GB 够用。没有 Key 时也会出本地规则分析（摘要、关键词、发言时长、章节、待办候选）。
- 说话人分离用 pyannote 分段 + 3D-Speaker 声纹 + 聚类；男/女声用 10 MB 的声音事件模型判断，不确定时不标。
- 测试环境：4 核云主机上用 `taskset` 绑在 1 个核上跑 release 构建，测试音频是 4 人中文对话循环拼成的 30 分钟 webm。真实会议的说话人更多、噪声更大时会慢一些。

## 直接部署（推荐，不用在服务器上编译）

GitHub Actions 会把每次提交编译成镜像，公开发布到 `ghcr.io/jonasjiang8972-netizen/meeting-recorder-ai/mra-server`（amd64 和 arm64，无需登录即可拉取）。在一台全新的 Linux VPS 上用 root 执行一行：

```bash
curl -fsSL https://raw.githubusercontent.com/jonasjiang8972-netizen/meeting-recorder-ai/claude/project-thread-oxvggi/deploy/install.sh | sh
```

它会安装 Docker（已装则跳过）、给 2 GB 内存的机器加 2 GB swap、拉取镜像、生成配置并启动。已经装好 Docker 的话，也可以不用脚本：

```bash
docker run --rm -it -v /opt/meeting-recorder:/out ghcr.io/jonasjiang8972-netizen/meeting-recorder-ai/mra-server setup && cd /opt/meeting-recorder && docker compose up -d
```

`setup` 会问几个问题，直接回车就用默认值：

- 域名：没有域名就用默认的 `<服务器IP>.sslip.io`，它会解析到你的服务器，Caddy 照样能申请 HTTPS 证书（sslip.io 是第三方免费服务，正式使用建议换成自己的域名）。
- 配置：`lite`（1 核 2 GB）或 `full`（4 核 8 GB）。
- 界面语言、是否用国内镜像下载模型、登录密码（默认随机生成，最后会打印出来）。

首次启动会下载模型（lite 约 290 MB），然后打开 `https://你的域名` 登录。记得在云服务商的安全组里放行 80 和 443 端口。

升级：`cd /opt/meeting-recorder && docker compose pull && docker compose up -d`。

国内服务器：用 `curl -fsSL <上面的地址> | MRA_MODEL_MIRROR=cn sh`，会用阿里云镜像装 Docker，模型从 ModelScope 下载。拉取 ghcr.io 慢的话需要给 Docker 配置镜像加速或代理。

## 自己构建（Docker Compose）

前提：一台有公网 IP 的 Linux VPS，一个指向它的域名（A 记录）。**浏览器只允许在 HTTPS 下录音**，所以要域名；只上传文件的话可以先不配域名。

```bash
git clone <本仓库> && cd meeting-recorder-ai
git checkout <web 分支>
cp deploy/.env.example deploy/.env
vi deploy/.env            # 改 MRA_DOMAIN、MRA_PASSWORD，按服务器选 MRA_PROFILE / MRA_ASR
docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml logs -f app   # 首次启动会下载模型（lite 约 290 MB）
```

然后打开 `https://你的域名`，用 `MRA_PASSWORD` 登录，在“设置”里填大模型的 Base URL、模型名和 Key（DeepSeek、Gemini 或任意 OpenAI 兼容服务）。

### 在 1 核 2 GB 上构建

编译 Rust 需要约 3 GB 内存和 10 分钟以上。小服务器上二选一：

1. 先加 swap 再构建：
   ```bash
   sudo fallocate -l 4G /swapfile && sudo chmod 600 /swapfile && sudo mkswap /swapfile && sudo swapon /swapfile
   ```
2. 在自己电脑上构建好镜像再传过去：
   ```bash
   docker buildx build --platform linux/amd64 -t mra-server:latest --load .
   docker save mra-server:latest | gzip | ssh vps 'gunzip | docker load'
   # 服务器上：在 deploy/.env 里加 MRA_IMAGE=mra-server:latest，然后 up -d（不加 --build）
   ```

### 中国大陆服务器

- 设 `MRA_MODEL_MIRROR=cn`，语言包从 ModelScope 镜像下载；说话人分离和男女声模型仍从 GitHub 下载，拉不下来时可以手动下载后放进 `deploy/models/`（文件名见 `docker compose run --rm app mra-server model-list lite`）。
- 构建时如果拉不到 GitHub，把 `sherpa-onnx-v2.0.4-linux-x64-static-lib.tar.bz2`（arm 机器用 `linux-aarch64`）放进 `deploy/vendor/`。
- 对公众提供服务需要考虑生成式 AI 备案；仅自己或团队内部使用的自托管场景另行评估。

## 不用 Docker

```bash
sudo apt install ffmpeg fonts-noto-cjk   # 字体用于导出 PDF，约 90 MB
cargo build --release -p mra-server
MRA_SERVER_BIN=target/release/mra-server deploy/download-models.sh lite ./models
MRA_PASSWORD=xxx MRA_MODELS_DIR=./models MRA_DATA_DIR=./data target/release/mra-server
```

前面再放一个 Caddy 或 Nginx 做 HTTPS（参考 `deploy/Caddyfile`），反代时带上 `X-Forwarded-Proto`。

## 隐私与数据

- 音频会离开会议所在的电脑，上传到你的服务器。这是和桌面版最大的区别。
- 音频默认转写后压缩成 Opus（24 kbps，约 11 MB/小时）保留，用于回放和重新转写。在“存储空间”页可以关掉保留、改码率、按时间批量删除旧音频。数据在 `deploy/data/`（`meetings.sqlite` 和 `audio/`）。
- 每场会议可以选“仅本地”（不调用任何大模型），默认允许用你的 Key。
- 发给大模型的只有文字；`MRA_ASR=cloud` 时音频会发给你配置的 ASR 服务商。
- API Key 存在服务器的 SQLite 里（界面只显示末 4 位），也可以用环境变量 `MRA_LLM_API_KEY` 传入。
- 发给大模型前默认把电话、邮箱、金额和你自定义的词换成代号，返回后在服务器上还原。纠错、纪要、翻译、问答和项目汇总都生效，可在“设置 → 隐私与脱敏”关掉。限制：中文数字金额（如“一百万”）不会隐藏；译文里被隐藏的内容保持原文；`MRA_ASR=cloud` 时发出去的音频不脱敏。
- 声纹、群机器人地址和邮箱授权码用 AES-256-GCM 加密后存进数据库。密钥在数据目录的 `secret.key`（仅服务用户可读），或用环境变量 `MRA_SECRET_KEY` 指定。备份时请把 `secret.key` 和数据库分开存放；丢了密钥只需重新填写这些内容，会议不受影响。

## 配置项

见 [`.env.example`](.env.example)。常用的：

| 变量 | 默认 | 说明 |
| --- | --- | --- |
| `MRA_PASSWORD` | 空 | 登录密码。为空时不需要登录，只适合绑在 127.0.0.1 的情况 |
| `MRA_PROFILE` | `lite` | `lite` / `full` |
| `MRA_ASR` | `local` | `local` / `cloud` |
| `MRA_DIARIZATION` | `on` | 说话人分离与男女声标注 |
| `MRA_UI_LANG` | `zh` | 界面、说话人标签和纪要的语言：`zh` / `ja` / `en` |
| `MRA_MAX_MINUTES` | lite 120 / full 480 | 单场录音上限 |
| `MRA_THREADS` | 可用核数（按 CPU 配额算；lite 最多 4，full 最多 8） | 转写和说话人分离用的线程数 |
| `MRA_SECRET_KEY` | 空 | 加密声纹、群机器人地址和邮箱授权码的密钥。为空时自动生成 `secret.key` |
| `MRA_KEEP_MODELS` | `on` | 模型常驻内存（启动后预加载，处理完不释放）。`off` 时每场会议后释放，空闲内存约 60 MB，但每场多花加载时间 |

## 接口

网页用的 JSON 接口也可以直接调用（先 `POST /api/login` 拿 cookie）：`GET/POST /api/meetings`（multipart：`file` 或 `mic` + `system`，`title`，`num_speakers`，`cloud_policy`）、`GET /api/meetings/{id}`、`GET /api/meetings/{id}/export/{md|docx|pdf|txt}`、`PUT /api/meetings/{id}/speakers`、`POST /api/meetings/{id}/reprocess`、`GET/PUT /api/settings`。

## 已知限制

- 单用户：一个密码，没有多账号和权限。
- 录音在浏览器内存里，标签页崩溃会丢失本次录音；长会议建议录完立即上传。
- 开始录音前可在“新会议”页点“收音自检”，15 秒内确认麦克风和对方声音都能录到；音量只在浏览器里计算，不发给服务器。
- 浏览器录“会议标签页声音”只在 Chrome / Edge 桌面版可用（共享时勾选“分享标签页音频”）；Safari 和手机浏览器只能录麦克风。
- 处理完成前不支持实时字幕。
- 内置行业词库还没有网页入口（可以在“词库”页导入自己的 CSV）。

## 管理与存储

- **会议库**：搜索（标题、转写、纪要、标签）、按状态/标签/语言/有无音频筛选、按时间/时长/占用/标题排序；勾选后可批量加减标签、打包导出（Word/PDF/Markdown/TXT 的 zip）、重新生成纪要、重新转写、删除音频、删除会议。
- **会议详情**：改标题和标签、回放音频（点时间戳跳转，播放时高亮当前句）、逐句修改转写、改说话人名称、合并说话人；“文件与占用”页列出音频、转写、纪要和各导出格式的大小。
- **存储空间**：会议数、录音小时、应用占用、磁盘剩余；音频/转写/纪要/数据库/模型的占比；全部导出后的大小；占用最大的会议；按天数清理旧音频、清理失败会议（先预览再执行）。

## 处理速度

- 上传或录音时“说话人数”选 **1（单人，更快）** 会跳过说话人分离。选“自动”时，3 分钟以上的录音会先用约 1 秒判断是否只有一个人，是就跳过。
- 每场会议详情顶部会显示处理用时（识别、说话人分离分别多少秒）。
- 参考：在 1 个 2.1 GHz Xeon 核心上，39 秒录音约 7 秒处理完（说话人分离约 2 秒），30 分钟录音约 3.5 分钟。明显慢于这个量级时，多半是 VPS 的 CPU 被限额或被争抢，或内存不足在用 swap。用下面的命令在你的服务器上逐步计时：

```bash
cd /opt/meeting-recorder
docker compose exec app mra-server bench /data/audio/<会议ID>/mic.opus.ogg
# 同时看 CPU 被抢占（st 列）和 swap（si/so 列）
vmstat 1 10
```

- 如果 CPU 确实很弱，可以在 `.env` 里设 `MRA_ASR=cloud` 用你自己的云端识别 Key，或 `MRA_DIARIZATION=off` 关掉说话人分离，然后 `docker compose up -d`。

## 翻译

- **会后翻译**：会议详情页点“翻译…”，选目标语言（16 种）。逐字稿逐行翻译、纪要一起翻译，用你在“设置”里填的大模型 Key 和纪要模型。可切换“原文 / 译文 / 对照”，导出的 Word / Markdown / TXT 和批量 zip 都能带译文。改过某句原文后，那句译文会标为过期，再点“翻译”只补翻过期和缺的行。
- **实时字幕与翻译**：新会议页勾选“实时字幕”（必须在开始录音前勾选，录音中不能开启），可选同时翻译成某种语言。字幕和译文随会议保存，在详情页“实时字幕”页查看或下载。
- 选了“仅本地”（不勾“允许用我的 AI Key…”）的会议不能翻译，实时翻译也不可用，只能开实时字幕。
- 实时字幕需要服务器识别速度跟得上说话速度；跟不上时会跳过积压的旧句并提示。CPU 较弱时建议 `MRA_ASR=cloud`。
- 如果前面有自己的反向代理，需要放行 WebSocket（`/api/live`）。自带的 Caddy 默认支持。

## AI 处理与用量

- **AI 处理页签**：会议详情页第一个页签。包括按议题分段的纪要（带时间、可跳到录音）、决策记录（含理由）、待办清单（可手改、勾选完成、复制为 Markdown、导出 CSV）、未决问题和会后邮件草稿（只生成文字，不代发）。每项都可以单独重新生成。逐字稿改过以后，旧结果会标“已过期”。
- **会议类型模板**：内置通用、周会、项目评审、客户拜访、面试、培训、一对一 7 种，可以在“管理模板”里新建自己的模板。新会议页选好类型后，转写完成会按该模板自动生成；在“设置 → AI 处理与费用”里可以关掉自动生成。
- **生成前预估**：点“生成所选…”会先显示调用次数、输入和输出 token、预估费用的区间。系统用实际用量自动校准，以后的预估会越来越准。单次预估超过设定金额（默认 ¥1 / $0.15 / ¥20 JPY）时需要再确认。
- **单价**：在“设置 → AI 处理与费用”按模型填写每 100 万 token 的价格，币种可选 CNY / USD / JPY。没填的模型用预置价（美元）。费用只是估算，以服务商账单为准。
- **用量页**：左侧“用量”，可以看今天、本月和全部的费用，最近 30 天趋势，以及按功能、模型、会议的排行，还能导出 CSV 明细。删除会议后，它的历史用量仍然计入总数。
- 升级时数据库会自动迁移，并先在 `data/backups/` 备份一份。升级前已有的用量会记为“升级前的历史用量”。


### 第二批（章节、发言分析、关键词、问答、项目汇总、风险）

- **章节与时间轴**：录音播放器下方是一条章节条，红/橙/灰竖线是风险与分歧的位置，点一下就跳到那里；播放时当前章节高亮。
- **发言分析**：发言时长占比、发言次数和最长一段由本地统计，不调用 AI、不花钱；每人的主要观点由 AI 生成。
- **关键词**：AI 列出术语、人名、机构和产品，出现位置在本地计算；点关键词会在转写里高亮，“＋”把它加入词库。
- **问这场会议**：只根据本场转写回答，每条回答都带行号出处；没提到的会明说。框上方显示“每问约 ¥x”，超过确认金额会先问一次。问答历史随会议保存，可删除。标为“仅本地”的会议不能提问。
- **项目汇总**（左侧导航）：按标签，或在会议库勾选多场后点“汇总所选”，把各场已有的 AI 结果合成总体进展、时间线、决策、待办跟踪（未完成 / 已完成 / 可能已完成）和未决问题，出处可点回原会议的那一行。只读各场 AI 结果，不重读全文；超过 30 场分批汇总。会议有变化时提示可重新汇总。
- **词库**（左侧导航）：手动添加、编辑、删除，或导入/导出 CSV（列：term, aliases, lang, note, source_url，别名用 | 分隔）。词库用于转写精修和词典纠错。
- **风险与分歧**：只描述发生了什么，不给人贴情绪标签；面试和一对一模板默认不含这一项。
- 数据库会自动升级到 v3，升级前在 `data/backups/` 留一份备份。

## 认人、PDF、发送纪要和自动清理

- **跨会议认人**：在逐字稿里点说话人，填姓名并勾选“记住这个人”（需确认已取得本人同意）。以后的会议会自动显示姓名，并标出“自动识别”。默认没有任何声纹；需要会议保留了录音；以前的会议重新转写后才会识别。在“设置 → 跨会议认人”可以关闭、逐个或全部删除。
- **合并说话人**：点说话人，选“合并到…”，逐字稿和发言时长一起更新。
- **PDF**：会议页和批量导出都可以选 PDF。Docker 镜像自带字体；直接跑程序的服务器要先装 `fonts-noto-cjk`，装好后重启服务。同一时间只生成一份，避免占满小服务器的内存。
- **发送纪要**：在“设置 → 发送纪要”配置飞书、钉钉、Slack 群机器人或邮箱（465 或 587 端口，多数云服务器封禁 25 端口）。每次发送前先预览并确认，失败自动重试，可手动重发。“仅本地”会议不能发送。飞书和钉钉机器人如果设了 IP 白名单，要加上服务器的公网 IP。
- **词库自学习**：手动改逐字稿后会提示“加入词库”，可撤销，词条能跳回来源会议。
- **录音自动清理**：在“存储空间”设置保留天数，默认关闭。只删录音，逐字稿和纪要保留；处理中和失败的会议不清理。

## 小服务器提速（1 核 2G）

- 模型默认常驻：服务启动后在后台加载识别和说话人模型，之后每场会议不再重复加载。空闲内存约 550 MB（30 分钟录音处理时峰值约 800 MB）。内存特别紧时可设 `MRA_KEEP_MODELS=off`。
- 线程数自动跟随 CPU 配额（cgroup）。机器有 2 个 vCPU 时，建议把配额也放开到 2 核：
  - Docker Compose：在 `app` 服务下加 `cpus: 2`，再 `docker compose up -d`。
  - systemd：`systemctl edit <服务名>`，写入 `[Service]` 和 `CPUQuota=200%`，再 `systemctl restart <服务名>`。
- “设置”页底部会显示 CPU 型号、指令集（AVX2 等）、配额、线程数和构建方式；缺少 AVX2 或不是 release 构建时会给出提示。`mra-server bench <音频>` 也会输出同样的信息，外加一项不依赖语音库的单线程浮点速度（参照机 1 核约 17 GFLOPS）：这一项正常而模型步骤很慢，说明问题在语音库的编译或链接方式；这一项也慢，说明是 CPU 被限速或争抢。自己编译时务必用 `cargo build --release`。

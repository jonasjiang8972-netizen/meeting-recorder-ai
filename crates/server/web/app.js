// Web UI for mra-server. No build step, no dependencies.
'use strict';

// ---------------- i18n: key -> [zh, ja, en] ----------------
const STR = {
  app: ['会议录音 AI 助手', '会議録音 AI アシスタント', 'AI Meeting Recorder'],
  login: ['登录', 'ログイン', 'Log in'], password: ['密码', 'パスワード', 'Password'], logout: ['退出登录', 'ログアウト', 'Log out'],
  library: ['会议库', '会議ライブラリ', 'Library'], storage: ['存储空间', 'ストレージ', 'Storage'], settings: ['设置', '設定', 'Settings'],
  newMeeting: ['新会议', '新しい会議', 'New meeting'], recent: ['最近', '最近', 'Recent'],
  search: ['搜索标题、转写和纪要…', 'タイトル・文字起こし・議事録を検索…', 'Search titles, transcripts, minutes…'],
  allStatus: ['全部状态', 'すべての状態', 'All statuses'], allTags: ['全部标签', 'すべてのタグ', 'All tags'], allLangs: ['全部语言', 'すべての言語', 'All languages'],
  anyAudio: ['音频：全部', '音声：すべて', 'Audio: any'], withAudio: ['有音频', '音声あり', 'Has audio'], noAudio: ['无音频', '音声なし', 'No audio'],
  sortNew: ['最新优先', '新しい順', 'Newest first'], sortOld: ['最早优先', '古い順', 'Oldest first'], sortLong: ['时长最长', '長い順', 'Longest'],
  sortBig: ['占用最大', 'サイズ順', 'Largest'], sortTitle: ['按标题', 'タイトル順', 'Title'],
  colTitle: ['会议', '会議', 'Meeting'], colDate: ['时间', '日時', 'Date'], colDur: ['时长', '長さ', 'Length'], colSpk: ['说话人', '話者', 'Speakers'],
  colStatus: ['状态', '状態', 'Status'], colAudio: ['音频', '音声', 'Audio'], colText: ['文字', 'テキスト', 'Text'],
  selected: ['已选 {n} 场', '{n} 件選択', '{n} selected'], selectAll: ['全选', 'すべて選択', 'Select all'], clearSel: ['取消选择', '選択解除', 'Clear'],
  addTag: ['加标签', 'タグ追加', 'Add tag'], removeTag: ['去标签', 'タグ削除', 'Remove tag'], exportZip: ['导出', 'エクスポート', 'Export'],
  regenerate: ['重新生成纪要', '議事録を再生成', 'Regenerate minutes'], retranscribe: ['重新转写', '再文字起こし', 'Re-transcribe'],
  deleteAudio: ['删除音频', '音声を削除', 'Delete audio'], del: ['删除', '削除', 'Delete'],
  confirmDel: ['删除 {n} 场会议及其全部内容？不可恢复。', '{n} 件の会議を完全に削除しますか？元に戻せません。', 'Delete {n} meeting(s) and everything in them? This cannot be undone.'],
  confirmDelAudio: ['删除 {n} 场会议的音频？文字和纪要会保留，但之后无法回放或重新转写。', '{n} 件の音声を削除しますか？テキストと議事録は残りますが、再生と再文字起こしはできなくなります。', 'Delete audio of {n} meeting(s)? Text and minutes stay, but playback and re-transcription will no longer work.'],
  confirmRetrans: ['重新转写会覆盖现有转写、手动修改和纪要。继续？', '再文字起こしで現在の文字起こし・手動修正・議事録が上書きされます。続けますか？', 'Re-transcribing replaces the transcript, your edits and the minutes. Continue?'],
  tagPrompt: ['标签名', 'タグ名', 'Tag'], done: ['已完成', '完了', 'Done'], freed: ['释放 {s}', '{s} を解放', 'Freed {s}'],
  formats: ['导出格式', '形式', 'Formats'],
  record: ['录音', '録音', 'Record'], upload: ['上传录音文件', '録音ファイルをアップロード', 'Upload a recording'], dropHere: ['拖到这里，或点击选择文件', 'ここにドロップ、またはクリックして選択', 'Drop a file here or click to choose'],
  start: ['开始', '開始', 'Start'], stop: ['停止', '停止', 'Stop'], title: ['会议标题', '会議名', 'Title'], speakers: ['说话人数', '話者数', 'Speakers'], auto: ['自动', '自動', 'Auto'],
  allowCloud: ['允许用我的 AI Key 纠错和生成纪要', '自分の AI キーで校正と議事録作成を行う', 'Use my AI key to correct and summarize'],
  captureTab: ['同时录制会议标签页 / 屏幕的声音（线上会议）', '会議タブ / 画面の音声も録音する（オンライン会議）', 'Also record a meeting tab / screen audio (online meetings)'],
  uploading: ['上传中', 'アップロード中', 'Uploading'], processing: ['处理中', '処理中', 'Processing'],
  stage_queued: ['排队中', '待機中', 'Queued'], 'stage_asr:mic': ['转写中', '文字起こし中', 'Transcribing'], 'stage_asr:system': ['转写中（对方）', '文字起こし中（相手）', 'Transcribing (remote)'],
  'stage_diarize:mic': ['区分说话人', '話者分離', 'Finding speakers'], 'stage_diarize:system': ['区分说话人（对方）', '話者分離（相手）', 'Finding speakers (remote)'],
  stage_refine: ['AI 纠错', 'AI 校正', 'AI correction'], stage_summarize_map: ['生成纪要', '議事録作成', 'Writing minutes'], stage_summarize_reduce: ['合并纪要', '統合', 'Merging'],
  status_transcribing: ['转写中', '文字起こし中', 'Transcribing'], status_refining: ['AI 纠错中', 'AI 校正中', 'Correcting'], status_summarizing: ['生成纪要中', '議事録作成中', 'Summarizing'],
  status_queued: ['等待网络', 'ネットワーク待ち', 'Waiting for network'], status_done: ['完成', '完了', 'Done'], status_failed: ['失败', '失敗', 'Failed'], status_recording: ['录音中', '録音中', 'Recording'],
  minutes: ['纪要', '議事録', 'Minutes'], transcript: ['转写', '文字起こし', 'Transcript'], analysis: ['分析', '分析', 'Analysis'], files: ['文件与占用', 'ファイルとサイズ', 'Files & size'],
  summary: ['摘要', '要約', 'Summary'], decisions: ['决策', '決定事項', 'Decisions'], actions: ['待办', 'ToDo', 'Action items'], risks: ['风险', 'リスク', 'Risks'], questions: ['待确认问题', '未決事項', 'Open questions'],
  owner: ['负责人', '担当', 'Owner'], due: ['截止', '期限', 'Due'], undoAi: ['撤销全部 AI 修改', 'AI の修正をすべて取り消す', 'Undo all AI edits'],
  talkTime: ['发言时长', '発言時間', 'Talk time'], keywords: ['关键词', 'キーワード', 'Keywords'], chapters: ['章节', 'チャプター', 'Chapters'],
  male: ['男声', '男性', 'male'], female: ['女声', '女性', 'female'],
  localSource: ['本地规则分析（未使用 AI）', 'ローカルのルール分析（AI 未使用）', 'Local rule-based analysis (no AI)'], cloudSource: ['AI 生成', 'AI 生成', 'AI generated'],
  noKey: ['还没有配置 AI Key，当前是本地规则分析。到“设置”里填入 Key 后点“重新生成纪要”。', 'AI キーが未設定のためルール分析です。設定でキーを入れて「議事録を再生成」を押してください。', 'No AI key yet, so this is rule-based. Add a key in Settings, then Regenerate.'],
  edited: ['已修改，原文：', '修正済み。元の文：', 'Edited. Original:'], save: ['保存', '保存', 'Save'], cancel: ['取消', 'キャンセル', 'Cancel'],
  noAudioKept: ['这场会议没有保留音频，无法回放或重新转写。', 'この会議の音声は保存されていないため、再生・再文字起こしはできません。', 'Audio was not kept for this meeting: no playback or re-transcription.'],
  mic: ['我方 / 麦克风', 'マイク', 'Mic'], system: ['对方 / 会议声音', '会議音声', 'Meeting audio'],
  audioFiles: ['音频文件', '音声ファイル', 'Audio files'], textData: ['文字数据', 'テキストデータ', 'Text data'], exportsSize: ['导出文件大小（按当前内容）', 'エクスポートサイズ（現在の内容）', 'Export sizes (current content)'],
  transcriptText: ['转写文本（含原文）', '文字起こし（原文含む）', 'Transcript (incl. original)'], minutesData: ['纪要（全部版本）', '議事録（全バージョン）', 'Minutes (all versions)'], correctionsData: ['修改记录', '修正履歴', 'Edit history'],
  missing: ['已删除', '削除済み', 'deleted'], download: ['下载', 'ダウンロード', 'Download'], total: ['合计', '合計', 'Total'],
  tags: ['标签', 'タグ', 'Tags'], addTagShort: ['＋ 标签', '＋ タグ', '+ tag'],
  // storage page
  translate: ['翻译', '翻訳', 'Translate'], view: ['显示', '表示', 'Show'], original: ['原文', '原文', 'Original'],
  tlOnly: ['译文', '訳文', 'Translation'], bilingual: ['对照', '対訳', 'Side by side'], targetLang: ['目标语言', '翻訳先の言語', 'Target language'],
  translating: ['翻译中', '翻訳中', 'Translating'], tlFailed: ['翻译失败：', '翻訳に失敗：', 'Translation failed: '], tlContinue: ['继续翻译', '続きを翻訳', 'Continue'],
  tlLocal: ['这场会议设为“仅本地”，不能翻译（翻译会把文字发给大模型）。', 'この会議は「ローカルのみ」のため翻訳できません（翻訳は文字を AI モデルに送ります）。', 'This meeting is local-only, so it cannot be translated (translation sends text to the AI model).'],
  tlNoKey: ['翻译需要 AI Key，请先到“设置”里填写。', '翻訳には AI キーが必要です。設定で入力してください。', 'Translation needs an AI key; add one in Settings.'],
  tlStale: ['原文已修改，译文过期', '原文が変更され訳文は古くなっています', 'Original edited; translation outdated'],
  tlStaleN: ['{n} 句译文已过期，点“翻译”可补翻', '{n} 行の訳文が古くなっています。「翻訳」で更新できます', '{n} lines outdated; Translate again to update'],
  tlDelete: ['删除此译文', 'この訳文を削除', 'Delete this translation'], tlMissing: ['（未翻译）', '（未翻訳）', '(not translated)'],
  translations: ['译文', '訳文', 'Translations'], liveCaps: ['实时字幕', 'リアルタイム字幕', 'Live captions'],
  liveOpt: ['实时字幕（须在开始录音前勾选，录音中不能开启）', 'リアルタイム字幕（録音開始前に選択。録音中は有効にできません）', 'Live captions (tick before you start; cannot be turned on mid-recording)'],
  liveTl: ['同时实时翻译成', '同時に翻訳する言語', 'Also translate live into'], liveNoTl: ['不翻译，只要字幕', '翻訳しない（字幕のみ）', 'No translation, captions only'],
  liveLocal: ['“仅本地”时不能实时翻译，只能显示字幕。', '「ローカルのみ」ではリアルタイム翻訳は使えません（字幕のみ）。', 'Local-only: captions only, no live translation.'],
  liveLag: ['服务器跟不上说话速度，已跳过部分字幕。建议在服务器改用云端识别。', 'サーバーが追いつかず一部の字幕を省略しました。クラウド認識の利用をおすすめします。', 'The server cannot keep up, some captions were skipped. Consider cloud ASR on the server.'],
  liveWait: ['正在整理最后的字幕…', '最後の字幕を処理中…', 'Finishing the last captions…'], liveNone: ['这场会议没有实时字幕。', 'この会議にリアルタイム字幕はありません。', 'No live captions for this meeting.'],
  liveSaved: ['录音时的实时字幕（只用于现场查看，正式逐字稿见“转写”）', '録音中のリアルタイム字幕（正式な文字起こしは「文字起こし」タブ）', 'Captions shown while recording (the final transcript is in the Transcript tab)'],
  withTl: ['包含译文', '訳文を含める', 'Include translation'], noTl: ['不含译文', '訳文なし', 'No translation'],
  took: ['处理用时', '処理時間', 'Processing took'], tAsr: ['识别', '認識', 'speech recognition'], tDiar: ['说话人分离', '話者分離', 'speaker separation'],
  oneSpk: ['1（单人，更快）', '1（1人・高速）', '1 (single, faster)'],
  meetingData: ['会议数据（音频 + 数据库）', '会議データ（音声＋DB）', 'Meeting data (audio + database)'],
  modelsNote: ['另有识别模型 {s}（不随会议增长）。本应用合计 {t}。', '別に認識モデル {s}（会議数で増えません）。合計 {t}。', 'Plus {s} of speech models (fixed). App total {t}.'],
  overview: ['概览', '概要', 'Overview'], meetingsN: ['场会议', '件の会議', 'meetings'], hoursN: ['录音总时长', '録音の合計時間', 'Total recorded'], usedByApp: ['本应用占用', 'アプリ使用量', 'Used by this app'],
  diskFree: ['磁盘剩余', 'ディスク空き', 'Disk free'], audio: ['音频', '音声', 'Audio'], text: ['转写文本', '文字起こし', 'Transcripts'], mins: ['纪要', '議事録', 'Minutes'],
  db: ['数据库文件', 'データベース', 'Database file'], models: ['识别模型', '認識モデル', 'Speech models'], other: ['其他', 'その他', 'Other'],
  calcExports: ['计算导出大小', 'エクスポートサイズを計算', 'Compute export sizes'], exportTotals: ['全部会议导出后的大小', '全会議をエクスポートした場合', 'If every meeting were exported'],
  largest: ['占用最大的会议', 'サイズの大きい会議', 'Largest meetings'], cleanup: ['清理', 'クリーンアップ', 'Clean up'],
  cleanAudio: ['删除 {d} 天前会议的音频（保留文字）', '{d} 日より前の会議の音声を削除（テキストは保持）', 'Delete audio of meetings older than {d} days (keep text)'],
  cleanFailed: ['删除所有失败的会议', '失敗した会議をすべて削除', 'Delete all failed meetings'], preview: ['预览', 'プレビュー', 'Preview'],
  willAffect: ['将影响 {n} 场会议，释放约 {s}', '{n} 件の会議、約 {s} を解放', 'Affects {n} meeting(s), frees about {s}'], run: ['执行', '実行', 'Run'],
  audioPolicy: ['音频保留', '音声の保存', 'Audio retention'], keepAudio: ['转写后保留压缩音频（可回放、可重新转写）', '文字起こし後も圧縮音声を保存（再生・再文字起こし可）', 'Keep compressed audio after transcription (playback, re-transcription)'],
  bitrate: ['压缩码率', 'ビットレート', 'Bitrate'], perHour: ['约 {s}/小时', '約 {s}/時間', '≈ {s}/hour'],
  // settings
  llm: ['大模型（BYOK）', 'LLM（BYOK）', 'LLM (bring your own key)'], provider: ['服务商', 'プロバイダー', 'Provider'], baseUrl: ['Base URL', 'Base URL', 'Base URL'],
  refineModel: ['纠错模型', '校正モデル', 'Correction model'], summaryModel: ['纪要模型', '議事録モデル', 'Minutes model'], apiKey: ['API Key', 'API キー', 'API key'],
  test: ['测试连接', '接続テスト', 'Test'], cloudAsr: ['云端语音识别（MRA_ASR=cloud 时使用）', 'クラウド音声認識（MRA_ASR=cloud のとき）', 'Cloud speech recognition (MRA_ASR=cloud)'],
  asrModel: ['模型', 'モデル', 'Model'], language: ['语言（留空自动）', '言語（空欄で自動）', 'Language (empty = auto)'], saved: ['已保存', '保存しました', 'Saved'],
  serverInfo: ['服务器', 'サーバー', 'Server'],
  empty: ['还没有会议。点左上角“新会议”开始录音或上传。', '会議はまだありません。「新しい会議」から始めましょう。', 'No meetings yet. Start with “New meeting”.'], noMatch: ['没有符合条件的会议', '該当する会議はありません', 'No matching meetings'],
  micDenied: ['无法使用麦克风：请允许浏览器访问麦克风（需要 HTTPS）。', 'マイクを使えません。ブラウザで許可してください（HTTPS が必要）。', 'Cannot use the microphone. Allow it in the browser (HTTPS required).'],
  tabNoAudio: ['没有拿到标签页声音：分享时请勾选“分享标签页音频”。', 'タブの音声を取得できませんでした。「タブの音声を共有」をオンにしてください。', 'No tab audio: tick “Share tab audio” when sharing.'],
  leaveWarn: ['正在录音，离开会丢失录音。', '録音中です。離れると録音が失われます。', 'Recording in progress; leaving loses it.'], tooLong: ['录音超过服务器上限', '録音がサーバーの上限を超えています', 'Recording exceeds the server limit'],
  secureCtx: ['浏览器只在 HTTPS 下允许录音。请用 https:// 访问，或先上传录音文件。', '録音は HTTPS でのみ使えます。https:// でアクセスするか、ファイルをアップロードしてください。', 'Browsers only allow recording over HTTPS. Use https:// or upload a file.'],
  usage: ['用量', '使用量', 'Usage'], lines: ['句', '行', 'lines'], back: ['会议库', 'ライブラリ', 'Library'], more: ['更多', 'その他', 'More'],
};
// ---- AI processing module and usage (PRD 5.9) ----
Object.assign(STR, {
  aiTab: ['AI 处理', 'AI 処理', 'AI'], usagePage: ['用量', '使用量', 'Usage'],
  meetingType: ['会议类型', '会議の種類', 'Meeting type'], manageTpl: ['管理模板', 'テンプレート管理', 'Templates'],
  sec_topics: ['议题纪要', '議題別議事録', 'Topics'], sec_decisions: ['决策记录', '決定事項', 'Decisions'], sec_actions: ['待办清单', 'ToDo', 'Action items'],
  sec_open_questions: ['未决问题', '未解決の課題', 'Open questions'], sec_email: ['会后邮件', 'フォローアップメール', 'Follow-up email'],
  aiGenerate: ['生成所选', '選択項目を生成', 'Generate selected'], aiRegen: ['重新生成', '再生成', 'Regenerate'], aiStale: ['已过期：转写改过', '期限切れ：文字起こしが変更されました', 'Out of date: transcript changed'],
  aiEdited: ['已手改', '手動編集済み', 'Edited'], aiRunning: ['AI 处理中', 'AI 処理中', 'AI running'], aiFailed: ['AI 处理失败：', 'AI 処理に失敗：', 'AI run failed: '],
  aiEmpty: ['还没有 AI 处理结果。选好会议类型和要生成的内容，点“生成所选”。', 'AI 処理の結果はまだありません。会議の種類と項目を選んで「選択項目を生成」を押してください。', 'No AI results yet. Pick a meeting type and sections, then Generate.'],
  aiLocal: ['这场会议设为“仅本地”，不能使用 AI 处理（需要把文字发给大模型）。', 'この会議は「ローカルのみ」のため AI 処理は使えません。', 'This meeting is local-only, so AI processing is unavailable.'],
  aiNoKey: ['还没有配置 AI Key，请先到“设置”填写。', 'AI キーが未設定です。「設定」で入力してください。', 'No AI key configured; add one in Settings.'],
  topicRange: ['时间', '時間', 'Time'], conclusion: ['结论', '結論', 'Conclusion'], reason: ['理由', '理由', 'Reason'], followUp: ['跟进', 'フォロー', 'Follow-up'],
  copyMd: ['复制为 Markdown', 'Markdown でコピー', 'Copy as Markdown'], exportCsv: ['导出 CSV', 'CSV を書き出す', 'Export CSV'], addRow: ['新增一条', '追加', 'Add'],
  copied: ['已复制', 'コピーしました', 'Copied'], copy: ['复制', 'コピー', 'Copy'], subject: ['主题', '件名', 'Subject'], tone: ['语气', '口調', 'Tone'],
  tone_formal: ['正式', 'フォーマル', 'Formal'], tone_brief: ['简洁', '簡潔', 'Brief'], emailLang: ['语言', '言語', 'Language'], sameLang: ['同会议语言', '会議と同じ', 'Same as meeting'],
  emailNote: ['只生成草稿供你复制，不会代发邮件。', '下書きを作るだけで、送信はしません。', 'Draft only; nothing is sent.'],
  estTitle: ['用量预估', '使用量の見積もり', 'Usage estimate'], estCalls: ['调用次数', '呼び出し回数', 'Calls'], estIn: ['输入 token', '入力トークン', 'Input tokens'],
  estOut: ['输出 token', '出力トークン', 'Output tokens'], estCost: ['预估费用', '見積もり費用', 'Estimated cost'], estNoPrice: ['未设置单价，只显示 token', '単価未設定のためトークンのみ', 'No price set; tokens only'],
  estCal: ['已按最近 {n} 次实际用量校准', '直近 {n} 回の実績で補正済み', 'Calibrated on the last {n} calls'], estUncal: ['尚未校准，按字数估算', '未補正（文字数から推定）', 'Not calibrated yet (from character counts)'],
  estReads: ['这次会把逐字稿再发给大模型读一遍。', '今回は文字起こし全体をもう一度モデルに送ります。', 'This run sends the whole transcript to the model again.'],
  estOver: ['预估费用超过 {v}，请确认后再开始。', '見積もりが {v} を超えています。確認してから開始してください。', 'Estimated cost exceeds {v}; please confirm.'],
  estBill: ['费用按单价估算，以服务商账单为准。', '費用は単価からの推定です。正確な金額はプロバイダーの請求をご確認ください。', 'Costs are estimates from unit prices; your provider bill is authoritative.'],
  startRun: ['开始生成', '生成を開始', 'Start'], overwriteEdited: ['待办清单有手动修改，重新生成会覆盖这些修改。继续？', 'ToDo は手動で編集されています。再生成すると上書きされます。続けますか？', 'Action items were edited by hand; regenerating replaces those edits. Continue?'],
  meetingUsage: ['本场 AI 用量', 'この会議の AI 使用量', 'AI usage for this meeting'], calls: ['次', '回', 'calls'], tokensIn: ['输入', '入力', 'In'], tokensOut: ['输出', '出力', 'Out'], cost: ['费用', '費用', 'Cost'],
  f_refine: ['转写精修', '文字起こし校正', 'Transcript refine'], 'f_ai:generate': ['AI 纪要（议题/决策/待办/未决）', 'AI 議事録', 'AI minutes'], 'f_ai:email': ['会后邮件', 'フォローアップメール', 'Follow-up email'],
  f_translate: ['会后翻译', '会議後翻訳', 'Translation'], f_live: ['实时翻译', 'リアルタイム翻訳', 'Live translation'], f_legacy: ['升级前的历史用量', 'アップデート前の使用量', 'Before this update'],
  today: ['今天', '今日', 'Today'], thisMonth: ['本月', '今月', 'This month'], allTime: ['全部', '全期間', 'All time'], last30: ['最近 30 天', '直近 30 日', 'Last 30 days'],
  byFeature: ['按功能', '機能別', 'By feature'], byModel: ['按模型', 'モデル別', 'By model'], byMeeting: ['按会议（前 20）', '会議別（上位 20）', 'By meeting (top 20)'],
  usageCsv: ['导出明细 CSV', '明細 CSV を書き出す', 'Export CSV'], noUsage: ['还没有 AI 调用记录。', 'AI の呼び出し記録はまだありません。', 'No AI calls yet.'],
  aiSettings: ['AI 处理与费用', 'AI 処理と費用', 'AI processing & cost'], aiAuto: ['转写完成后自动生成议题纪要、决策、待办和未决问题', '文字起こし後に議事録などを自動生成する', 'Generate minutes automatically after transcription'],
  prices: ['模型单价（每 100 万 token）', 'モデル単価（100 万トークンあたり）', 'Model prices (per 1M tokens)'], model: ['模型', 'モデル', 'Model'], inPrice: ['输入价', '入力単価', 'Input'], outPrice: ['输出价', '出力単価', 'Output'],
  currency: ['币种', '通貨', 'Currency'], presetHint: ['未填写的模型使用预置官方价（美元）：', '未入力のモデルはプリセット価格（USD）を使います：', 'Models without a price use the preset (USD): '],
  confirmOver: ['单次预估超过以下金额时再确认一次', '1 回の見積もりがこの金額を超えたら確認する', 'Ask to confirm when one run is estimated above'],
  newTpl: ['新建模板', '新規テンプレート', 'New template'], tplName: ['名称', '名前', 'Name'], tplSections: ['包含的板块', '含める項目', 'Sections'], tplInstr: ['补充要求（选填）', '追加の指示（任意）', 'Extra instructions (optional)'],
  builtin: ['内置', '組み込み', 'Built-in'], edit: ['编辑', '編集', 'Edit'], close: ['关闭', '閉じる', 'Close'],
});
const CUR_SIGN = { CNY: '¥', USD: '$', JPY: '¥' };
const fmtMoney = (v, c) => { const d = c === 'JPY' ? 1 : v < 0.01 ? 4 : v < 1 ? 3 : 2; return `${CUR_SIGN[c] || ''}${(+v || 0).toFixed(d)}${c === 'CNY' || c === 'JPY' ? ' ' + c : ''}`; };
const fmtTok = (n) => n >= 10000 ? (LI === 2 ? (n / 1000).toFixed(n >= 100000 ? 0 : 1) + 'k' : (n / 10000).toFixed(n >= 1000000 ? 0 : 1) + (LI === 1 ? '万' : ' 万')) : String(Math.round(n));
const costText = (cost) => { const e = Object.entries(cost || {}).filter(([, v]) => v > 0); return e.length ? e.map(([c, v]) => fmtMoney(v, c)).join(' + ') : '—'; };
const featName = (f) => STR['f_' + f] ? T('f_' + f) : f;
STR.ai = STR.aiTab;
const TARGETS = [['zh', '简体中文'], ['zh-Hant', '繁體中文'], ['en', 'English'], ['ja', '日本語'], ['ko', '한국어'], ['vi', 'Tiếng Việt'], ['th', 'ไทย'],
  ['id', 'Bahasa Indonesia'], ['ms', 'Bahasa Melayu'], ['hi', 'हिन्दी'], ['fr', 'Français'], ['de', 'Deutsch'], ['es', 'Español'], ['pt', 'Português'], ['ru', 'Русский'], ['ar', 'العربية']];
const langName = (c) => (TARGETS.find((t) => t[0] === c) || [c, c])[1];
const langOptions = (sel) => TARGETS.map(([c, n]) => `<option value="${c}" ${c === sel ? 'selected' : ''}>${esc(n)}</option>`).join('');
Object.assign(STR, SelfCheck.STR, V1.STR);
const FMT = { docx: 'Word', pdf: 'PDF', md: 'Markdown', txt: 'TXT' };
let LI = 0;
const T = (k, vars) => { let s = (STR[k] || [k])[LI] ?? STR[k][0]; if (vars) for (const [a, b] of Object.entries(vars)) s = s.replace('{' + a + '}', b); return s; };

// ---------------- state & helpers ----------------
const S = { me: null, meetings: [], detail: null, tab: 'minutes', rec: null, poll: null, sel: new Set(),
  tl: {}, tlView: '', f: { q: '', hits: null, status: '', tag: '', lang: '', audio: '', sort: 'new' }, storage: null };
const $ = (sel, el = document) => el.querySelector(sel);
const $$ = (sel, el = document) => [...el.querySelectorAll(sel)];
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmtTs = (ms) => { const s = Math.floor(ms / 1000); const p = (n) => String(n).padStart(2, '0'); return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`; };
const fmtDur = (ms) => { if (!ms) return '—'; const m = Math.round(ms / 60000); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`; };
const fmtDate = (ms) => new Date(ms).toLocaleString(undefined, { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' });
const fmtSize = (b) => { if (!b) return '0 B'; const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0; while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; } return (b >= 100 || i === 0 ? Math.round(b) : b.toFixed(1)) + ' ' + u[i]; };
const lineId = (n) => 'L' + String(n).padStart(4, '0');
const busy = (m, p) => !!p || ['transcribing', 'refining', 'summarizing'].includes(m.status);
function toast(msg, ms = 2600) { document.querySelectorAll('.toast').forEach((x) => x.remove()); const d = document.createElement('div'); d.className = 'toast'; d.textContent = msg; document.body.appendChild(d); setTimeout(() => d.remove(), ms); }

async function api(path, opts = {}) {
  const r = await fetch(path, { credentials: 'same-origin', ...opts,
    headers: opts.body && !(opts.body instanceof FormData) ? { 'content-type': 'application/json', ...(opts.headers || {}) } : opts.headers });
  if (r.status === 401 && path !== '/api/login') { S.me.logged_in = false; renderShell(); throw new Error('login required'); }
  const ct = r.headers.get('content-type') || '';
  const data = ct.includes('json') ? await r.json() : await r.text();
  if (!r.ok) { const e = new Error((data && data.error) || r.statusText); e.status = r.status; e.data = data; throw e; }
  return data;
}
const post = (p, b) => api(p, { method: 'POST', body: JSON.stringify(b || {}) });

function modal(html, onMount) {
  const bg = document.createElement('div'); bg.className = 'modal-bg'; bg.innerHTML = `<div class="modal">${html}</div>`;
  document.body.appendChild(bg); const esc_ = (e) => { if (e.key === 'Escape') close(); };
  const close = () => { bg.remove(); document.removeEventListener('keydown', esc_); }; document.addEventListener('keydown', esc_);
  bg.addEventListener('mousedown', (e) => { if (e.target === bg) close(); });
  onMount && onMount(bg, close); return close;
}
function ask(title, def = '') {
  return new Promise((res) => modal(`<h3>${esc(title)}</h3><input type="text" id="mi" value="${esc(def)}">
    <div class="row" style="margin-top:16px"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('save'))}</button></div>`,
  (bg, close) => { const i = $('#mi', bg); i.focus(); i.select();
    const ok = () => { close(); res(i.value.trim()); }; $('#mo', bg).onclick = ok; $('#mc', bg).onclick = () => { close(); res(null); };
    i.onkeydown = (e) => { if (e.key === 'Enter') ok(); if (e.key === 'Escape') { close(); res(null); } }; }));
}
function confirmBox(text, danger = true) {
  return new Promise((res) => modal(`<p>${esc(text)}</p><div class="row" style="margin-top:16px"><span class="spacer"></span>
    <button id="mc">${esc(T('cancel'))}</button><button class="${danger ? 'primary' : 'primary'}" id="mo">${esc(T('run'))}</button></div>`,
  (bg, close) => { $('#mo', bg).onclick = () => { close(); res(true); }; $('#mc', bg).onclick = () => { close(); res(false); }; }));
}

const svg = (d) => `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const ICON = {
  lib: svg('<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18M8 13h8M8 16h5"/>'),
  usage: svg('<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>'),
  disk: svg('<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>'),
  gear: svg('<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>'),
};

// ---------------- routing ----------------
function route() { const h = location.hash.replace(/^#\/?/, ''); const [p, id, arg] = h.split('/'); return { page: p || 'library', id, arg }; }
window.addEventListener('hashchange', () => render());

async function boot() {
  S.me = await api('/api/me');
  LI = { zh: 0, ja: 1, en: 2 }[S.me.ui_lang] ?? 0;
  document.documentElement.lang = S.me.ui_lang; document.title = T('app');
  renderShell();
}

function renderShell() {
  const app = $('#app');
  if (!S.me.logged_in) {
    app.innerHTML = `<div class="card login"><h2 style="margin-bottom:14px">${esc(T('app'))}</h2>
      <form id="lf"><label class="f">${esc(T('password'))}</label><input type="password" id="pw" autofocus>
      <div class="row" style="margin-top:14px"><button class="primary">${esc(T('login'))}</button><span id="le" class="error small"></span></div></form></div>`;
    $('#lf').onsubmit = async (e) => { e.preventDefault();
      try { await post('/api/login', { password: $('#pw').value }); S.me.logged_in = true; renderShell(); } catch (err) { $('#le').textContent = err.message; } };
    return;
  }
  app.innerHTML = `<div class="shell"><nav class="side" id="side">
      <div class="brand"><span class="dot"></span>${esc(T('app'))}</div>
      <button class="primary new" id="bnew">＋ ${esc(T('newMeeting'))}</button>
      <div class="nav">
        <a href="#/library" data-p="library"><span class="ico">${ICON.lib}</span>${esc(T('library'))}</a>
        <a href="#/cross" data-p="cross"><span class="ico">${ICON.cross}</span>${esc(T('cross'))}</a>
        <a href="#/glossary" data-p="glossary"><span class="ico">${ICON.book}</span>${esc(T('glossary'))}</a>
        <a href="#/usage" data-p="usage"><span class="ico">${ICON.usage}</span>${esc(T('usagePage'))}</a>
        <a href="#/storage" data-p="storage"><span class="ico">${ICON.disk}</span>${esc(T('storage'))}</a>
        <a href="#/settings" data-p="settings"><span class="ico">${ICON.gear}</span>${esc(T('settings'))}</a>
      </div>
      <div class="recent" id="recent"></div>
      <div class="side-foot"><span>${esc(S.me.profile)} · ASR ${esc(S.me.asr)}</span><span class="spacer"></span>
        ${S.me.auth_required ? `<a id="bout">${esc(T('logout'))}</a>` : ''}</div>
    </nav><main id="main"></main></div>`;
  $('#bnew').onclick = () => { location.hash = '#/new'; };
  if ($('#bout')) $('#bout').onclick = async () => { await post('/api/logout'); S.me.logged_in = false; renderShell(); };
  loadList().then(render);
}

function render() {
  const r = route();
  $$('.nav a').forEach((a) => a.classList.toggle('active', a.dataset.p === r.page));
  $('#side')?.classList.remove('open');
  $$('.modal-bg').forEach((x) => x.remove());
  renderRecent();
  const main = $('#main'); if (!main) return;
  const menu = `<button class="ghost menu-btn" onclick="document.getElementById('side').classList.add('open')">☰</button>`;
  if (r.page !== 'new') SelfCheck.release();
  if (r.page === 'm' && r.id) return openMeeting(r.id, main, menu, r.arg);
  S.detail = null;
  if (r.page === 'new') return renderNew(main, menu);
  if (r.page === 'storage') return renderStorage(main, menu);
  if (r.page === 'usage') return renderUsage(main, menu);
  if (r.page === 'cross') return renderCross(main, menu, r.id);
  if (r.page === 'glossary') return renderGlossary(main, menu);
  if (r.page === 'settings') return renderSettings(main, menu);
  renderLibrary(main, menu);
}

async function loadList() { S.meetings = await api('/api/meetings'); schedulePoll(); }

function renderRecent() {
  const el = $('#recent'); if (!el) return; const cur = route().id;
  el.innerHTML = `<div class="label">${esc(T('recent'))}</div>` + S.meetings.slice(0, 30).map((x) =>
    `<a href="#/m/${esc(x.meeting.id)}" class="${x.meeting.id === cur ? 'active' : ''}">${esc(x.meeting.title)}</a>`).join('');
}

function statusText(m, p) {
  if (p && p.stage) return T('stage_' + p.stage) + (p.total > 1 ? ` ${Math.round(100 * p.done / p.total)}%` : '');
  return T('status_' + m.status);
}
function statusChip(m, p) { const cls = busy(m, p) ? 'busy' : m.status; return `<span class="status ${esc(cls)}">${esc(statusText(m, p))}</span>`; }

function schedulePoll() {
  clearTimeout(S.poll);
  const tlRunning = () => !!(S.detail && S.detail.translations && S.detail.translations.progress && S.detail.translations.progress.running);
  if (!S.meetings.some((x) => busy(x.meeting, x.progress)) && !tlRunning() && !aiRunning()) return;
  S.poll = setTimeout(async () => {
    try {
      await loadList(); const r = route();
      if (r.page === 'library') renderLibraryRows();
      if (r.page === 'm' && S.detail && S.detail.meeting.id === r.id) {
        const was = busy(S.detail.meeting, S.detail.progress) || tlRunning(); const d = await api('/api/meetings/' + r.id);
        const tlNow = !!(d.translations.progress && d.translations.progress.running);
        const aiWas = aiRunning(); if (aiWas || busy(d.meeting, d.progress) || was) await loadAi(r.id).catch(() => {});
        if (was || busy(d.meeting, d.progress) || tlNow || aiWas) { if (was && !tlNow) S.tl = {}; S.detail = d; renderDetail(); }
      }
    } catch (e) { /* retry */ }
    schedulePoll();
  }, 2000);
}

// ---------------- library ----------------
function renderLibrary(main, menu) {
  const tags = [...new Set(S.meetings.flatMap((x) => x.tags || []))].sort();
  const langs = [...new Set(S.meetings.map((x) => x.language).filter(Boolean))].sort();
  const f = S.f;
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('library'))}</h2><span class="muted small" id="libcount"></span></div>
    <div class="toolbar">
      <input type="search" id="fq" placeholder="${esc(T('search'))}" value="${esc(f.q)}">
      <select id="fstatus"><option value="">${esc(T('allStatus'))}</option>${['done', 'failed', 'transcribing', 'summarizing', 'queued'].map((s) => `<option value="${s}" ${f.status === s ? 'selected' : ''}>${esc(T('status_' + s))}</option>`).join('')}</select>
      <select id="ftag"><option value="">${esc(T('allTags'))}</option>${tags.map((t) => `<option ${f.tag === t ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>
      <select id="flang"><option value="">${esc(T('allLangs'))}</option>${langs.map((t) => `<option ${f.lang === t ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>
      <select id="faudio"><option value="">${esc(T('anyAudio'))}</option><option value="1" ${f.audio === '1' ? 'selected' : ''}>${esc(T('withAudio'))}</option><option value="0" ${f.audio === '0' ? 'selected' : ''}>${esc(T('noAudio'))}</option></select>
      <select id="fsort">${[['new', 'sortNew'], ['old', 'sortOld'], ['long', 'sortLong'], ['big', 'sortBig'], ['title', 'sortTitle']].map(([v, k]) => `<option value="${v}" ${f.sort === v ? 'selected' : ''}>${esc(T(k))}</option>`).join('')}</select>
    </div>
    <div id="batch"></div><div id="rows"></div></div>`;
  let qt; $('#fq').oninput = (e) => { clearTimeout(qt); qt = setTimeout(async () => {
    f.q = e.target.value.trim(); f.hits = f.q ? await api('/api/search?q=' + encodeURIComponent(f.q)) : null; renderLibraryRows(); }, 250); };
  for (const [id, k] of [['fstatus', 'status'], ['ftag', 'tag'], ['flang', 'lang'], ['faudio', 'audio'], ['fsort', 'sort']]) $('#' + id).onchange = (e) => { f[k] = e.target.value; renderLibraryRows(); };
  renderLibraryRows();
}

function filtered() {
  const f = S.f; const q = f.q.toLowerCase();
  let v = S.meetings.filter((x) => {
    const m = x.meeting;
    if (f.q && !(m.title.toLowerCase().includes(q) || (x.tags || []).some((t) => t.toLowerCase().includes(q)) || (f.hits || []).includes(m.id))) return false;
    if (f.status && !(f.status === 'transcribing' ? busy(m, x.progress) : m.status === f.status)) return false;
    if (f.tag && !(x.tags || []).includes(f.tag)) return false;
    if (f.lang && x.language !== f.lang) return false;
    if (f.audio && ((x.storage.audio_total > 0) !== (f.audio === '1'))) return false;
    return true;
  });
  const by = { new: (a, b) => b.meeting.started_at - a.meeting.started_at, old: (a, b) => a.meeting.started_at - b.meeting.started_at,
    long: (a, b) => b.meeting.duration_ms - a.meeting.duration_ms, big: (a, b) => b.size - a.size, title: (a, b) => a.meeting.title.localeCompare(b.meeting.title) }[f.sort];
  return v.sort(by);
}

function renderLibraryRows() {
  const el = $('#rows'); if (!el) return;
  const items = filtered();
  for (const id of [...S.sel]) if (!S.meetings.some((x) => x.meeting.id === id)) S.sel.delete(id);
  const total = items.reduce((a, x) => a + x.size, 0);
  $('#libcount').textContent = `${items.length} · ${fmtSize(total)}`;
  if (!S.meetings.length) { el.innerHTML = `<div class="empty">${esc(T('empty'))}</div>`; renderBatch(); return; }
  if (!items.length) { el.innerHTML = `<div class="empty">${esc(T('noMatch'))}</div>`; renderBatch(); return; }
  const all = items.every((x) => S.sel.has(x.meeting.id));
  el.innerHTML = `<table class="list"><thead><tr><th style="width:28px"><input type="checkbox" id="selall" ${all ? 'checked' : ''}></th>
    <th>${esc(T('colTitle'))}</th><th class="hide-sm">${esc(T('colDate'))}</th><th class="r">${esc(T('colDur'))}</th><th class="r hide-sm">${esc(T('colSpk'))}</th>
    <th>${esc(T('colStatus'))}</th><th class="r hide-sm">${esc(T('colAudio'))}</th><th class="r hide-sm">${esc(T('colText'))}</th></tr></thead><tbody>
    ${items.map((x) => { const m = x.meeting; const st = x.storage; const txt = st.transcript + st.minutes + st.corrections;
      return `<tr class="${S.sel.has(m.id) ? 'sel' : ''}" data-id="${esc(m.id)}"><td><input type="checkbox" class="sel" ${S.sel.has(m.id) ? 'checked' : ''}></td>
      <td><div class="title">${esc(m.title)}</div><div class="row" style="gap:4px;margin-top:3px">${(x.tags || []).map((t) => `<span class="chip tag">${esc(t)}</span>`).join('')}
        ${x.language ? `<span class="chip">${esc(x.language)}</span>` : ''}</div></td>
      <td class="small muted hide-sm num">${esc(fmtDate(m.started_at))}</td><td class="r small num">${esc(fmtDur(m.duration_ms))}</td>
      <td class="r small hide-sm num">${x.speakers || '—'}</td><td>${statusChip(m, x.progress)}</td>
      <td class="r small hide-sm num">${st.audio_total ? fmtSize(st.audio_total) : `<span class="muted">—</span>`}</td>
      <td class="r small hide-sm num">${fmtSize(txt)}</td></tr>`; }).join('')}</tbody></table>`;
  $('#selall').onchange = (e) => { items.forEach((x) => e.target.checked ? S.sel.add(x.meeting.id) : S.sel.delete(x.meeting.id)); renderLibraryRows(); };
  $$('tr[data-id]', el).forEach((tr) => {
    $('.sel', tr).onchange = (e) => { e.target.checked ? S.sel.add(tr.dataset.id) : S.sel.delete(tr.dataset.id); renderLibraryRows(); };
    $('.title', tr).onclick = () => { location.hash = '#/m/' + tr.dataset.id; };
  });
  renderBatch();
}

function renderBatch() {
  const el = $('#batch'); if (!el) return;
  if (!S.sel.size) { el.innerHTML = ''; return; }
  const ids = [...S.sel];
  el.innerHTML = `<div class="batchbar row"><b>${esc(T('selected', { n: ids.length }))}</b><a id="bclr" class="small">${esc(T('clearSel'))}</a><span class="spacer"></span>
    <button id="btag">${esc(T('addTag'))}</button><button id="buntag">${esc(T('removeTag'))}</button><button id="bexp">${esc(T('exportZip'))}</button><button id="bsum" ${ids.length < 2 ? 'disabled' : ''}>${esc(T('sumSel'))}</button>
    <button id="bregen">${esc(T('regenerate'))}</button><button id="bretr">${esc(T('retranscribe'))}</button>
    <button id="bdelaudio">${esc(T('deleteAudio'))}</button><button id="bdel" class="danger">${esc(T('del'))}</button></div>`;
  const run = async (action, extra = {}) => {
    try { const r = await post('/api/batch', { ids, action, ...extra });
      toast(`${T('done')} ${r.ok}/${ids.length}${r.freed ? ' · ' + T('freed', { s: fmtSize(r.freed) }) : ''}${r.errors.length ? ' · ' + r.errors[0].error : ''}`, 4000);
      if (action === 'delete') S.sel.clear(); await loadList(); renderLibrary($('#main'), ''); render(); } catch (e) { toast(e.message); }
  };
  $('#bclr').onclick = () => { S.sel.clear(); renderLibraryRows(); };
  $('#btag').onclick = async () => { const t = await ask(T('tagPrompt')); if (t) run('add_tag', { tag: t }); };
  $('#buntag').onclick = async () => { const t = await ask(T('tagPrompt')); if (t) run('remove_tag', { tag: t }); };
  $('#bregen').onclick = () => run('regenerate');
  $('#bretr').onclick = async () => { if (await confirmBox(T('confirmRetrans'))) run('retranscribe'); };
  $('#bdelaudio').onclick = async () => { if (await confirmBox(T('confirmDelAudio', { n: ids.length }))) run('delete_audio'); };
  $('#bdel').onclick = async () => { if (await confirmBox(T('confirmDel', { n: ids.length }))) run('delete'); };
  $('#bexp').onclick = () => exportDialog(ids);
  $('#bsum').onclick = () => { location.hash = '#/cross/' + encodeURIComponent('ids:' + ids.join(',')); };
}

function exportDialog(ids) {
  modal(`<h3>${esc(T('exportZip'))} · ${ids.length}</h3><div class="muted small">${esc(T('formats'))}</div>
    <div class="row" style="margin:10px 0">${Object.keys(FMT).map((f) => `<label class="switch"><input type="checkbox" value="${f}" ${f === 'docx' || f === 'md' ? 'checked' : ''}> ${FMT[f]}</label>`).join('')}</div>
    <div class="row"><select id="zl" style="width:auto"><option value="">${esc(T('noTl'))}</option>${TARGETS.map(([c, n]) => `<option value="${c}">${esc(T('withTl'))} · ${esc(n)}</option>`).join('')}</select>
      <select id="zm" style="width:auto"><option value="bilingual">${esc(T('bilingual'))}</option><option value="only">${esc(T('tlOnly'))}</option></select></div>
    <div class="row" style="margin-top:16px"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('download'))}</button></div>`,
  (bg, close) => { $('#mc', bg).onclick = close; $('#mo', bg).onclick = () => {
    const fmt = $$('input:checked', bg).map((i) => i.value).join(','); if (!fmt) return; const zl = $('#zl', bg).value;
    const url = `/api/export.zip?ids=${encodeURIComponent(ids.join(','))}&fmt=${fmt}${zl ? `&lang=${zl}&mode=${$('#zm', bg).value}` : ''}`; close();
    if (fmt.includes('pdf')) V1.download(url); else location.href = url; }; });
}

// ---------------- new meeting ----------------
function renderNew(main, menu) {
  if (S.rec) return;
  const secure = window.isSecureContext;
  main.innerHTML = `<div class="page narrow"><div class="head">${menu}<h2>${esc(T('newMeeting'))}</h2></div>
    <div class="card"><label class="f" style="margin-top:0">${esc(T('title'))}</label><input type="text" id="ntitle" placeholder="${esc(fmtDate(Date.now()))}">
      <div class="row" style="margin-top:12px">
        <label class="small">${esc(T('speakers'))} <select id="nspk" style="width:auto">${['0', '1', '2', '3', '4', '5', '6', '8', '10'].map((v) => `<option value="${v}">${v === '0' ? esc(T('auto')) : v === '1' ? esc(T('oneSpk')) : v}</option>`).join('')}</select></label>
        <label class="small switch"><input type="checkbox" id="ncloud" checked> ${esc(T('allowCloud'))}</label></div>
      <div class="row" style="margin-top:8px"><label class="small">${esc(T('meetingType'))} <select id="ntpl" style="width:auto"></select></label></div></div>
    <div class="card"><h3>${esc(T('record'))}</h3>${secure ? '' : `<p class="notice">${esc(T('secureCtx'))}</p>`}
      <label class="small switch" style="display:flex"><input type="checkbox" id="nlive" ${secure ? '' : 'disabled'}> ${esc(T('liveOpt'))}</label>
      <div class="row small" id="nlivebox" hidden style="margin:6px 0 4px 24px">${esc(T('liveTl'))}
        <select id="nlivelang" style="width:auto"><option value="">${esc(T('liveNoTl'))}</option>${langOptions(localStorage.mraTl || '')}</select>
        <span class="muted tiny" id="nlivenote"></span></div>
      <label class="small switch"><input type="checkbox" id="ntab" ${secure && SelfCheck.canShareAudio() ? '' : 'disabled'}> ${esc(T('captureTab'))}</label>
      <div class="row" style="margin-top:16px;gap:20px"><button class="rec-btn" id="brec" ${secure ? '' : 'disabled'}>${esc(T('start'))}</button>
        <button id="bcheck" ${secure ? '' : 'disabled'}>${esc(T('scOpen'))}</button>
        <div><div class="timer num" id="rtime">00:00:00</div><div class="row tiny muted"><span class="sc-who">${esc(T('scMe'))}</span><div class="meter"><div id="rlvl"></div></div></div>
          <div class="row tiny muted" id="rtab" hidden><span class="sc-who">${esc(T('scThem'))}</span><div class="meter"><div id="rlvl2"></div></div></div></div></div>
      <p id="radv" class="small muted" hidden></p><div id="rwarn"></div><p id="rerr" class="error small"></p><div id="caps" class="caps" hidden></div></div>
    <div class="card"><h3>${esc(T('upload'))}</h3><label class="drop" id="drop"><input type="file" id="nfile" hidden accept="audio/*,video/*,.m4a,.mp3,.wav,.webm,.ogg,.aac,.flac,.mp4">
      ${esc(T('dropHere'))}<div class="tiny" style="margin-top:6px">≤ ${S.me.max_upload_mb} MB · ≤ ${S.me.max_minutes} min</div></label></div>
    <div id="up" class="card" hidden><div class="small" id="uptext"></div><div class="progress"><div id="upbar" style="width:0"></div></div></div></div>`;
  const advise = () => SelfCheck.advice().then((a) => { const el = $('#radv'); if (el) { el.hidden = !a || !!S.rec; el.textContent = a ? T('scAdvice_' + a) : ''; } }, () => {});
  if (secure) { advise(); navigator.mediaDevices.ondevicechange = advise; }
  $('#bcheck').onclick = () => SelfCheck.open((tab) => { if (S.rec) return; $('#ntab').checked = tab; startRecording(); });
  $('#brec').onclick = () => (S.rec ? stopRecording() : startRecording());
  api('/api/ai/templates').then((r) => { const el = $('#ntpl'); if (!el) return; const last = localStorage.mraTpl || 'general';
    el.innerHTML = r.templates.map((t) => `<option value="${esc(t.id)}" ${t.id === last ? 'selected' : ''}>${esc(t.name)}</option>`).join('');
    el.onchange = () => { localStorage.mraTpl = el.value; }; }).catch(() => {});
  const syncLive = () => { $('#nlivebox').hidden = !$('#nlive').checked; const local = !$('#ncloud').checked;
    $('#nlivelang').disabled = local; if (local) $('#nlivelang').value = ''; $('#nlivenote').textContent = local ? T('liveLocal') : ''; };
  $('#nlive').onchange = syncLive; $('#ncloud').onchange = syncLive; syncLive();
  $('#nfile').onchange = (e) => { const f = e.target.files[0]; if (f) uploadMeeting({ file: f }); };
  const d = $('#drop');
  d.ondragover = (e) => { e.preventDefault(); d.classList.add('over'); }; d.ondragleave = () => d.classList.remove('over');
  d.ondrop = (e) => { e.preventDefault(); d.classList.remove('over'); const f = e.dataTransfer.files[0]; if (f) uploadMeeting({ file: f }); };
}

function pickMime() { for (const m of ['audio/webm;codecs=opus', 'audio/ogg;codecs=opus', 'audio/mp4', 'audio/webm']) if (window.MediaRecorder?.isTypeSupported(m)) return m; return ''; }

async function startRecording() {
  $('#rerr').textContent = ''; const kept = SelfCheck.take(), wantTab = $('#ntab').checked; let mic = kept.mic, tab = wantTab ? kept.tab : null;
  if (!tab) SelfCheck.stopStream(kept.tab);
  // Without a microphone the other side can still be recorded, if it is already shared (C5).
  if (!mic) try { mic = await SelfCheck.openMic(); } catch (e) { $('#rerr').textContent = T('micDenied'); if (!tab) return; }
  if (wantTab && !tab) {
    try { tab = (await SelfCheck.openTab()).stream; if (!tab) $('#rerr').textContent = T('tabNoAudio'); }
    catch (e) { $('#rerr').textContent = T('tabNoAudio'); }
  }
  const mime = pickMime();
  const mk = (stream) => { const chunks = []; const r = new MediaRecorder(stream, mime ? { mimeType: mime, audioBitsPerSecond: 32000 } : {});
    r.ondataavailable = (e) => e.data.size && chunks.push(e.data); r.start(1000); return { r, chunks, stream }; };
  const ctx = new AudioContext();
  // Levels and the silence alarm (C7).
  const t0 = performance.now(), heard = [null, null], watch = new SelfCheck.SilenceWatch(), warn = { mic: !mic && 'scMissing_mic', system: wantTab && !tab && 'scMissing_system' };
  const showWarn = () => { const el = $('#rwarn'); if (el) el.innerHTML = Object.values(warn).filter(Boolean).map((k) => `<p class="notice small" role="status">${esc(T(k))}</p>`).join(''); };
  [[mic, '#rlvl'], [tab, '#rlvl2']].forEach(([stream, bar], i) => { if (stream) SelfCheck.meter(ctx, stream, (db) => {
    const now = performance.now() - t0; if (db > SelfCheck.SILENT_DB) heard[i] = now;
    const el = $(bar); if (el) el.style.width = Math.max(0, Math.min(100, (db + 60) / 0.6)) + '%';
    for (const [k, silent] of watch.check(now, heard)) if (k === 'mic' ? mic : tab && warn.system !== 'scEnded') { warn[k] = silent && 'scSilent_' + k; showWarn(); } }); });
  if (tab) tab.getAudioTracks()[0].onended = () => { if (S.rec) { warn.system = 'scEnded'; showWarn(); } };
  $('#rtab').hidden = !tab; $('#radv').hidden = true; $('#bcheck').hidden = true; showWarn();
  S.rec = { mic: mic ? mk(mic) : null, tab: tab ? mk(tab) : null, t0: Date.now(), ctx, mime, title: $('#ntitle').value, spk: $('#nspk').value, cloud: $('#ncloud').checked, tpl: $('#ntpl') ? $('#ntpl').value : '' };
  // Live captions: decided now, before recording starts (PRD 5.8 T6); the options lock below.
  if ($('#nlive').checked && mic) { const lang = $('#ncloud').checked ? $('#nlivelang').value : ''; if (lang) localStorage.mraTl = lang; S.rec.live = startLive(ctx, mic, lang); }
  ['#nlive', '#nlivelang', '#ncloud', '#ntab', '#nspk'].forEach((q) => { const el = $(q); if (el) el.disabled = true; });
  try { S.rec.lock = await navigator.wakeLock?.request('screen'); } catch (e) { /* optional */ }
  window.onbeforeunload = () => T('leaveWarn');
  const btn = $('#brec'); btn.textContent = T('stop'); btn.classList.add('stop');
  const tick = () => { if (!S.rec) return;
    const t = $('#rtime'); const ms = Date.now() - S.rec.t0; if (t) t.textContent = fmtTs(ms);
    if (ms > S.me.max_minutes * 60000) { toast(T('tooLong')); stopRecording(); return; }
    requestAnimationFrame(tick); };
  tick();
}

// Streams 16 kHz Int16 mic audio to the server and shows captions as they come.
function startLive(ctx, stream, lang) {
  const L = { lang, caps: new Map(), ws: null, done: null, lagged: false };
  const box = $('#caps'); box.hidden = false; box.innerHTML = `<div class="muted tiny">${esc(T('liveCaps'))}${lang ? ' · ' + esc(langName(lang)) : ''}</div>`;
  const render = () => { const list = [...L.caps.values()].slice(-8);
    box.innerHTML = `<div class="muted tiny">${esc(T('liveCaps'))}${lang ? ' · ' + esc(langName(lang)) : ''}</div>` + (L.lagged ? `<p class="notice small">${esc(T('liveLag'))}</p>` : '') +
      list.map((c) => `<div class="cap"><span class="ts num">${fmtTs(c.start_ms)}</span> ${esc(c.text)}${c.translation ? `<div class="tl">${esc(c.translation)}</div>` : ''}</div>`).join('');
    box.scrollTop = box.scrollHeight; };
  const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/live?lang=${encodeURIComponent(lang)}`);
  ws.binaryType = 'arraybuffer'; L.ws = ws;
  L.done = new Promise((res) => { L.resolve = res; });
  ws.onmessage = (e) => { let m; try { m = JSON.parse(e.data); } catch (x) { return; }
    if (m.type === 'caption') { L.caps.set(m.seq, { start_ms: m.start_ms, end_ms: m.end_ms, text: m.text, translation: '' }); render(); }
    else if (m.type === 'translation') { const c = L.caps.get(m.seq); if (c) { c.translation = m.text; render(); } }
    else if (m.type === 'lag') { L.lagged = true; render(); }
    else if (m.type === 'error') { const el = $('#rerr'); if (el) el.textContent = m.message; }
    else if (m.type === 'done') L.resolve(); };
  ws.onclose = () => L.resolve();
  const src = ctx.createMediaStreamSource(stream); const proc = ctx.createScriptProcessor(4096, 1, 1);
  const ratio = ctx.sampleRate / 16000; let carry = 0;
  proc.onaudioprocess = (e) => { if (ws.readyState !== 1) return; const x = e.inputBuffer.getChannelData(0);
    const n = Math.floor((x.length - carry) / ratio); const out = new Int16Array(Math.max(0, n));
    for (let i = 0; i < n; i++) { const a = Math.floor(carry + i * ratio), b = Math.min(x.length, Math.floor(carry + (i + 1) * ratio)); let sum = 0;
      for (let j = a; j < b; j++) sum += x[j]; const v = sum / Math.max(1, b - a); out[i] = Math.max(-32768, Math.min(32767, v * 32767)); }
    carry = carry + n * ratio - x.length; if (carry < 0) carry = 0; ws.send(out.buffer); };
  const mute = ctx.createGain(); mute.gain.value = 0; src.connect(proc); proc.connect(mute); mute.connect(ctx.destination);
  L.stop = async () => { proc.disconnect(); if (ws.readyState === 1) ws.send(JSON.stringify({ type: 'stop' }));
    box.insertAdjacentHTML('beforeend', `<div class="muted tiny">${esc(T('liveWait'))}</div>`);
    await Promise.race([L.done, new Promise((r) => setTimeout(r, 15000))]); try { ws.close(); } catch (x) { /* */ }
    return { lang, captions: [...L.caps.values()] }; };
  return L;
}

async function stopRecording() {
  const rec = S.rec; if (!rec) return; S.rec = null;
  const stop = (x) => new Promise((res) => { if (!x) return res(null); x.r.onstop = () => res(new Blob(x.chunks, { type: x.r.mimeType || rec.mime })); x.r.stop(); x.stream.getTracks().forEach((t) => t.stop()); });
  // Stop recording first: the last captions can take up to 15 s to arrive.
  const blobs = Promise.all([stop(rec.mic), stop(rec.tab)]);
  if (rec.live) { $('#brec').disabled = true; rec.liveResult = await rec.live.stop(); }
  const [micBlob, tabBlob] = await blobs;
  rec.ctx.close(); rec.lock?.release?.(); window.onbeforeunload = null;
  const ext = (rec.mime || '').includes('mp4') ? 'm4a' : (rec.mime || '').includes('ogg') ? 'ogg' : 'webm';
  await uploadMeeting({ mic: micBlob, system: tabBlob, ext, meta: rec });
}

function uploadMeeting({ file, mic, system, ext, meta }) {
  const fd = new FormData();
  fd.append('title', meta ? meta.title : $('#ntitle').value);
  fd.append('num_speakers', meta ? meta.spk : $('#nspk').value);
  fd.append('cloud_policy', (meta ? meta.cloud : $('#ncloud').checked) ? 'allow_cloud' : 'local_only');
  if (file) fd.append('file', file, file.name);
  if (mic) fd.append('mic', mic, 'mic.' + ext);
  if (system) fd.append('system', system, 'system.' + ext);
  if (meta && meta.liveResult) fd.append('live_captions', JSON.stringify(meta.liveResult));
  const tpl = meta ? meta.tpl : $('#ntpl') && $('#ntpl').value; if (tpl) fd.append('template', tpl);
  $('#up').hidden = false;
  return new Promise((resolve) => {
    const x = new XMLHttpRequest(); x.open('POST', '/api/meetings');
    x.upload.onprogress = (e) => { if (e.lengthComputable) { const p = Math.round(100 * e.loaded / e.total); $('#upbar').style.width = p + '%'; $('#uptext').textContent = `${T('uploading')} ${p}%`; } };
    x.onload = async () => { let d = {}; try { d = JSON.parse(x.responseText); } catch (e) { /* */ }
      if (x.status === 200 && d.id) { await loadList(); location.hash = '#/m/' + d.id; }
      else $('#uptext').innerHTML = `<span class="error">${esc(d.error || x.statusText || 'upload failed')}</span>`; resolve(); };
    x.onerror = () => { $('#uptext').innerHTML = `<span class="error">network error</span>`; resolve(); };
    x.send(fd);
  });
}

// ---------------- meeting detail ----------------
async function openMeeting(id, main, menu, line) {
  if (!S.detail || S.detail.meeting.id !== id) { S.tab = 'ai'; S.tlView = ''; S.tl = {}; S.ai = null; S.aiTpl = ''; }
  S.menu = menu;
  try { S.detail = await api('/api/meetings/' + id); } catch (e) { location.hash = '#/library'; return; }
  renderDetail(); schedulePoll();
  if (line && /^\d+$/.test(line)) setTimeout(() => jumpTo(+line), 50);
}

async function refresh() { S.detail = await api('/api/meetings/' + S.detail.meeting.id); if (S.ai && S.ai.id === S.detail.meeting.id) await loadAi(S.ai.id); await loadList(); renderRecent(); renderDetail(); }

function renderDetail() {
  const main = $('#main'); const d = S.detail; if (!main || !d) return;
  const m = d.meeting, p = d.progress, isBusy = busy(m, p);
  const pct = p && p.total ? Math.round(100 * p.done / p.total) : 0;
  const tracks = d.storage.audio.filter((t) => t.exists);
  const playing = $('#aud'); const keepTime = playing ? playing.currentTime : 0; const keepSrc = playing ? playing.dataset.kind : null;
  main.innerHTML = `<div class="page"><div class="row small">${S.menu || ''}<a href="#/library">‹ ${esc(T('back'))}</a></div>
    <div class="head" style="margin-top:8px"><h2 id="mtitle" style="cursor:text" title="✎">${esc(m.title)}</h2>${statusChip(m, p)}</div>
    <div class="muted small num">${esc(fmtDate(m.started_at))} · ${esc(fmtDur(m.duration_ms))} · ${d.segments.length} ${esc(T('lines'))}${d.language ? ' · ' + esc(d.language) : ''}
      ${(() => { const u = d.ai_usage || []; const t = u.reduce((a, g) => a + g.tokens_in + g.tokens_out, 0); if (!t) return '';
        const c = {}; u.forEach((g) => Object.entries(g.cost).forEach(([k, v]) => { c[k] = (c[k] || 0) + v; }));
        return ` · ${esc(T('usage'))} ${fmtTok(t)} tokens${Object.values(c).some((v) => v > 0) ? ' ≈ ' + esc(costText(c)) : ''}`; })()}
      · ${fmtSize(d.storage.audio_total + d.storage.transcript + d.storage.minutes + d.storage.corrections)}${timingText(d.timings)}</div>
    <div class="row" style="margin-top:10px;gap:6px" id="tags">${(d.tags || []).map((t) => `<span class="chip tag">${esc(t)}<button data-t="${esc(t)}">×</button></span>`).join('')}
      <button class="ghost small" id="addtag">${esc(T('addTagShort'))}</button><span class="spacer"></span>
      <select id="mpol" class="small" style="width:auto" aria-label="${esc(T('policyCloud'))}">${[['local_only', 'policyLocal'], ['allow_cloud', 'policyCloud']].map(([v, k]) => `<option value="${v}" ${v === m.cloud_policy ? 'selected' : ''}>${esc(T(k))}</option>`).join('')}</select></div>
    ${isBusy ? `<div class="progress"><div style="width:${pct}%"></div></div>` : ''}
    ${d.error ? `<p class="error small">${esc(d.error)}</p>` : ''}
    <div class="row" style="margin-top:12px">
      <button id="bregen" ${isBusy ? 'disabled' : ''}>${esc(T('regenerate'))}</button>
      <button id="bretr" ${isBusy || !tracks.length ? 'disabled' : ''}>${esc(T('retranscribe'))}</button>
      ${d.corrections.some((c) => c.source === 'llm' && c.status === 'applied') ? `<button id="bundo">${esc(T('undoAi'))}</button>` : ''}
      <span class="spacer"></span>
      ${Object.keys(FMT).map((f) => `<a class="small" href="/api/meetings/${esc(m.id)}/export/${f}${tlQuery()}">${FMT[f]}</a>`).join('')}
      <button id="bpush" ${isBusy || !d.summary ? 'disabled' : ''}>${esc(T('pushBtn'))}</button>
      <button id="bdel" class="danger" ${isBusy ? 'disabled' : ''}>${esc(T('del'))}</button></div>
    ${tracks.length ? `<div class="player">${tracks.length > 1 ? `<select id="trk" style="width:auto">${tracks.map((t) => `<option value="${t.kind}" ${t.kind === keepSrc ? 'selected' : ''}>${esc(T(t.kind))}</option>`).join('')}</select>` : ''}
      <audio id="aud" controls preload="metadata"></audio></div>` : ''}
    ${tlBar(d)}
    <div id="chbar"></div>
    <div class="tabs">${['ai', 'minutes', 'transcript', 'analysis', ...(d.live_captions ? ['liveCaps'] : []), 'files'].map((t) => `<button data-t="${t}" class="${S.tab === t ? 'active' : ''}">${esc(T(t))}</button>`).join('')}</div>
    <div id="tabbody"></div></div>`;
  if (tracks.length) {
    const a = $('#aud'); const kind = keepSrc && tracks.some((t) => t.kind === keepSrc) ? keepSrc : tracks[0].kind;
    a.dataset.kind = kind; a.src = `/api/meetings/${m.id}/audio/${kind}`; if (keepTime) a.currentTime = keepTime;
    if ($('#trk')) $('#trk').onchange = (e) => { const t = a.currentTime; a.dataset.kind = e.target.value; a.src = `/api/meetings/${m.id}/audio/${e.target.value}`; a.currentTime = t; };
    a.ontimeupdate = () => highlightNow(a.currentTime * 1000);
  }
  $$('.tabs button').forEach((b) => b.onclick = () => { S.tab = b.dataset.t; renderTab(); $$('.tabs button').forEach((x) => x.classList.toggle('active', x === b)); });
  $('#mtitle').onclick = async () => { const t = await ask(T('title'), m.title); if (t) { await api('/api/meetings/' + m.id, { method: 'PATCH', body: JSON.stringify({ title: t }) }); refresh(); } };
  $$('#tags button[data-t]').forEach((b) => b.onclick = async () => { await api('/api/meetings/' + m.id, { method: 'PATCH', body: JSON.stringify({ tags: d.tags.filter((x) => x !== b.dataset.t) }) }); refresh(); });
  $('#addtag').onclick = async () => { const t = await ask(T('tagPrompt')); if (t) { await api('/api/meetings/' + m.id, { method: 'PATCH', body: JSON.stringify({ tags: [...(d.tags || []), t] }) }); refresh(); } };
  $('#bregen').onclick = async () => { try { await post(`/api/meetings/${m.id}/reprocess`); await refresh(); schedulePoll(); } catch (e) { toast(e.message); } };
  $('#bretr').onclick = async () => { if (!(await confirmBox(T('confirmRetrans')))) return; try { await post(`/api/meetings/${m.id}/retranscribe`); await refresh(); schedulePoll(); } catch (e) { toast(e.message); } };
  $('#bpush').onclick = () => V1.pushDialog(m.id);
  $('#mpol').onchange = async (e) => { const v = e.target.value;
    if (v === 'allow_cloud' && !(await confirmBox(T('policyAsk')))) { e.target.value = m.cloud_policy; return; }
    try { await api('/api/meetings/' + m.id, { method: 'PATCH', body: JSON.stringify({ cloud_policy: v }) }); } catch (err) { toast(err.message); } refresh(); };
  bindPdf(main);
  if ($('#bundo')) $('#bundo').onclick = async () => { await post(`/api/meetings/${m.id}/undo-ai`); refresh(); };
  $('#bdel').onclick = async () => { if (!(await confirmBox(T('confirmDel', { n: 1 })))) return;
    try { await api('/api/meetings/' + m.id, { method: 'DELETE' }); await loadList(); location.hash = '#/library'; } catch (e) { toast(e.message); } };
  bindTlBar(d);
  renderTab();
  renderChBar();
}

const bindPdf = (el) => $$('a[href*="/export/pdf"]', el).forEach((a) => a.onclick = (e) => { e.preventDefault(); V1.download(a.href); });

// ---- translation (PRD 5.8) ----
// S.tlView: '' (original) or 'only:<lang>' / 'bi:<lang>'; S.tl caches fetched translations by lang.
function tlState() { const v = S.tlView || ''; const [mode, lang] = v.split(':'); return { mode: lang ? mode : '', lang: lang || '' }; }
function tlQuery() { const t = tlState(); return t.lang ? `?lang=${encodeURIComponent(t.lang)}&mode=${t.mode === 'only' ? 'only' : 'bilingual'}` : ''; }
function tlBar(d) {
  const tr = d.translations || { languages: [] }; const p = tr.progress;
  if (S.tlView && !tr.languages.some((l) => l.lang === tlState().lang)) S.tlView = '';
  const local = d.meeting.cloud_policy === 'local_only';
  const views = [`<option value="">${esc(T('original'))}</option>`].concat(tr.languages.flatMap((l) => [
    `<option value="only:${l.lang}" ${S.tlView === 'only:' + l.lang ? 'selected' : ''}>${esc(T('tlOnly'))} · ${esc(langName(l.lang))}</option>`,
    `<option value="bi:${l.lang}" ${S.tlView === 'bi:' + l.lang ? 'selected' : ''}>${esc(T('bilingual'))} · ${esc(langName(l.lang))}</option>`]));
  const cur = tr.languages.find((l) => l.lang === tlState().lang);
  const stale = cur ? cur.stale + (cur.total - cur.lines - cur.stale) : 0;
  return `<div class="tlbar row">
    ${tr.languages.length ? `<label class="small muted">${esc(T('view'))} <select id="tlview" style="width:auto">${views.join('')}</select></label>` : ''}
    <span class="spacer"></span>
    ${p && p.running ? `<span class="small">${esc(T('translating'))} ${esc(langName(p.lang))} ${p.total ? Math.round(100 * p.done / p.total) : 0}%</span>` : ''}
    ${p && !p.running && p.error ? `<span class="small error">${esc(T('tlFailed'))}${esc(p.error)}</span>` : ''}
    ${cur && stale > 0 && !(p && p.running) ? `<span class="small muted">${esc(T('tlStaleN', { n: stale }))}</span>` : ''}
    <button id="btl" ${local || (p && p.running) || busy(d.meeting, d.progress) ? 'disabled' : ''} title="${esc(local ? T('tlLocal') : '')}">${esc(T('translate'))}…</button>
    ${cur ? `<button class="ghost small" id="btldel" title="${esc(T('tlDelete'))}">✕</button>` : ''}</div>
    ${local ? `<p class="muted tiny">${esc(T('tlLocal'))}</p>` : ''}`;
}
function bindTlBar(d) {
  const id = d.meeting.id;
  if ($('#tlview')) $('#tlview').onchange = async (e) => { S.tlView = e.target.value; await ensureTl(id); renderDetail(); };
  if ($('#btl')) $('#btl').onclick = () => {
    if (!d.llm_configured) { toast(T('tlNoKey'), 4000); return; }
    const def = tlState().lang || localStorage.mraTl || (LI === 0 ? 'en' : 'zh');
    modal(`<h3>${esc(T('translate'))}</h3><label class="f">${esc(T('targetLang'))}</label><select id="tll">${langOptions(def)}</select>
      <div class="row" style="margin-top:16px"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('translate'))}</button></div>`,
    (bg, close) => { $('#mc', bg).onclick = close; $('#mo', bg).onclick = async () => { const lang = $('#tll', bg).value; localStorage.mraTl = lang; close();
      try { await post(`/api/meetings/${id}/translate`, { lang }); S.tlView = 'bi:' + lang; delete S.tl[lang]; await refresh(); schedulePoll(); } catch (e) { toast(e.message, 5000); } }; });
  };
  if ($('#btldel')) $('#btldel').onclick = async () => { const lang = tlState().lang; if (!(await confirmBox(T('tlDelete') + ' · ' + langName(lang)))) return;
    await api(`/api/meetings/${id}/translation/${lang}`, { method: 'DELETE' }); S.tlView = ''; delete S.tl[lang]; refresh(); };
}
async function ensureTl(id) { const { lang } = tlState(); if (!lang) return null; S.tl = S.tl || {};
  if (!S.tl[lang] || S.tl[lang].id !== id) { S.tl[lang] = await api(`/api/meetings/${id}/translation/${lang}`); S.tl[lang].id = id; }
  return S.tl[lang]; }
const curTl = () => { const { lang } = tlState(); return lang && S.tl && S.tl[lang] && S.tl[lang].id === S.detail.meeting.id ? S.tl[lang] : null; };

async function renderLive(body, d) {
  body.innerHTML = `<p class="muted">…</p>`;
  const r = await api(`/api/meetings/${d.meeting.id}/live-captions`);
  if (!r.captions.length) { body.innerHTML = `<p class="muted">${esc(T('liveNone'))}</p>`; return; }
  body.innerHTML = `<div class="row"><p class="muted small" style="margin:0">${esc(T('liveSaved'))}${r.lang ? ' · ' + esc(langName(r.lang)) : ''}</p><span class="spacer"></span>
    <a class="small" href="/api/meetings/${esc(d.meeting.id)}/live-captions?fmt=txt">${esc(T('download'))} TXT</a></div>
    <div class="card" style="padding:10px;margin-top:8px">${r.captions.map((c) => `<div class="seg live" data-start="${c.start_ms}"><div class="ts num">${fmtTs(c.start_ms)}</div>
      <div class="txt" style="grid-column: 2 / 4">${esc(c.text)}${c.translation ? `<div class="tl">${esc(c.translation)}</div>` : ''}</div></div>`).join('')}</div>`;
  $$('.seg .ts', body).forEach((el) => el.onclick = () => seek(+el.parentElement.dataset.start));
}

function fmtSecs(x) { x = Math.round(x); return x < 60 ? `${x}s` : `${Math.floor(x / 60)}m ${x % 60}s`; }
function timingText(t) {
  if (!t || !t.total) return '';
  const sum = (pre) => Object.entries(t).filter(([k]) => k.startsWith(pre)).reduce((a, [, v]) => a + v, 0);
  const parts = [[T('tAsr'), sum('asr:')], [T('tDiar'), sum('diarize:')]].filter((p) => p[1] > 0).map(([n, v]) => `${n} ${fmtSecs(v)}`);
  return ` · ${esc(T('took'))} ${fmtSecs(t.total)}${parts.length ? ` (${esc(parts.join(' · '))})` : ''}`;
}

function renderTab() {
  const body = $('#tabbody'), d = S.detail; if (!body) return;
  if (S.tab === 'liveCaps' && !d.live_captions) S.tab = 'minutes';
  const go = () => ({ minutes: renderMinutes, transcript: renderTranscript, analysis: renderAnalysis, files: renderFiles, liveCaps: renderLive, ai: renderAi })[S.tab](body, d);
  if (tlState().lang && !curTl()) ensureTl(d.meeting.id).then(go).catch((e) => { toast(e.message); S.tlView = ''; go(); }); else go();
}

function seek(ms) { const a = $('#aud'); if (!a) return; a.currentTime = Math.max(0, ms / 1000 - 0.3); a.play().catch(() => {}); }
function highlightNow(ms) {
  if (S.tab !== 'transcript') return; let cur = null;
  for (const s of S.detail.segments) { if (s.start_ms <= ms && ms < Math.max(s.end_ms, s.start_ms + 500)) cur = s; }
  $$('.seg.now').forEach((e) => { if (!cur || e.id !== lineId(cur.line_no)) e.classList.remove('now'); });
  if (cur) { const el = document.getElementById(lineId(cur.line_no)); if (el && !el.classList.contains('now')) { el.classList.add('now'); el.scrollIntoView({ block: 'nearest' }); } }
}

const evLinks = (ev) => (ev || []).map((n) => `<a class="ev" data-line="${n}">${lineId(n)}</a>`).join('');

function renderMinutes(body, d) {
  const s = d.summary && d.summary.minutes;
  if (!s) { body.innerHTML = `<p class="muted">${esc(T('processing'))}…</p>`; return; }
  const local = s.source !== 'cloud';
  const tl = curTl(); const tm = tl && tl.minutes; const mode = tlState().mode;
  // pick(original, translated): the text to show for the current view.
  const pick = (o, t) => !tm || t == null ? esc(o) : mode === 'only' ? esc(t || o) : `${esc(o)}${t ? `<div class="tl">${esc(t)}</div>` : ''}`;
  const sec = (title, items, tItems, fn) => items && items.length ? `<div class="card"><h3>${esc(title)}</h3><ul class="items">${items.map((x, i) => fn(x, tItems ? tItems[i] : null)).join('')}</ul></div>` : '';
  body.innerHTML = `${local && !d.llm_configured ? `<p class="notice">${esc(T('noKey'))}</p>` : ''}
    <p class="muted small">${esc(local ? T('localSource') : `${T('cloudSource')} · ${d.summary.model}`)}${tl && tl.minutes_stale ? ` · <span class="error">${esc(T('tlStale'))}</span>` : ''}</p>
    <div class="card"><h3>${esc(T('summary'))}</h3><div>${pick(s.summary, tm && tm.summary)}</div></div>
    ${sec(T('actions'), s.action_items, tm && tm.action_items, (a, t) => `<li>${pick(a.task, t && t.task)} <span class="muted small">· ${esc(T('owner'))}: ${esc(a.owner || '—')}${a.due ? ' · ' + esc(T('due')) + ': ' + esc(mode === 'only' && t && t.due ? t.due : a.due) : ''}</span>${evLinks(a.evidence)}</li>`)}
    ${sec(T('decisions'), s.decisions, tm && tm.decisions, (x, t) => `<li>${pick(x.text, t && t.text)}${evLinks(x.evidence)}</li>`)}
    ${sec(T('risks'), s.risks, tm && tm.risks, (x, t) => `<li>${pick(x.text, t && t.text)}${evLinks(x.evidence)}</li>`)}
    ${sec(T('questions'), s.open_questions, tm && tm.open_questions, (x, t) => `<li>${pick(x.text, t && t.text)}${evLinks(x.evidence)}</li>`)}`;
  $$('a.ev', body).forEach((a) => a.onclick = () => jumpTo(+a.dataset.line));
}

function jumpTo(line) {
  S.tab = 'transcript'; $$('.tabs button').forEach((x) => x.classList.toggle('active', x.dataset.t === 'transcript')); renderTab();
  const el = document.getElementById(lineId(line));
  if (el) { el.scrollIntoView({ block: 'center' }); el.classList.add('flash'); setTimeout(() => el.classList.remove('flash'), 2000); }
  const s = S.detail.segments.find((x) => x.line_no === line); if (s && $('#aud')) { const a = $('#aud'); a.currentTime = s.start_ms / 1000; }
}

function speakerOf(d, seg) {
  const sp = d.speakers.find((x) => x.name === seg.speaker_id);
  const fallback = seg.track_kind === 'system' ? ['对方', '相手', 'Them'][LI] : ['我', '自分', 'Me'][LI];
  return { name: seg.speaker_id || fallback, gender: sp ? sp.gender : '' };
}

function segText(s) {
  const tl = curTl(); if (!tl) return esc(s.text_final);
  const t = tl.lines[s.line_no]; const stale = t && t.stale ? ` <span class="tiny error">${esc(T('tlStale'))}</span>` : '';
  if (tlState().mode === 'only') return t ? esc(t.text) + stale : `${esc(s.text_final)} <span class="tiny muted">${esc(T('tlMissing'))}</span>`;
  return `${esc(s.text_final)}${t ? `<div class="tl">${esc(t.text)}${stale}</div>` : ''}`;
}

function renderTranscript(body, d) {
  if (!d.segments.length) { body.innerHTML = `<p class="muted">${esc(T('processing'))}…</p>`; return; }
  const canPlay = !!$('#aud');
  const auto = d.voice_matches || {};
  body.innerHTML = `${V1.learnBar(d)}${canPlay ? '' : `<p class="muted small">${esc(T('noAudioKept'))}</p>`}<div class="card" style="padding:10px">${d.segments.map((s) => {
    const sp = speakerOf(d, s); const g = sp.gender ? ` title="${esc(T(sp.gender))}"` : ''; const edited = s.text_final !== s.text_raw;
    return `<div class="seg" id="${lineId(s.line_no)}" data-id="${s.id}" data-start="${s.start_ms}"><div class="ts num">${fmtTs(s.start_ms)}</div>
      <div class="spk ${esc(sp.gender)}" data-name="${esc(sp.name)}"${g}>${sp.gender === 'male' ? '♂ ' : sp.gender === 'female' ? '♀ ' : ''}${esc(sp.name)}${sp.name in auto ? `<span class="auto" title="${esc(T('voiceAutoTip'))}">${esc(T('voiceAuto'))}</span>` : ''}</div>
      <div class="txt${edited ? ' edited' : ''}"${edited ? ` title="${esc(T('edited'))} ${esc(s.text_raw)}"` : ''}>${segText(s)}</div>
      <button class="edit" title="✎">✎</button></div>`; }).join('')}</div>`;
  $$('.seg .ts', body).forEach((el) => el.onclick = () => seek(+el.parentElement.dataset.start));
  V1.bindLearnBar();
  $$('.spk', body).forEach((el) => el.onclick = () => { if (d.speakers.some((x) => x.name === el.dataset.name)) V1.speakerDialog(d, el.dataset.name); });
  $$('.seg .edit', body).forEach((b) => b.onclick = () => {
    const row = b.parentElement; const seg = d.segments.find((x) => x.id === +row.dataset.id); const txt = $('.txt', row);
    txt.innerHTML = `<textarea>${esc(seg.text_final)}</textarea><div class="row" style="margin-top:6px"><button class="primary small" data-ok>${esc(T('save'))}</button><button class="small" data-no>${esc(T('cancel'))}</button></div>`;
    const ta = $('textarea', txt); ta.focus();
    $('[data-no]', txt).onclick = () => renderTab();
    $('[data-ok]', txt).onclick = async () => { try { const r = await api(`/api/meetings/${d.meeting.id}/segments/${seg.id}`, { method: 'PUT', body: JSON.stringify({ text: ta.value }) });
      S.learn = r.learn ? { id: d.meeting.id, ...r.learn } : null; await refresh(); } catch (e) { toast(e.message); } };
  });
}

function renderAnalysis(body, d) {
  const a = d.analysis; if (!a) { body.innerHTML = `<p class="muted">${esc(T('processing'))}…</p>`; return; }
  const max = Math.max(1, ...a.talk_time.map((x) => x.ms));
  const gender = (name) => { const s = d.speakers.find((x) => x.name === name); return s && s.gender ? ` <span class="muted small">${esc(T(s.gender))}</span>` : ''; };
  body.innerHTML = `<div class="card"><h3>${esc(T('talkTime'))}</h3>${a.talk_time.map((t) => `<div class="row small" style="margin:7px 0;flex-wrap:nowrap">
      <div style="width:130px">${esc(t.speaker)}${gender(t.speaker)}</div><div style="flex:1"><div class="bar" style="width:${100 * t.ms / max}%"></div></div>
      <div class="num" style="width:120px;text-align:right">${esc(fmtTs(t.ms))} · ${Math.round(100 * t.share)}%</div></div>`).join('')}</div>
    <div class="card"><h3>${esc(T('keywords'))}</h3><div class="row">${a.keywords.map((k) => `<span class="chip">${esc(k.text)} · ${k.count}</span>`).join('')}</div></div>
    <div class="card"><h3>${esc(T('chapters'))}</h3><ul class="items">${a.chapters.map((c) => `<li><a class="ev" data-line="${c.start_line}">${fmtTs(c.start_ms)}</a> ${esc(c.title)}</li>`).join('')}</ul></div>`;
  $$('a.ev', body).forEach((el) => el.onclick = () => jumpTo(+el.dataset.line));
}

function renderFiles(body, d) {
  const st = d.storage, m = d.meeting, ex = st.exports || {};
  const textTotal = st.transcript + st.minutes + st.corrections;
  body.innerHTML = `<div class="card"><h3>${esc(T('audioFiles'))}</h3>
      ${st.audio.length ? `<dl class="sizes">${st.audio.map((t) => `<dt>${esc(T(t.kind))} <span class="tiny">${esc(t.codec || '')}</span></dt>
        <dd class="num">${t.exists ? fmtSize(t.bytes) : `<span class="muted">${esc(T('missing'))}</span>`}</dd>
        <dd>${t.exists ? `<a href="/api/meetings/${esc(m.id)}/audio/${esc(t.kind)}" download>${esc(T('download'))}</a>` : ''}</dd>`).join('')}</dl>` : '<span class="muted">—</span>'}
      ${st.audio_total ? `<div class="row" style="margin-top:12px"><span class="spacer"></span><button class="danger" id="delaudio">${esc(T('deleteAudio'))} · ${fmtSize(st.audio_total)}</button></div>` : ''}</div>
    <div class="card"><h3>${esc(T('textData'))}</h3><dl class="sizes">
      <dt>${esc(T('transcriptText'))}</dt><dd class="num">${fmtSize(st.transcript)}</dd><dd></dd>
      <dt>${esc(T('minutesData'))}</dt><dd class="num">${fmtSize(st.minutes)}</dd><dd></dd>
      <dt>${esc(T('correctionsData'))}</dt><dd class="num">${fmtSize(st.corrections)}</dd><dd></dd>
      ${d.translations_bytes ? `<dt>${esc(T('translations'))} (${esc((d.translations.languages || []).map((l) => langName(l.lang)).join(', '))})</dt><dd class="num">${fmtSize(d.translations_bytes)}</dd><dd></dd>` : ''}
      ${d.live_bytes ? `<dt>${esc(T('liveCaps'))}</dt><dd class="num">${fmtSize(d.live_bytes)}</dd><dd></dd>` : ''}
      <dt><b>${esc(T('total'))}</b></dt><dd class="num"><b>${fmtSize(textTotal + st.audio_total + (d.translations_bytes || 0) + (d.live_bytes || 0))}</b></dd><dd></dd></dl></div>
    <div class="card"><h3>${esc(T('exportsSize'))}</h3><dl class="sizes">
      ${[['docx', 'Word (.docx)'], ['pdf', 'PDF (.pdf)'], ['md', 'Markdown (.md)'], ['txt', 'TXT (.txt)']].map(([f, n]) => `<dt>${n}</dt><dd class="num">${ex[f] == null ? '' : fmtSize(ex[f])}</dd>
        <dd><a href="/api/meetings/${esc(m.id)}/export/${f}">${esc(T('download'))}</a></dd>`).join('')}</dl></div>`;
  bindPdf(body);
  if ($('#delaudio')) $('#delaudio').onclick = async () => { if (!(await confirmBox(T('confirmDelAudio', { n: 1 })))) return;
    const r = await api(`/api/meetings/${m.id}/audio`, { method: 'DELETE' }); toast(T('freed', { s: fmtSize(r.freed) })); refresh(); };
}

// ---------------- storage page ----------------
async function renderStorage(main, menu, exports = false) {
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('storage'))}</h2></div><p class="muted">…</p></div>`;
  const s = await api('/api/storage' + (exports ? '?exports=true' : ''));
  const app = s.audio + s.transcript + s.minutes + s.corrections + s.db_file + s.models;
  const dbOther = Math.max(0, s.db_file - s.transcript - s.minutes - s.corrections);
  const parts = [['audio', s.audio, 'var(--audio)'], ['text', s.transcript + s.corrections, 'var(--text-c)'], ['mins', s.minutes, 'var(--min-c)'],
    ['db', dbOther, 'var(--db-c)']];
  const data = s.audio + s.db_file;
  const partTotal = parts.reduce((a, p) => a + p[1], 0) || 1;
  const kbps = s.prefs.audio_kbps; const perHour = kbps * 1000 / 8 * 3600;
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('storage'))}</h2></div>
    <div class="kpis">
      <div class="kpi"><div class="v num">${s.meetings}</div><div class="k">${esc(T('meetingsN'))}</div></div>
      <div class="kpi"><div class="v num">${esc(fmtDur(s.hours * 3600000))}</div><div class="k">${esc(T('hoursN'))}</div></div>
      <div class="kpi"><div class="v num">${fmtSize(data)}</div><div class="k">${esc(T('meetingData'))}</div></div>
      <div class="kpi"><div class="v num">${s.disk.total ? fmtSize(s.disk.free) : '—'}</div><div class="k">${esc(T('diskFree'))}${s.disk.total ? ' / ' + fmtSize(s.disk.total) : ''}</div></div></div>
    <div class="card"><h3>${esc(T('overview'))}</h3><div class="stack">${parts.map((p) => `<div style="width:${100 * p[1] / partTotal}%;background:${p[2]}" title="${esc(T(p[0]))}"></div>`).join('')}</div>
      <div class="legend">${parts.map((p) => `<i style="background:${p[2]}"></i><span>${esc(T(p[0]))}${p[0] === 'audio' ? ` <span class="muted small">(${s.meetings_with_audio}/${s.meetings})</span>` : ''}</span><span class="num">${fmtSize(p[1])}</span>`).join('')}</div>
      <div class="muted small" style="margin-top:12px">${esc(T('modelsNote', { s: fmtSize(s.models), t: fmtSize(app) }))}</div></div>
    <div class="card"><div class="row"><h3 style="margin:0">${esc(T('exportTotals'))}</h3><span class="spacer"></span>${s.exports ? '' : `<button id="calc">${esc(T('calcExports'))}</button>`}</div>
      ${s.exports ? `<dl class="sizes" style="margin-top:10px">${[['docx', 'Word (.docx)'], ['md', 'Markdown (.md)'], ['txt', 'TXT (.txt)']].map(([f, n]) => `<dt>${n}</dt><dd class="num">${fmtSize(s.exports[f])}</dd><dd></dd>`).join('')}</dl>` : ''}</div>
    <div class="card"><h3>${esc(T('largest'))}</h3><table class="list"><tbody>${s.largest.map((x) => `<tr><td><a href="#/m/${esc(x.id)}">${esc(x.title)}</a><div class="tiny muted">${esc(fmtDate(x.started_at))} · ${esc(fmtDur(x.duration_ms))}</div></td>
      <td class="r small num">${esc(T('audio'))} ${fmtSize(x.storage.audio_total)}</td><td class="r small num">${esc(T('text'))} ${fmtSize(x.storage.transcript + x.storage.minutes + x.storage.corrections)}</td><td class="r num"><b>${fmtSize(x.total)}</b></td></tr>`).join('')}</tbody></table></div>
    <div class="card"><h3>${esc(T('audioPolicy'))}</h3>
      <label class="switch"><input type="checkbox" id="keep" ${s.prefs.keep_audio ? 'checked' : ''}> ${esc(T('keepAudio'))}</label>
      <div class="row" style="margin-top:10px"><span class="small muted">${esc(T('bitrate'))}</span><select id="kbps" style="width:auto">${[16, 24, 32, 48].map((k) => `<option value="${k}" ${k === kbps ? 'selected' : ''}>${k} kbps</option>`).join('')}</select>
        <span class="small muted">${esc(T('perHour', { s: fmtSize(perHour) }))}</span></div></div>
    <div class="card" id="autoclean"></div>
    <div class="card"><h3>${esc(T('cleanup'))}</h3>
      <div class="row"><span>${esc(T('cleanAudio', { d: '<D>' })).replace('&lt;D&gt;', '<input type="number" id="days" value="90" min="0" style="width:80px">')}</span><span class="spacer"></span><button id="pa">${esc(T('preview'))}</button></div>
      <div class="row" style="margin-top:10px"><span>${esc(T('cleanFailed'))}</span><span class="spacer"></span><button id="pf">${esc(T('preview'))}</button></div></div></div>`;
  V1.cleanupCard($('#autoclean'), s.prefs.audio_keep_days, async () => { await loadList(); renderStorage(main, menu, exports); });
  if ($('#calc')) $('#calc').onclick = () => renderStorage(main, menu, true);
  const savePrefs = async () => { await api('/api/prefs', { method: 'PUT', body: JSON.stringify({ keep_audio: $('#keep').checked, audio_kbps: +$('#kbps').value }) }); toast(T('saved')); renderStorage(main, menu, exports); };
  $('#keep').onchange = savePrefs; $('#kbps').onchange = savePrefs;
  const clean = async (body) => {
    const r = await post('/api/storage/cleanup', { ...body, dry_run: true });
    if (!r.count) { toast(T('willAffect', { n: 0, s: '0 B' })); return; }
    if (!(await confirmBox(T('willAffect', { n: r.count, s: fmtSize(r.bytes) })))) return;
    const x = await post('/api/storage/cleanup', body); toast(`${T('done')} ${x.count}`); await loadList(); renderRecent(); renderStorage(main, menu, exports);
  };
  $('#pa').onclick = () => clean({ what: 'audio', older_than_days: Math.max(0, +$('#days').value || 0) });
  $('#pf').onclick = () => clean({ what: 'meetings', status: 'failed', older_than_days: 0 });
}

// ---------------- settings page ----------------
async function renderSettings(main, menu) {
  const s = await api('/api/settings');
  main.innerHTML = `<div class="page narrow"><div class="head">${menu}<h2>${esc(T('settings'))}</h2></div>
    <div class="card"><h3>${esc(T('llm'))}</h3>
      <label class="f">${esc(T('provider'))}</label><select id="sp"><option value="">—</option>${s.presets.map((p) => `<option value="${esc(p.id)}" ${p.id === s.llm.provider_id ? 'selected' : ''}>${esc(p.name)}</option>`).join('')}</select>
      <label class="f">${esc(T('baseUrl'))}</label><input type="text" id="sb" value="${esc(s.llm.base_url)}">
      <div class="row" style="flex-wrap:nowrap"><div style="flex:1"><label class="f">${esc(T('refineModel'))}</label><input type="text" id="sr" value="${esc(s.llm.refine_model)}"></div>
        <div style="flex:1"><label class="f">${esc(T('summaryModel'))}</label><input type="text" id="ss" value="${esc(s.llm.summary_model)}"></div></div>
      <label class="f">${esc(T('apiKey'))}</label><input type="password" id="sk" value="${esc(s.llm.api_key)}" autocomplete="off">
      <div class="row" style="margin-top:12px"><button id="stest">${esc(T('test'))}</button><span id="sres" class="small"></span></div></div>
    <div class="card"><h3>${esc(T('cloudAsr'))}</h3>
      <label class="f">${esc(T('baseUrl'))}</label><input type="text" id="ab" value="${esc(s.cloud_asr.base_url)}" placeholder="https://api.openai.com/v1">
      <div class="row" style="flex-wrap:nowrap"><div style="flex:1"><label class="f">${esc(T('asrModel'))}</label><input type="text" id="am" value="${esc(s.cloud_asr.model)}" placeholder="whisper-1"></div>
        <div style="flex:1"><label class="f">${esc(T('language'))}</label><input type="text" id="al" value="${esc(s.cloud_asr.language)}" placeholder="zh / ja / en"></div></div>
      <label class="f">${esc(T('apiKey'))}</label><input type="password" id="ak" value="${esc(s.cloud_asr.api_key)}" autocomplete="off"></div>
    <div class="row"><span class="spacer"></span><button class="primary" id="ssave">${esc(T('save'))}</button></div>
    <div class="card" id="privset" style="margin-top:18px"></div><div class="card" id="aiset"></div>
    <div class="card" id="pushset"></div><div class="card" id="voiceset"></div>
    <div class="card" style="margin-top:18px"><h3>${esc(T('serverInfo'))}</h3><div class="small muted">profile ${esc(S.me.profile)} · ASR ${esc(S.me.asr)} · diarization ${S.me.diarization ? 'on' : 'off'} · packs ${esc((S.me.packs || []).join(', ') || '—')} · v${esc(S.me.version)}</div>
      ${S.me.system ? `<div class="small muted" style="margin-top:6px">CPU ${esc(S.me.system.cpu_model || '?')} (${esc(S.me.system.arch)}) · SIMD ${esc(S.me.system.simd.join(' ') || '—')} ·
        ${S.me.system.cpus} vCPU${S.me.system.cpu_quota ? ` · quota ${S.me.system.cpu_quota.toFixed(2)}` : ''} · threads ${S.me.threads} · ${S.me.keep_models ? 'models kept loaded' : 'models unloaded after each job'} · ${S.me.system.release_build ? 'release' : 'DEBUG build'}</div>
        ${S.me.system.warnings.map((w) => `<p class="notice small">${esc(w)}</p>`).join('')}` : ''}</div></div>`;
  $('#sp').onchange = (e) => { const p = s.presets.find((x) => x.id === e.target.value); if (p) { $('#sb').value = p.base_url; $('#sr').value = p.refine_model; $('#ss').value = p.summary_model; } };
  const save = () => api('/api/settings', { method: 'PUT', body: JSON.stringify({
    llm: { provider_id: $('#sp').value, base_url: $('#sb').value.trim(), refine_model: $('#sr').value.trim(), summary_model: $('#ss').value.trim(), api_key: $('#sk').value },
    cloud_asr: { base_url: $('#ab').value.trim(), model: $('#am').value.trim(), language: $('#al').value.trim(), api_key: $('#ak').value } }) });
  $('#stest').onclick = async () => { $('#sres').textContent = '…'; try { await save(); const r = await post('/api/settings/test-llm');
    $('#sres').innerHTML = `<span class="${r.ok ? '' : 'error'}">${esc(r.message)}</span>`; } catch (e) { $('#sres').innerHTML = `<span class="error">${esc(e.message)}</span>`; } };
  $('#ssave').onclick = async () => { try { await save(); toast(T('saved')); } catch (e) { toast(e.message); } };
  V1.privacyCard($('#privset'), s.prefs);
  for (const [id, f] of [['#aiset', aiSettingsCard], ['#pushset', V1.pushCard], ['#voiceset', V1.voicesCard]]) { const el = $(id); f(el).catch((e) => { el.innerHTML = `<p class="error small">${esc(e.message)}</p>`; }); }
}

// ---------------- AI processing tab (PRD 5.9) ----------------
async function loadAi(id) { S.ai = await api(`/api/meetings/${id}/ai`); S.ai.id = id; return S.ai; }
const aiRunning = () => !!(S.ai && S.detail && S.ai.id === S.detail.meeting.id && S.ai.progress && S.ai.progress.running);

async function renderAi(body, d) {
  const id = d.meeting.id;
  if (!S.ai || S.ai.id !== id) { body.innerHTML = `<p class="muted">…</p>`; await loadAi(id); }
  if (S.tab !== 'ai') return;
  const a = S.ai, sec = a.sections, p = a.progress;
  const tpl = a.templates.find((t) => t.id === (S.aiTpl || a.template_id)) || a.templates[0];
  S.aiTpl = tpl.id;
  const blocked = a.local_only || !a.has_key || busy(d.meeting, d.progress) || aiRunning();
  const meta = (s) => sec[s] ? `<span class="muted tiny">${esc(sec[s].model)} · ${esc(fmtDate(sec[s].created_at))}</span>
    ${sec[s].stale ? `<span class="chip warn">${esc(T('aiStale'))}</span>` : ''}${sec[s].edited ? `<span class="chip">${esc(T('aiEdited'))}</span>` : ''}` : '';
  const head = (s, extra = '') => `<div class="row ai-h"><h3>${esc(T('sec_' + s))}</h3>${meta(s)}<span class="spacer"></span>${extra}
    <button class="ghost small" data-regen="${s}" ${blocked ? 'disabled' : ''}>${esc(sec[s] ? T('aiRegen') : T('aiGenerate'))}</button></div>`;
  const topics = sec.topics && sec.topics.data, decisions = sec.decisions && sec.decisions.data, actions = sec.actions && sec.actions.data,
    oq = sec.open_questions && sec.open_questions.data, email = sec.email && sec.email.data;
  const segAt = (line) => d.segments.find((s) => s.line_no === line);
  const range = (t) => { const a1 = segAt(t.start_line), b1 = segAt(t.end_line); return a1 ? `<a class="ts num" data-seek="${a1.start_ms}">${fmtTs(a1.start_ms)}${b1 ? '–' + fmtTs(b1.end_ms) : ''}</a>` : ''; };
  const has = (s) => tpl.sections.includes(s);
  const any = Object.keys(sec).length > 0;
  body.innerHTML = `
    ${a.local_only ? `<p class="notice">${esc(T('aiLocal'))}</p>` : !a.has_key ? `<p class="notice">${esc(T('aiNoKey'))}</p>` : ''}
    <div class="card aibar"><div class="row">
      <label class="small muted">${esc(T('meetingType'))} <select id="aitpl" style="width:auto">${a.templates.map((t) => `<option value="${esc(t.id)}" ${t.id === tpl.id ? 'selected' : ''}>${esc(t.name)}${t.builtin ? '' : ' ✎'}</option>`).join('')}</select></label>
      <a class="small" id="aimgr">${esc(T('manageTpl'))}</a><span class="spacer"></span>
      <span class="muted tiny">${esc(a.model || '')}${a.price ? ` · ${fmtMoney(a.price.input, a.price.currency)} / ${fmtMoney(a.price.output, a.price.currency)} per 1M` : ''}</span></div>
      <div class="row" style="margin-top:8px">${ALLSEC.map((s) => `<label class="small switch"><input type="checkbox" class="aisec" value="${s}" ${has(s) ? 'checked' : ''}> ${esc(T('sec_' + s))}</label>`).join('')}
        <span class="spacer"></span><button class="primary" id="aigo" ${blocked ? 'disabled' : ''}>${esc(T('aiGenerate'))}…</button></div>
      ${p && p.running ? `<div class="small" style="margin-top:8px">${esc(T('aiRunning'))} · ${p.sections.map((s) => esc(T('sec_' + s))).join('、')} ${p.total ? Math.round(100 * p.done / p.total) : 0}%</div><div class="progress"><div style="width:${p.total ? 100 * p.done / p.total : 5}%"></div></div>` : ''}
      ${p && !p.running && p.error ? `<p class="error small">${esc(T('aiFailed'))}${esc(p.error)}</p>` : ''}</div>
    ${!any && !(p && p.running) ? `<p class="muted">${esc(T('aiEmpty'))}</p>` : ''}
    ${topics ? `<div class="card">${head('topics')}
      ${topics.summary ? `<div class="ai-sum">${esc(topics.summary)}</div>` : ''}
      ${(topics.topics || []).map((t, i) => `<div class="topic"><div class="row"><b>${i + 1}. ${esc(t.title)}</b>${range(t)}</div>
        <ul class="items">${t.conclusions.map((c) => `<li><span class="chip tag">${esc(T('conclusion'))}</span> ${esc(c.text)}${evLinks(c.evidence)}</li>`).join('')}
        ${t.points.map((c) => `<li>${esc(c.text)}${evLinks(c.evidence)}</li>`).join('')}</ul></div>`).join('')}
      ${(topics.risks || []).length ? `<h4>${esc(T('risks'))}</h4><ul class="items">${topics.risks.map((x) => `<li>${esc(x.text)}${evLinks(x.evidence)}</li>`).join('')}</ul>` : ''}</div>` : ''}
    ${decisions ? `<div class="card">${head('decisions')}<ul class="items">${decisions.map((x) => `<li>${esc(x.text)}${x.reason ? ` <span class="muted small">· ${esc(T('reason'))}：${esc(x.reason)}</span>` : ''}${evLinks(x.evidence)}</li>`).join('') || '<li class="muted">—</li>'}</ul></div>` : ''}
    ${actions ? `<div class="card">${head('actions', `<a class="small" id="acopy">${esc(T('copyMd'))}</a><a class="small" href="/api/meetings/${esc(id)}/ai/actions.csv">${esc(T('exportCsv'))}</a>`)}
      <table class="list acts"><tbody>${actions.map((x, i) => `<tr data-i="${i}"><td style="width:28px"><input type="checkbox" class="adone" ${x.done ? 'checked' : ''}></td>
        <td><input type="text" class="atask" value="${esc(x.task)}"></td><td style="width:22%"><input type="text" class="aowner" value="${esc(x.owner)}" placeholder="${esc(T('owner'))}"></td>
        <td style="width:18%"><input type="text" class="adue" value="${esc(x.due)}" placeholder="${esc(T('due'))}"></td><td class="r" style="width:90px">${evLinks(x.evidence)}</td>
        <td style="width:28px"><button class="ghost small adel">×</button></td></tr>`).join('')}</tbody></table>
      <div class="row" style="margin-top:8px"><button class="ghost small" id="aadd">＋ ${esc(T('addRow'))}</button><span class="spacer"></span><button id="asave">${esc(T('save'))}</button></div></div>` : ''}
    ${oq ? `<div class="card">${head('open_questions')}<ul class="items">${oq.map((x) => `<li>${esc(x.text)}${x.owner ? ` <span class="muted small">· ${esc(T('followUp'))}：${esc(x.owner)}</span>` : ''}${evLinks(x.evidence)}</li>`).join('') || '<li class="muted">—</li>'}</ul></div>` : ''}
    ${email ? `<div class="card">${head('email', `<a class="small" id="ecopy">${esc(T('copy'))}</a>`)}
      <label class="f">${esc(T('subject'))}</label><input type="text" id="esub" value="${esc(email.subject)}">
      <textarea id="ebody" rows="12" style="margin-top:8px">${esc(email.body)}</textarea><p class="muted tiny">${esc(T('emailNote'))}</p></div>` : ''}
    ${aiExtraCards(a, d, head)}
    ${a.usage.length ? `<div class="card"><h3>${esc(T('meetingUsage'))}</h3>${usageTable(a.usage, true)}<p class="muted tiny">${esc(T('estBill'))}</p></div>` : ''}`;
  $$('a.ev', body).forEach((x) => x.onclick = () => jumpTo(+x.dataset.line));
  $$('[data-seek]', body).forEach((x) => x.onclick = () => seek(+x.dataset.seek));
  $('#aitpl').onchange = (e) => { S.aiTpl = e.target.value; renderAi(body, d); };
  $('#aimgr').onclick = () => templatesDialog(() => { loadAi(id).then(() => renderAi(body, d)); });
  const chosen = () => $$('.aisec', body).filter((c) => c.checked).map((c) => c.value);
  $('#aigo').onclick = () => { const s = chosen(); if (!s.length) return; aiEstimateAndRun(id, tpl, s); };
  $$('[data-regen]', body).forEach((b) => b.onclick = () => aiEstimateAndRun(id, tpl, [b.dataset.regen]));
  if (actions) {
    const rows = () => $$('table.acts tr', body).map((tr) => { const i = +tr.dataset.i; const o = actions[i] || { evidence: [] };
      return { task: $('.atask', tr).value.trim(), owner: $('.aowner', tr).value.trim(), due: $('.adue', tr).value.trim(), done: $('.adone', tr).checked, evidence: o.evidence || [] }; });
    const save = async (items) => { try { await api(`/api/meetings/${id}/ai/actions`, { method: 'PUT', body: JSON.stringify({ items }) }); await loadAi(id); renderAi(body, d); toast(T('saved')); } catch (e) { toast(e.message); } };
    $('#asave').onclick = () => save(rows());
    $$('.adone', body).forEach((c) => c.onchange = () => save(rows()));
    $$('.adel', body).forEach((b) => b.onclick = () => { const i = +b.closest('tr').dataset.i; save(rows().filter((_, j) => j !== i)); });
    $('#aadd').onclick = () => { actions.push({ task: '', owner: '', due: '', done: false, evidence: [] }); const tb = $('table.acts tbody', body);
      const i = actions.length - 1; tb.insertAdjacentHTML('beforeend', `<tr data-i="${i}"><td><input type="checkbox" class="adone"></td><td><input type="text" class="atask"></td>
        <td><input type="text" class="aowner" placeholder="${esc(T('owner'))}"></td><td><input type="text" class="adue" placeholder="${esc(T('due'))}"></td><td></td><td></td></tr>`); $('.atask', tb.lastElementChild).focus(); };
    $('#acopy').onclick = () => { const md = rows().filter((x) => x.task).map((x) => `- [${x.done ? 'x' : ' '}] ${x.task}${x.owner ? ' @' + x.owner : ''}${x.due ? ` (${x.due})` : ''}`).join('\n'); copyText(md); };
  }
  if (email) $('#ecopy').onclick = () => copyText(`${T('subject')}: ${$('#esub').value}\n\n${$('#ebody').value}`);
  bindAiExtra(body, d, id);
}

function copyText(s) {
  const done = () => toast(T('copied'));
  if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(s).then(done, () => fallback());
  else fallback();
  function fallback() { const t = document.createElement('textarea'); t.value = s; document.body.appendChild(t); t.select(); try { document.execCommand('copy'); done(); } catch (e) { toast(e.message); } t.remove(); }
}

function usageTable(groups, features) {
  return `<table class="list"><thead><tr><th></th><th class="r">${esc(T('calls'))}</th><th class="r">${esc(T('tokensIn'))}</th><th class="r">${esc(T('tokensOut'))}</th><th class="r">${esc(T('cost'))}</th></tr></thead><tbody>
    ${groups.map((g) => `<tr><td>${features ? esc(featName(g.key)) : g.href ? `<a href="${esc(g.href)}">${esc(g.label)}</a>` : esc(g.label || '—')}</td><td class="r num">${g.calls}</td><td class="r num">${fmtTok(g.tokens_in)}</td>
      <td class="r num">${fmtTok(g.tokens_out)}</td><td class="r num">${esc(costText(g.cost))}</td></tr>`).join('')}</tbody></table>`;
}

async function aiEstimateAndRun(id, tpl, sections) {
  const base = { template_id: tpl.id, sections, tone: S.aiTone || tpl.email_tone, lang: S.aiLang || '' };
  let e;
  try { e = await post(`/api/meetings/${id}/ai/estimate`, base); } catch (err) { toast(err.message, 5000); return; }
  const rng = (r) => r[0] === r[1] ? fmtTok(r[0]) : `${fmtTok(r[0])}–${fmtTok(r[1])}`;
  const withEmail = sections.includes('email');
  modal(`<h3>${esc(T('estTitle'))}</h3>
    <p class="small muted" style="margin-top:0">${esc(tpl.name)} · ${sections.map((s) => esc(T('sec_' + s))).join('、')} · ${esc(e.model)}</p>
    <dl class="sizes"><dt>${esc(T('estCalls'))}</dt><dd class="num">${e.calls}</dd><dd></dd><dt>${esc(T('estIn'))}</dt><dd class="num">${rng(e.input)}</dd><dd></dd>
      <dt>${esc(T('estOut'))}</dt><dd class="num">${rng(e.output)}</dd><dd></dd>
      <dt>${esc(T('estCost'))}</dt><dd class="num"><b>${e.cost ? `${fmtMoney(e.cost[0], e.currency)} – ${fmtMoney(e.cost[1], e.currency)}` : '—'}</b></dd><dd></dd></dl>
    ${withEmail ? `<div class="row small" style="margin-top:10px">${esc(T('tone'))} <select id="etone" style="width:auto">${['formal', 'brief'].map((t) => `<option value="${t}" ${t === base.tone ? 'selected' : ''}>${esc(T('tone_' + t))}</option>`).join('')}</select>
      ${esc(T('emailLang'))} <select id="elang" style="width:auto"><option value="">${esc(T('sameLang'))}</option>${langOptions(base.lang)}</select></div>` : ''}
    <p class="tiny muted">${esc(e.cost ? '' : T('estNoPrice') + ' · ')}${esc(e.calibrated ? T('estCal', { n: e.samples }) : T('estUncal'))}${e.reads_transcript ? ' · ' + esc(T('estReads')) : ''}</p>
    ${e.needs_confirm ? `<p class="notice small">${esc(T('estOver', { v: fmtMoney(e.confirm_over, e.currency) }))}</p>` : ''}
    <p class="tiny muted">${esc(T('estBill'))}</p>
    <div class="row" style="margin-top:12px"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('startRun'))}</button></div>`,
  (bg, close) => {
    $('#mc', bg).onclick = close;
    $('#mo', bg).onclick = async () => {
      const req = { ...base, confirm: true };
      if ($('#etone', bg)) { req.tone = S.aiTone = $('#etone', bg).value; req.lang = S.aiLang = $('#elang', bg).value; }
      close();
      const go = async (extra) => { try { await post(`/api/meetings/${id}/ai/run`, { ...req, ...extra }); } catch (err) {
        if (err.status === 409 && err.data && err.data.need === 'overwrite') { if (await confirmBox(T('overwriteEdited'))) return go({ overwrite_edited: true }); return; }
        toast(err.message, 5000); return; }
        await loadAi(id); if (S.tab === 'ai') renderTab(); schedulePoll(); };
      go({});
    };
  });
}

function templatesDialog(onChange) {
  const draw = async (bg) => {
    const r = await api('/api/ai/templates');
    $('#tplbody', bg).innerHTML = `<table class="list"><tbody>${r.templates.map((t) => `<tr><td><b>${esc(t.name)}</b> ${t.builtin ? `<span class="chip">${esc(T('builtin'))}</span>` : ''}
      <div class="tiny muted">${t.sections.map((s) => esc(T('sec_' + s))).join('、')}${t.instructions && !t.builtin ? ' · ' + esc(t.instructions.slice(0, 60)) : ''}</div></td>
      <td class="r" style="white-space:nowrap">${t.builtin ? '' : `<a class="small" data-edit="${esc(t.id)}">${esc(T('edit'))}</a> <a class="small error" data-del="${esc(t.id)}">${esc(T('del'))}</a>`}</td></tr>`).join('')}</tbody></table>`;
    $$('[data-edit]', bg).forEach((a) => a.onclick = () => editTpl(bg, r, r.templates.find((t) => t.id === a.dataset.edit)));
    $$('[data-del]', bg).forEach((a) => a.onclick = async () => { await api('/api/ai/templates/' + a.dataset.del, { method: 'DELETE' }); draw(bg); onChange(); });
    $('#tplnew', bg).onclick = () => editTpl(bg, r, null);
  };
  const editTpl = (bg, r, t) => {
    t = t || { name: '', sections: ALLSEC.slice(), instructions: '', email_tone: 'formal' };
    $('#tplbody', bg).innerHTML = `<label class="f">${esc(T('tplName'))}</label><input type="text" id="tn" value="${esc(t.name)}">
      <label class="f">${esc(T('tplSections'))}</label><div class="row">${r.sections.map((s) => `<label class="small switch"><input type="checkbox" class="ts" value="${s}" ${t.sections.includes(s) ? 'checked' : ''}> ${esc(T('sec_' + s))}</label>`).join('')}</div>
      <label class="f">${esc(T('tone'))}</label><select id="tt" style="width:auto">${['formal', 'brief'].map((x) => `<option value="${x}" ${x === t.email_tone ? 'selected' : ''}>${esc(T('tone_' + x))}</option>`).join('')}</select>
      <label class="f">${esc(T('tplInstr'))} <span class="tiny muted" id="tc"></span></label><textarea id="ti" rows="5" maxlength="${r.max_instructions}">${esc(t.instructions)}</textarea>
      <div class="row" style="margin-top:12px"><span class="spacer"></span><button id="tback">${esc(T('cancel'))}</button><button class="primary" id="tsave">${esc(T('save'))}</button></div>`;
    const cnt = () => { $('#tc', bg).textContent = `${$('#ti', bg).value.length} / ${r.max_instructions}`; }; $('#ti', bg).oninput = cnt; cnt();
    $('#tback', bg).onclick = () => draw(bg);
    $('#tsave', bg).onclick = async () => {
      const body = { id: t.id || '', name: $('#tn', bg).value, sections: $$('.ts', bg).filter((c) => c.checked).map((c) => c.value), instructions: $('#ti', bg).value, email_tone: $('#tt', bg).value };
      try { if (t.id) await api('/api/ai/templates/' + t.id, { method: 'PUT', body: JSON.stringify(body) }); else await post('/api/ai/templates', body); draw(bg); onChange(); } catch (e) { toast(e.message); }
    };
  };
  modal(`<div class="row"><h3 style="margin:0">${esc(T('manageTpl'))}</h3><span class="spacer"></span><button class="ghost small" id="tplnew">＋ ${esc(T('newTpl'))}</button></div>
    <div id="tplbody" style="margin-top:10px;max-height:60vh;overflow:auto"></div>
    <div class="row" style="margin-top:12px"><span class="spacer"></span><button id="tclose">${esc(T('close'))}</button></div>`,
  (bg, close) => { $('#tclose', bg).onclick = close; draw(bg); });
}

// ---------------- usage page (PRD 5.9 U3) ----------------
async function renderUsage(main, menu) {
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('usagePage'))}</h2></div><p class="muted">…</p></div>`;
  const tz = -new Date().getTimezoneOffset();
  const u = await api('/api/usage?tz=' + tz);
  const kpi = (g, k) => `<div class="kpi"><div class="v num">${esc(costText(g.cost))}</div><div class="k">${esc(T(k))} · ${fmtTok(g.tokens_in + g.tokens_out)} tokens · ${g.calls} ${esc(T('calls'))}</div></div>`;
  const days = []; const start = new Date(); start.setHours(0, 0, 0, 0); start.setDate(start.getDate() - 29);
  for (let i = 0; i < 30; i++) { const x = new Date(start); x.setDate(start.getDate() + i);
    const key = `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, '0')}-${String(x.getDate()).padStart(2, '0')}`; days.push(u.days.find((g) => g.key === key) || { key, tokens_in: 0, tokens_out: 0, calls: 0, cost: {} }); }
  const max = Math.max(1, ...days.map((g) => g.tokens_in + g.tokens_out));
  const meetings = u.meetings.map((g) => ({ ...g, href: g.key && g.label !== '(已删除)' ? '#/m/' + g.key : '' }));
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('usagePage'))}</h2><span class="spacer"></span><a class="small" href="/api/usage.csv?tz=${tz}">${esc(T('usageCsv'))}</a></div>
    <div class="kpis">${kpi(u.today, 'today')}${kpi(u.month, 'thisMonth')}${kpi(u.all, 'allTime')}</div>
    ${u.all.calls ? '' : `<p class="muted">${esc(T('noUsage'))}</p>`}
    <div class="card"><h3>${esc(T('last30'))}</h3><div class="days">${days.map((g) => `<div class="day" title="${esc(g.key)} · ${fmtTok(g.tokens_in + g.tokens_out)} tokens · ${esc(costText(g.cost))}">
      <div class="b" style="height:${Math.round(100 * (g.tokens_in + g.tokens_out) / max)}%"></div></div>`).join('')}</div>
      <div class="row tiny muted"><span>${esc(days[0].key)}</span><span class="spacer"></span><span>${esc(days[29].key)}</span></div></div>
    ${u.features.length ? `<div class="card"><h3>${esc(T('byFeature'))}</h3>${usageTable(u.features, true)}</div>` : ''}
    ${u.models.length ? `<div class="card"><h3>${esc(T('byModel'))}</h3>${usageTable(u.models.map((g) => ({ ...g, label: g.key || T('f_legacy') })), false)}</div>` : ''}
    ${meetings.length ? `<div class="card"><h3>${esc(T('byMeeting'))}</h3>${usageTable(meetings, false)}</div>` : ''}
    <p class="muted tiny">${esc(T('estBill'))}</p></div>`;
}

// ---------------- settings: AI processing & prices ----------------
async function aiSettingsCard(el) {
  const s = await api('/api/settings/ai');
  const rows = Object.entries(s.prices).map(([m, p]) => ({ model: m, ...p }));
  if (!rows.length && s.model) rows.push({ model: s.model, input: '', output: '', currency: 'CNY' });
  const rowHtml = (r) => `<tr><td><input type="text" class="pm" value="${esc(r.model)}"></td><td><input type="number" step="any" min="0" class="pi" value="${esc(r.input)}"></td>
    <td><input type="number" step="any" min="0" class="po" value="${esc(r.output)}"></td><td><select class="pc">${s.currencies.map((c) => `<option ${c === r.currency ? 'selected' : ''}>${c}</option>`).join('')}</select></td>
    <td><button class="ghost small pdel">×</button></td></tr>`;
  el.innerHTML = `<h3>${esc(T('aiSettings'))}</h3>
    <label class="switch"><input type="checkbox" id="aiauto" ${s.auto ? 'checked' : ''}> ${esc(T('aiAuto'))}</label>
    <label class="f">${esc(T('prices'))}</label>
    <table class="list prices"><thead><tr><th>${esc(T('model'))}</th><th>${esc(T('inPrice'))}</th><th>${esc(T('outPrice'))}</th><th>${esc(T('currency'))}</th><th></th></tr></thead><tbody id="ptb">${rows.map(rowHtml).join('')}</tbody></table>
    <button class="ghost small" id="padd" style="margin-top:6px">＋ ${esc(T('addRow'))}</button>
    ${s.presets.length ? `<p class="tiny muted">${esc(T('presetHint'))}${s.presets.map((p) => `${esc(p.model)} $${p.input}/$${p.output}`).join(' · ')}</p>` : ''}
    <label class="f">${esc(T('confirmOver'))}</label><div class="row">${s.currencies.map((c) => `<label class="small">${c} <input type="number" step="any" min="0" class="co" data-c="${c}" value="${s.confirm_over[c]}" style="width:90px"></label>`).join('')}</div>
    <div class="row" style="margin-top:12px"><span class="spacer"></span><button class="primary" id="aisave">${esc(T('save'))}</button></div>`;
  const bindDel = () => $$('.pdel', el).forEach((b) => b.onclick = () => b.closest('tr').remove());
  bindDel();
  $('#padd', el).onclick = () => { $('#ptb', el).insertAdjacentHTML('beforeend', rowHtml({ model: '', input: '', output: '', currency: 'CNY' })); bindDel(); };
  $('#aisave', el).onclick = async () => {
    const prices = {};
    for (const tr of $$('#ptb tr', el)) { const m = $('.pm', tr).value.trim(); if (!m || $('.pi', tr).value === '') continue;
      prices[m] = { input: +$('.pi', tr).value, output: +($('.po', tr).value || 0), currency: $('.pc', tr).value }; }
    const confirm_over = {}; $$('.co', el).forEach((i) => { confirm_over[i.dataset.c] = +i.value; });
    try { await api('/api/settings/ai', { method: 'PUT', body: JSON.stringify({ prices, confirm_over, auto: $('#aiauto', el).checked }) }); toast(T('saved')); } catch (e) { toast(e.message); }
  };
}

boot().catch((e) => { document.body.textContent = 'Error: ' + e.message; });

// ---------------- AI second batch (PRD 5.10) ----------------
Object.assign(STR, {
  sec_chapters: ['章节', 'チャプター', 'Chapters'], sec_speakers: ['发言分析', '発言分析', 'Speakers'], sec_keywords: ['关键词', 'キーワード', 'Keywords'],
  sec_signals: ['风险与分歧', 'リスクと対立', 'Risks & disagreements'],
  'f_ai:qa': ['会议问答', '会議 Q&A', 'Meeting Q&A'], 'f_ai:cross': ['项目汇总', 'プロジェクトまとめ', 'Project summary'],
  talkShare: ['发言时长占比（本地统计，不花费用）', '発言時間の割合（ローカル集計・無料）', 'Talk time (local, free)'], turns: ['次发言', '回', 'turns'], longest: ['最长', '最長', 'longest'],
  sig_disagreement: ['分歧', '意見の相違', 'Disagreement'], sig_risk: ['风险', 'リスク', 'Risk'], sig_concern: ['顾虑', '懸念', 'Concern'], sig_tension: ['紧张', '緊張', 'Tension'],
  lvl_high: ['高', '高', 'High'], lvl_medium: ['中', '中', 'Medium'], lvl_low: ['低', '低', 'Low'],
  kw_term: ['术语', '用語', 'Term'], kw_person: ['人名', '人名', 'Person'], kw_org: ['机构', '組織', 'Org'], kw_product: ['产品', '製品', 'Product'], kw_other: ['其他', 'その他', 'Other'],
  addGlossary: ['+词库', '+用語集', '+Glossary'], inGlossary: ['已在词库', '登録済み', 'In glossary'], glossaryHits: ['词库命中', '用語集ヒット', 'Glossary hits'],
  kwHint: ['点关键词可在转写里高亮出现位置。', 'キーワードをクリックすると文字起こしで強調表示します。', 'Click a keyword to highlight it in the transcript.'],
  qaTitle: ['问这场会议', 'この会議に質問', 'Ask this meeting'], qaPh: ['例如：预算最后定了多少？谁负责上线？', '例：予算はいくらに決まった？', 'e.g. What budget was agreed?'],
  qaAsk: ['提问', '質問', 'Ask'], qaEach: ['每问约 {v}', '1 問あたり約 {v}', 'About {v} per question'], qaNotFound: ['会议中没有提到', '会議では言及されていません', 'Not mentioned in the meeting'],
  qaClear: ['清空问答', '履歴を消去', 'Clear history'], qaOnly: ['只根据本场转写回答，每条回答都带出处。', 'この会議の文字起こしだけを根拠に、出典つきで答えます。', 'Answers only from this transcript, with sources.'],
  qaConfirm: ['这次提问预估 {v}，超过了确认金额，继续吗？', '今回の質問は約 {v} で確認金額を超えます。続けますか？', 'This question is estimated at {v}, above your confirmation amount. Continue?'],
  cross: ['项目汇总', 'プロジェクトまとめ', 'Project summary'], glossary: ['词库', '用語集', 'Glossary'],
  crossIntro: ['按标签或手动挑选，把多场会议的 AI 结果汇总成一份项目进展。只读取各场已生成的 AI 结果，不重读全文。', 'タグまたは手動選択で、複数会議の AI 結果をまとめます。', 'Combine the AI results of several meetings, by tag or by hand.'],
  byTag: ['按标签', 'タグで選ぶ', 'By tag'], pickTag: ['选择标签…', 'タグを選択…', 'Pick a tag…'], byPick: ['在会议库勾选会议后点“汇总所选”。', 'ライブラリで会議を選び「まとめる」を押してください。', 'Or select meetings in the Library and press “Summarize selected”.'],
  members: ['包含的会议', '対象の会議', 'Meetings'], noAi: ['仅本地或无 AI 结果，跳过', 'ローカルのみ・AI 結果なしは除外', 'Local only or no AI result, skipped'],
  runCross: ['生成汇总…', 'まとめを生成…', 'Summarize…'], crossStale: ['会议有变化，可重新汇总', '会議が更新されています', 'Meetings changed since this summary'],
  overview: ['总体进展', '全体の進捗', 'Overview'], timeline: ['时间线', 'タイムライン', 'Timeline'], actionTrack: ['待办跟踪', 'ToDo 追跡', 'Action tracking'],
  st_open: ['未完成', '未完了', 'Open'], st_done: ['已完成', '完了', 'Done'], st_maybe_done: ['可能已完成', '完了の可能性', 'Maybe done'],
  needTwo: ['至少要有两场带 AI 结果的会议。', 'AI 結果のある会議が 2 件以上必要です。', 'Needs at least two meetings with AI results.'],
  sumSel: ['汇总所选', '選択をまとめる', 'Summarize selected'],
  glossaryIntro: ['这里的词条会用于转写精修和词典纠错，也能在会议的关键词里一键加入。', 'ここの用語は文字起こしの校正に使われます。', 'Terms here are used to correct transcripts.'],
  term: ['词条', '用語', 'Term'], aliases: ['别名（用 | 分隔）', '別名（| 区切り）', 'Aliases (| separated)'], note: ['备注', 'メモ', 'Note'], source: ['来源', '出典', 'Source'],
  importCsv: ['导入 CSV', 'CSV 取り込み', 'Import CSV'], exportCsv2: ['导出 CSV', 'CSV 書き出し', 'Export CSV'], addTerm: ['添加', '追加', 'Add'],
  imported: ['已导入 {n} 条', '{n} 件取り込みました', 'Imported {n}'], noTerms: ['词库还是空的。', '用語集は空です。', 'No terms yet.'],
  src_user: ['手动', '手動', 'Manual'], src_learned: ['来自会议', '会議から', 'From meeting'], src_import: ['导入', '取り込み', 'Import'],
});
STR.cross_nav = STR.cross;
const ALLSEC = ['topics', 'decisions', 'actions', 'open_questions', 'chapters', 'speakers', 'keywords', 'signals', 'email'];
ICON.cross = svg('<path d="M4 6h16M4 12h10M4 18h6"/><circle cx="18" cy="16" r="3"/>');
ICON.book = svg('<path d="M4 4h11a3 3 0 0 1 3 3v13H7a3 3 0 0 1-3-3z"/><path d="M4 17a3 3 0 0 1 3-3h11"/>');
const SIG_COLOR = { high: '#c0392b', medium: '#d68a1a', low: '#8a8a7a' };

// Chapter + signal bar shown above the tabs.
async function renderChBar() {
  const el = $('#chbar'), d = S.detail; if (!el || !d) return;
  if (!S.ai || S.ai.id !== d.meeting.id) { try { await loadAi(d.meeting.id); } catch (e) { return; } }
  const sec = S.ai.sections, chs = (sec.chapters && sec.chapters.data) || [], sigs = (sec.signals && sec.signals.data) || [];
  const segAt = (l) => d.segments.find((s) => s.line_no === l);
  const total = Math.max(1, d.meeting.duration_ms || (d.segments.length ? d.segments[d.segments.length - 1].end_ms : 1));
  if (!chs.length && !sigs.length) { el.innerHTML = ''; return; }
  const parts = chs.map((c, i) => { const a = segAt(c.start_line), b = segAt(c.end_line); if (!a) return null;
    const s = a.start_ms, e = i + 1 < chs.length && segAt(chs[i + 1].start_line) ? segAt(chs[i + 1].start_line).start_ms : (b ? b.end_ms : total);
    return { i, c, s, e }; }).filter(Boolean);
  el.innerHTML = `<div class="chbar">${parts.map((p) => `<div class="ch" data-s="${p.s}" data-e="${p.e}" style="left:${100 * p.s / total}%;width:${Math.max(0.5, 100 * (p.e - p.s) / total)}%" title="${esc(p.i + 1 + '. ' + p.c.title)}"><span>${esc(p.c.title)}</span></div>`).join('')}
    ${sigs.map((x) => { const sg = segAt((x.evidence || [])[0]); if (!sg) return ''; return `<div class="sig" data-s="${sg.start_ms}" style="left:${100 * sg.start_ms / total}%;background:${SIG_COLOR[x.level] || SIG_COLOR.low}" title="${esc(T('sig_' + x.kind) + ' · ' + x.text)}"></div>`; }).join('')}</div>`;
  $$('[data-s]', el).forEach((x) => x.onclick = () => { const ms = +x.dataset.s; if ($('#aud')) seek(ms); else { const sg = d.segments.find((s) => s.start_ms >= ms); if (sg) jumpTo(sg.line_no); } });
  const a = $('#aud');
  if (a && !a.dataset.chb) { a.dataset.chb = '1'; a.addEventListener('timeupdate', () => { const ms = a.currentTime * 1000;
    $$('#chbar .ch').forEach((c) => c.classList.toggle('now', +c.dataset.s <= ms && ms < +c.dataset.e)); }); }
}

function showTerm(term, lines) {
  S.tab = 'transcript'; $$('.tabs button').forEach((x) => x.classList.toggle('active', x.dataset.t === 'transcript')); renderTab();
  const needle = esc(term); let first = null;
  for (const l of lines || []) { const row = document.getElementById(lineId(l)); if (!row) continue; const t = $('.txt', row);
    if (t.innerHTML.includes(needle)) t.innerHTML = t.innerHTML.split(needle).join(`<mark>${needle}</mark>`); else row.classList.add('flash');
    first = first || row; }
  if (first) first.scrollIntoView({ block: 'center' });
}

function aiExtraCards(a, d, head) {
  const sec = a.sections, x = a.extras || {}; const segAt = (l) => d.segments.find((s) => s.line_no === l);
  const chs = sec.chapters && sec.chapters.data, spk = sec.speakers && sec.speakers.data, kws = sec.keywords && sec.keywords.data, sig = sec.signals && sec.signals.data;
  const talk = x.talk || []; const known = new Set(x.glossary_terms || []);
  const maxShare = Math.max(0.01, ...talk.map((t) => t.share));
  const qe = x.qa_estimate;
  let h = '';
  if (chs) h += `<div class="card">${head('chapters')}<ol class="chapters">${chs.map((c) => { const s = segAt(c.start_line);
    return `<li><div class="row"><b>${esc(c.title)}</b>${s ? `<a class="ts num" data-seek="${s.start_ms}" data-line="${c.start_line}">${fmtTs(s.start_ms)}</a>` : ''}</div>${c.summary ? `<div class="muted small">${esc(c.summary)}</div>` : ''}</li>`; }).join('')}</ol></div>`;
  if (talk.length || spk) h += `<div class="card">${spk ? head('speakers') : `<h3>${esc(T('sec_speakers'))}</h3>`}
    ${talk.length ? `<p class="muted tiny" style="margin:0 0 6px">${esc(T('talkShare'))}</p><div class="talk">${talk.map((t) => `<div class="trow"><span class="nm">${esc(t.speaker)}</span>
      <div class="tb"><div class="bar" style="width:${Math.round(100 * t.share / maxShare)}%"></div></div><span class="num small">${Math.round(100 * t.share)}%</span>
      <span class="muted tiny num">${esc(fmtSecs(t.ms / 1000))} · ${t.turns} ${esc(T('turns'))} · ${esc(T('longest'))} ${esc(fmtSecs(t.longest_ms / 1000))}</span></div>`).join('')}</div>` : ''}
    ${(spk || []).map((p) => `<h4>${esc(p.speaker)}</h4><ul class="items">${p.points.map((c) => `<li>${esc(c.text)}${evLinks(c.evidence)}</li>`).join('') || '<li class="muted">—</li>'}</ul>`).join('')}</div>`;
  if (kws) h += `<div class="card">${head('keywords')}<p class="muted tiny" style="margin:0 0 8px">${esc(T('kwHint'))}</p><div class="row kws">${kws.map((k, i) => `<span class="chip kw" data-k="${i}">${esc(k.term)}
      <span class="tiny muted">${esc(T('kw_' + (k.kind || 'other')))} · ${k.lines.length}</span>${known.has(k.term) ? `<span class="tiny" title="${esc(T('inGlossary'))}">✓</span>` : `<button class="kwadd" data-k="${i}" title="${esc(T('addGlossary'))}">＋</button>`}</span>`).join('')}</div>
    ${(x.glossary_hits || []).length ? `<h4>${esc(T('glossaryHits'))}</h4><div class="row kws">${x.glossary_hits.map((g, i) => `<span class="chip tag gh" data-g="${i}">${esc(g.term)} · ${g.lines.length}</span>`).join('')}</div>` : ''}</div>`;
  else if ((x.glossary_hits || []).length) h += `<div class="card"><h3>${esc(T('glossaryHits'))}</h3><div class="row kws">${x.glossary_hits.map((g, i) => `<span class="chip tag gh" data-g="${i}">${esc(g.term)} · ${g.lines.length}</span>`).join('')}</div></div>`;
  if (sig) h += `<div class="card">${head('signals')}<ul class="items">${sig.map((s) => `<li><span class="chip sigc" style="color:${SIG_COLOR[s.level] || SIG_COLOR.low}">${esc(T('sig_' + s.kind))} · ${esc(T('lvl_' + s.level))}</span> ${esc(s.text)}${evLinks(s.evidence)}</li>`).join('') || '<li class="muted">—</li>'}</ul></div>`;
  if (!a.local_only) h += `<div class="card qa"><div class="row ai-h"><h3>${esc(T('qaTitle'))}</h3><span class="muted tiny">${esc(T('qaOnly'))}</span><span class="spacer"></span>
      ${qe && qe.cost ? `<span class="muted tiny">${esc(T('qaEach', { v: fmtMoney(qe.cost[1], qe.currency) }))}</span>` : ''}
      ${(x.qa || []).length ? `<a class="small" id="qaclr">${esc(T('qaClear'))}</a>` : ''}</div>
    <div class="qalist">${(x.qa || []).map((q) => `<div class="qturn"><div class="q">${esc(q.question)}<button class="ghost small qadel" data-q="${q.id}">×</button></div>
      <div class="a">${q.answer.not_found ? `<span class="muted">${esc(T('qaNotFound'))}</span>` : esc(q.answer.answer)}${evLinks(q.answer.evidence)}</div></div>`).join('')}</div>
    <form id="qaf" class="row" style="margin-top:8px"><input type="text" id="qaq" placeholder="${esc(T('qaPh'))}" ${!a.has_key ? 'disabled' : ''}><button class="primary" ${!a.has_key ? 'disabled' : ''}>${esc(T('qaAsk'))}</button></form></div>`;
  return h;
}

function bindAiExtra(body, d, id) {
  const a = S.ai, sec = a.sections, x = a.extras || {};
  const kws = sec.keywords && sec.keywords.data;
  $$('.chip.kw', body).forEach((c) => c.onclick = (e) => { if (e.target.closest('.kwadd')) return; const k = kws[+c.dataset.k]; showTerm(k.term, k.lines); });
  $$('.kwadd', body).forEach((b) => b.onclick = async () => { const k = kws[+b.dataset.k];
    try { await post('/api/glossary', { term: k.term, from_meeting: id }); toast(T('saved')); await loadAi(id); renderAi(body, d); } catch (e) { toast(e.message); } });
  $$('.gh', body).forEach((c) => c.onclick = () => { const g = x.glossary_hits[+c.dataset.g]; showTerm(g.term, g.lines); });
  if ($('#qaf', body)) $('#qaf', body).onsubmit = async (e) => { e.preventDefault(); const q = $('#qaq', body).value.trim(); if (!q) return;
    const btn = $('#qaf button', body); btn.disabled = true; btn.textContent = '…';
    const go = async (confirm) => { try { await post(`/api/meetings/${id}/ai/ask`, { question: q, confirm }); await loadAi(id); renderAi(body, d); setTimeout(() => $('#qaq')?.focus(), 0); }
      catch (err) { if (err.status === 409 && err.data && err.data.need === 'confirm') { const ee = err.data.estimate;
          if (await confirmBox(T('qaConfirm', { v: fmtMoney(ee.cost[1], ee.currency) }), false)) return go(true); }
        else toast(err.message, 5000); btn.disabled = false; btn.textContent = T('qaAsk'); } };
    go(false); };
  $$('.qadel', body).forEach((b) => b.onclick = async () => { await api(`/api/meetings/${id}/ai/qa?id=${b.dataset.q}`, { method: 'DELETE' }); await loadAi(id); renderAi(body, d); });
  if ($('#qaclr', body)) $('#qaclr', body).onclick = async () => { if (!(await confirmBox(T('qaClear') + '?'))) return; await api(`/api/meetings/${id}/ai/qa`, { method: 'DELETE' }); await loadAi(id); renderAi(body, d); };
  renderChBar();
}

// ---- project summary page: #/cross/tag:<tag> or #/cross/ids:<a,b> ----
async function renderCross(main, menu, arg) {
  const sel = decodeURIComponent(arg || ''); const q = sel.startsWith('tag:') ? 'tag=' + encodeURIComponent(sel.slice(4)) : sel.startsWith('ids:') ? 'ids=' + encodeURIComponent(sel.slice(4)) : '';
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('cross'))}</h2></div><p class="muted">…</p></div>`;
  let c; try { c = await api('/api/cross' + (q ? '?' + q : '')); } catch (e) { main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('cross'))}</h2></div><p class="error">${esc(e.message)}</p></div>`; return; }
  if (route().page !== 'cross') return;
  const r = c.stored && c.stored.result, p = c.progress;
  const titleOf = (mid) => ((c.members || []).find((m) => m.id === mid) || {}).title || mid.slice(0, 8);
  const refs = (rs) => (rs || []).map((x) => `<a class="ev" href="#/m/${esc(x.meeting_id)}/${x.line}" title="${esc(titleOf(x.meeting_id))}">${esc(titleOf(x.meeting_id).slice(0, 10))} ${lineId(x.line)}</a>`).join('');
  const ok = (c.members || []).filter((m) => m.has_ai).length;
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('cross'))}</h2></div>
    <p class="muted small">${esc(T('crossIntro'))}</p>
    <div class="card"><div class="row"><label class="small muted">${esc(T('byTag'))} <select id="ctag" style="width:auto"><option value="">${esc(T('pickTag'))}</option>
      ${c.tags.map((t) => `<option ${sel === 'tag:' + t ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select></label>
      <span class="muted tiny">${esc(T('byPick'))}</span></div>
    ${c.members ? `<h4>${esc(T('members'))} (${ok}/${c.members.length})</h4><ul class="items">${c.members.map((m) => `<li><a href="#/m/${esc(m.id)}">${esc(m.title)}</a> <span class="muted tiny">${esc(fmtDate(m.started_at))}</span>${m.has_ai ? '' : ` <span class="chip warn">${esc(T('noAi'))}</span>`}</li>`).join('')}</ul>
      <div class="row" style="margin-top:8px">${ok < 2 ? `<span class="muted small">${esc(T('needTwo'))}</span>` : c.estimate && c.estimate.cost ? `<span class="muted small">${esc(T('estCost'))} ${fmtMoney(c.estimate.cost[0], c.estimate.currency)} – ${fmtMoney(c.estimate.cost[1], c.estimate.currency)} · ${c.estimate.calls} ${esc(T('calls'))}</span>` : ''}
        <span class="spacer"></span>${r && c.stale ? `<span class="chip warn">${esc(T('crossStale'))}</span>` : ''}<button class="primary" id="crun" ${ok < 2 || (p && p.running) || !S.me ? 'disabled' : ''}>${esc(T('runCross'))}</button></div>
      ${p && p.running ? `<div class="progress"><div style="width:${p.total ? 100 * p.done / p.total : 5}%"></div></div>` : ''}${p && !p.running && p.error ? `<p class="error small">${esc(T('aiFailed'))}${esc(p.error)}</p>` : ''}` : ''}</div>
    ${r ? `<p class="muted tiny">${esc(c.stored.model)} · ${esc(fmtDate(c.stored.created_at))}</p>
      ${r.overview ? `<div class="card"><h3>${esc(T('overview'))}</h3><div>${esc(r.overview)}</div></div>` : ''}
      ${r.timeline.length ? `<div class="card"><h3>${esc(T('timeline'))}</h3><ol class="ctl">${r.timeline.map((s) => `<li><div class="row"><b>${esc(s.date)}</b><a href="#/m/${esc(s.meeting_id)}">${esc(s.title)}</a></div><ul class="items">${s.progress.map((x) => `<li>${esc(x)}</li>`).join('')}</ul></li>`).join('')}</ol></div>` : ''}
      ${r.decisions.length ? `<div class="card"><h3>${esc(T('sec_decisions'))}</h3><ul class="items">${r.decisions.map((x) => `<li>${esc(x.text)}${refs(x.refs)}</li>`).join('')}</ul></div>` : ''}
      ${r.actions.length ? `<div class="card"><h3>${esc(T('actionTrack'))}</h3><table class="list"><thead><tr><th>${esc(T('sec_actions'))}</th><th>${esc(T('owner'))}</th><th>${esc(T('due'))}</th><th>${esc(T('colStatus'))}</th><th></th></tr></thead><tbody>
        ${r.actions.map((x) => `<tr><td>${esc(x.task)}</td><td>${esc(x.owner || '—')}</td><td>${esc(x.due || '—')}</td><td><span class="chip ${x.status === 'done' ? 'tag' : x.status === 'maybe_done' ? 'warn' : ''}">${esc(T('st_' + (x.status || 'open')))}</span></td><td class="small">${refs(x.refs)}${refs(x.done_refs)}</td></tr>`).join('')}</tbody></table></div>` : ''}
      ${r.open_questions.length ? `<div class="card"><h3>${esc(T('sec_open_questions'))}</h3><ul class="items">${r.open_questions.map((x) => `<li>${esc(x.text)}${refs(x.refs)}</li>`).join('')}</ul></div>` : ''}` : ''}</div>`;
  $('#ctag').onchange = (e) => { location.hash = e.target.value ? '#/cross/' + encodeURIComponent('tag:' + e.target.value) : '#/cross'; };
  if ($('#crun')) $('#crun').onclick = async () => { const body = sel.startsWith('tag:') ? { tag: sel.slice(4) } : { ids: sel.slice(4) };
    const go = async (confirm) => { try { await post('/api/cross/run', { ...body, confirm }); renderCross(main, menu, arg); pollCross(main, menu, arg); }
      catch (err) { if (err.status === 409 && err.data && err.data.need === 'confirm') { if (await confirmBox(T('qaConfirm', { v: fmtMoney(err.data.estimate.cost[1], err.data.estimate.currency) }), false)) return go(true); } else toast(err.message, 5000); } };
    go(false); };
  if (p && p.running) pollCross(main, menu, arg);
}
function pollCross(main, menu, arg) { clearTimeout(S.crossPoll); S.crossPoll = setTimeout(() => { if (route().page === 'cross') renderCross(main, menu, arg); }, 1500); }

// ---- glossary page ----
async function renderGlossary(main, menu) {
  const g = await api('/api/glossary'); if (route().page !== 'glossary') return;
  main.innerHTML = `<div class="page"><div class="head">${menu}<h2>${esc(T('glossary'))}</h2><span class="spacer"></span>
      <a class="small" href="/api/glossary.csv">${esc(T('exportCsv2'))}</a><a class="small" id="gimp">${esc(T('importCsv'))}</a><input type="file" id="gfile" accept=".csv,text/csv" hidden></div>
    <p class="muted small">${esc(T('glossaryIntro'))}</p>
    <div class="card"><form id="gadd" class="row"><input type="text" id="gt" placeholder="${esc(T('term'))}" style="flex:1"><input type="text" id="ga" placeholder="${esc(T('aliases'))}" style="flex:1.4">
      <input type="text" id="gn" placeholder="${esc(T('note'))}" style="flex:1.4"><button class="primary">${esc(T('addTerm'))}</button></form></div>
    ${g.terms.length ? `<div class="card" style="padding:6px 10px"><table class="list"><thead><tr><th>${esc(T('term'))}</th><th>${esc(T('aliases'))}</th><th>${esc(T('note'))}</th><th>${esc(T('source'))}</th><th></th></tr></thead><tbody>
      ${g.terms.map((t) => `<tr data-id="${esc(t.id)}"><td><b>${esc(t.term)}</b></td><td class="small">${esc(t.aliases.join(' | '))}</td><td class="small muted">${esc(t.note)}</td>
        <td class="tiny muted">${g.origins[t.id] ? `${esc(T('src_learned'))} <a href="#/m/${esc(g.origins[t.id][0])}">${esc(g.origins[t.id][1])}</a>` : esc(STR['src_' + t.source] ? T('src_' + t.source) : t.source)}</td><td class="r"><button class="ghost small gedit">${esc(T('edit'))}</button><button class="ghost small gdel">×</button></td></tr>`).join('')}</tbody></table></div>`
      : `<p class="muted">${esc(T('noTerms'))}</p>`}</div>`;
  const split = (s) => s.split(/[|;；]/).map((x) => x.trim()).filter(Boolean);
  $('#gadd').onsubmit = async (e) => { e.preventDefault(); const term = $('#gt').value.trim(); if (!term) return;
    try { await post('/api/glossary', { term, aliases: split($('#ga').value), note: $('#gn').value }); renderGlossary(main, menu); } catch (err) { toast(err.message); } };
  $$('.gdel').forEach((b) => b.onclick = async () => { const id = b.closest('tr').dataset.id; if (!(await confirmBox(T('del') + '?'))) return;
    await api('/api/glossary/' + encodeURIComponent(id), { method: 'DELETE' }); renderGlossary(main, menu); });
  $$('.gedit').forEach((b) => b.onclick = () => { const t = g.terms.find((x) => x.id === b.closest('tr').dataset.id);
    modal(`<h3>${esc(T('edit'))}</h3><label class="f">${esc(T('term'))}</label><input type="text" id="et" value="${esc(t.term)}">
      <label class="f">${esc(T('aliases'))}</label><input type="text" id="ea" value="${esc(t.aliases.join(' | '))}"><label class="f">${esc(T('note'))}</label><input type="text" id="en" value="${esc(t.note)}">
      <div class="row" style="margin-top:12px"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('save'))}</button></div>`, (bg, close) => {
      $('#mc', bg).onclick = close;
      $('#mo', bg).onclick = async () => { try { await api('/api/glossary/' + encodeURIComponent(t.id), { method: 'PUT', body: JSON.stringify({ term: $('#et', bg).value, aliases: split($('#ea', bg).value), note: $('#en', bg).value }) }); close(); renderGlossary(main, menu); } catch (err) { toast(err.message); } }; }); });
  $('#gimp').onclick = () => $('#gfile').click();
  $('#gfile').onchange = async (e) => { const f = e.target.files[0]; if (!f) return; const text = await f.text();
    try { const r = await api('/api/glossary.csv', { method: 'POST', body: text, headers: { 'content-type': 'text/csv' } }); toast(T('imported', { n: r.added })); renderGlossary(main, menu); } catch (err) { toast(err.message); } };
}

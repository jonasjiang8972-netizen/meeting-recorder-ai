// UI strings shared with the web version (crates/server/web/app.js, same keys)
// plus desktop-only ones. [zh, ja, en]. Generated from the web strings; edit freely.
import { useLang } from "./i18n";

export const STR: Record<string, [string, string, string]> = {
"app": [
"会议录音 AI 助手",
"会議録音 AI アシスタント",
"AI Meeting Recorder"
],
"login": [
"登录",
"ログイン",
"Log in"
],
"password": [
"密码",
"パスワード",
"Password"
],
"logout": [
"退出登录",
"ログアウト",
"Log out"
],
"library": [
"会议库",
"会議ライブラリ",
"Library"
],
"storage": [
"存储空间",
"ストレージ",
"Storage"
],
"settings": [
"设置",
"設定",
"Settings"
],
"newMeeting": [
"新会议",
"新しい会議",
"New meeting"
],
"recent": [
"最近",
"最近",
"Recent"
],
"search": [
"搜索标题、转写和纪要…",
"タイトル・文字起こし・議事録を検索…",
"Search titles, transcripts, minutes…"
],
"allStatus": [
"全部状态",
"すべての状態",
"All statuses"
],
"allTags": [
"全部标签",
"すべてのタグ",
"All tags"
],
"allLangs": [
"全部语言",
"すべての言語",
"All languages"
],
"anyAudio": [
"音频：全部",
"音声：すべて",
"Audio: any"
],
"withAudio": [
"有音频",
"音声あり",
"Has audio"
],
"noAudio": [
"无音频",
"音声なし",
"No audio"
],
"sortNew": [
"最新优先",
"新しい順",
"Newest first"
],
"sortOld": [
"最早优先",
"古い順",
"Oldest first"
],
"sortLong": [
"时长最长",
"長い順",
"Longest"
],
"sortBig": [
"占用最大",
"サイズ順",
"Largest"
],
"sortTitle": [
"按标题",
"タイトル順",
"Title"
],
"colTitle": [
"会议",
"会議",
"Meeting"
],
"colDate": [
"时间",
"日時",
"Date"
],
"colDur": [
"时长",
"長さ",
"Length"
],
"colSpk": [
"说话人",
"話者",
"Speakers"
],
"colStatus": [
"状态",
"状態",
"Status"
],
"colAudio": [
"音频",
"音声",
"Audio"
],
"colText": [
"文字",
"テキスト",
"Text"
],
"selected": [
"已选 {n} 场",
"{n} 件選択",
"{n} selected"
],
"selectAll": [
"全选",
"すべて選択",
"Select all"
],
"clearSel": [
"取消选择",
"選択解除",
"Clear"
],
"addTag": [
"加标签",
"タグ追加",
"Add tag"
],
"removeTag": [
"去标签",
"タグ削除",
"Remove tag"
],
"exportZip": [
"导出",
"エクスポート",
"Export"
],
"regenerate": [
"重新生成纪要",
"議事録を再生成",
"Regenerate minutes"
],
"retranscribe": [
"重新转写",
"再文字起こし",
"Re-transcribe"
],
"deleteAudio": [
"删除音频",
"音声を削除",
"Delete audio"
],
"del": [
"删除",
"削除",
"Delete"
],
"confirmDel": [
"删除 {n} 场会议及其全部内容？不可恢复。",
"{n} 件の会議を完全に削除しますか？元に戻せません。",
"Delete {n} meeting(s) and everything in them? This cannot be undone."
],
"confirmDelAudio": [
"删除 {n} 场会议的音频？文字和纪要会保留，但之后无法回放或重新转写。",
"{n} 件の音声を削除しますか？テキストと議事録は残りますが、再生と再文字起こしはできなくなります。",
"Delete audio of {n} meeting(s)? Text and minutes stay, but playback and re-transcription will no longer work."
],
"confirmRetrans": [
"重新转写会覆盖现有转写、手动修改和纪要。继续？",
"再文字起こしで現在の文字起こし・手動修正・議事録が上書きされます。続けますか？",
"Re-transcribing replaces the transcript, your edits and the minutes. Continue?"
],
"tagPrompt": [
"标签名",
"タグ名",
"Tag"
],
"done": [
"已完成",
"完了",
"Done"
],
"freed": [
"释放 {s}",
"{s} を解放",
"Freed {s}"
],
"formats": [
"导出格式",
"形式",
"Formats"
],
"record": [
"录音",
"録音",
"Record"
],
"upload": [
"上传录音文件",
"録音ファイルをアップロード",
"Upload a recording"
],
"dropHere": [
"拖到这里，或点击选择文件",
"ここにドロップ、またはクリックして選択",
"Drop a file here or click to choose"
],
"start": [
"开始",
"開始",
"Start"
],
"stop": [
"停止",
"停止",
"Stop"
],
"title": [
"会议标题",
"会議名",
"Title"
],
"speakers": [
"说话人数",
"話者数",
"Speakers"
],
"auto": [
"自动",
"自動",
"Auto"
],
"allowCloud": [
"允许用我的 AI Key 纠错和生成纪要",
"自分の AI キーで校正と議事録作成を行う",
"Use my AI key to correct and summarize"
],
"captureTab": [
"同时录制会议标签页 / 屏幕的声音（线上会议）",
"会議タブ / 画面の音声も録音する（オンライン会議）",
"Also record a meeting tab / screen audio (online meetings)"
],
"uploading": [
"上传中",
"アップロード中",
"Uploading"
],
"processing": [
"处理中",
"処理中",
"Processing"
],
"stage_queued": [
"排队中",
"待機中",
"Queued"
],
"stage_asr:mic": [
"转写中",
"文字起こし中",
"Transcribing"
],
"stage_asr:system": [
"转写中（对方）",
"文字起こし中（相手）",
"Transcribing (remote)"
],
"stage_diarize:mic": [
"区分说话人",
"話者分離",
"Finding speakers"
],
"stage_diarize:system": [
"区分说话人（对方）",
"話者分離（相手）",
"Finding speakers (remote)"
],
"stage_refine": [
"AI 纠错",
"AI 校正",
"AI correction"
],
"stage_summarize_map": [
"生成纪要",
"議事録作成",
"Writing minutes"
],
"stage_summarize_reduce": [
"合并纪要",
"統合",
"Merging"
],
"status_transcribing": [
"转写中",
"文字起こし中",
"Transcribing"
],
"status_refining": [
"AI 纠错中",
"AI 校正中",
"Correcting"
],
"status_summarizing": [
"生成纪要中",
"議事録作成中",
"Summarizing"
],
"status_queued": [
"等待网络",
"ネットワーク待ち",
"Waiting for network"
],
"status_done": [
"完成",
"完了",
"Done"
],
"status_failed": [
"失败",
"失敗",
"Failed"
],
"status_recording": [
"录音中",
"録音中",
"Recording"
],
"minutes": [
"纪要",
"議事録",
"Minutes"
],
"transcript": [
"转写",
"文字起こし",
"Transcript"
],
"analysis": [
"分析",
"分析",
"Analysis"
],
"files": [
"文件与占用",
"ファイルとサイズ",
"Files & size"
],
"summary": [
"摘要",
"要約",
"Summary"
],
"decisions": [
"决策",
"決定事項",
"Decisions"
],
"actions": [
"待办",
"ToDo",
"Action items"
],
"risks": [
"风险",
"リスク",
"Risks"
],
"questions": [
"待确认问题",
"未決事項",
"Open questions"
],
"owner": [
"负责人",
"担当",
"Owner"
],
"due": [
"截止",
"期限",
"Due"
],
"undoAi": [
"撤销全部 AI 修改",
"AI の修正をすべて取り消す",
"Undo all AI edits"
],
"rename": [
"修改说话人名称（全场生效）",
"話者名を変更（会議全体）",
"Rename speaker (whole meeting)"
],
"talkTime": [
"发言时长",
"発言時間",
"Talk time"
],
"keywords": [
"关键词",
"キーワード",
"Keywords"
],
"chapters": [
"章节",
"チャプター",
"Chapters"
],
"male": [
"男声",
"男性",
"male"
],
"female": [
"女声",
"女性",
"female"
],
"localSource": [
"本地规则分析（未使用 AI）",
"ローカルのルール分析（AI 未使用）",
"Local rule-based analysis (no AI)"
],
"cloudSource": [
"AI 生成",
"AI 生成",
"AI generated"
],
"noKey": [
"还没有配置 AI Key，当前是本地规则分析。到“设置”里填入 Key 后点“重新生成纪要”。",
"AI キーが未設定のためルール分析です。設定でキーを入れて「議事録を再生成」を押してください。",
"No AI key yet, so this is rule-based. Add a key in Settings, then Regenerate."
],
"edited": [
"已修改，原文：",
"修正済み。元の文：",
"Edited. Original:"
],
"save": [
"保存",
"保存",
"Save"
],
"cancel": [
"取消",
"キャンセル",
"Cancel"
],
"noAudioKept": [
"这场会议没有保留音频，无法回放或重新转写。",
"この会議の音声は保存されていないため、再生・再文字起こしはできません。",
"Audio was not kept for this meeting: no playback or re-transcription."
],
"mic": [
"我方 / 麦克风",
"マイク",
"Mic"
],
"system": [
"对方 / 会议声音",
"会議音声",
"Meeting audio"
],
"audioFiles": [
"音频文件",
"音声ファイル",
"Audio files"
],
"textData": [
"文字数据",
"テキストデータ",
"Text data"
],
"exportsSize": [
"导出文件大小（按当前内容）",
"エクスポートサイズ（現在の内容）",
"Export sizes (current content)"
],
"transcriptText": [
"转写文本（含原文）",
"文字起こし（原文含む）",
"Transcript (incl. original)"
],
"minutesData": [
"纪要（全部版本）",
"議事録（全バージョン）",
"Minutes (all versions)"
],
"correctionsData": [
"修改记录",
"修正履歴",
"Edit history"
],
"missing": [
"已删除",
"削除済み",
"deleted"
],
"download": [
"下载",
"ダウンロード",
"Download"
],
"total": [
"合计",
"合計",
"Total"
],
"tags": [
"标签",
"タグ",
"Tags"
],
"addTagShort": [
"＋ 标签",
"＋ タグ",
"+ tag"
],
"translate": [
"翻译",
"翻訳",
"Translate"
],
"view": [
"显示",
"表示",
"Show"
],
"original": [
"原文",
"原文",
"Original"
],
"tlOnly": [
"译文",
"訳文",
"Translation"
],
"bilingual": [
"对照",
"対訳",
"Side by side"
],
"targetLang": [
"目标语言",
"翻訳先の言語",
"Target language"
],
"translating": [
"翻译中",
"翻訳中",
"Translating"
],
"tlFailed": [
"翻译失败：",
"翻訳に失敗：",
"Translation failed: "
],
"tlContinue": [
"继续翻译",
"続きを翻訳",
"Continue"
],
"tlLocal": [
"这场会议设为“仅本地”，不能翻译（翻译会把文字发给大模型）。",
"この会議は「ローカルのみ」のため翻訳できません（翻訳は文字を AI モデルに送ります）。",
"This meeting is local-only, so it cannot be translated (translation sends text to the AI model)."
],
"tlNoKey": [
"翻译需要 AI Key，请先到“设置”里填写。",
"翻訳には AI キーが必要です。設定で入力してください。",
"Translation needs an AI key; add one in Settings."
],
"tlStale": [
"原文已修改，译文过期",
"原文が変更され訳文は古くなっています",
"Original edited; translation outdated"
],
"tlStaleN": [
"{n} 句译文已过期，点“翻译”可补翻",
"{n} 行の訳文が古くなっています。「翻訳」で更新できます",
"{n} lines outdated; Translate again to update"
],
"tlDelete": [
"删除此译文",
"この訳文を削除",
"Delete this translation"
],
"tlMissing": [
"（未翻译）",
"（未翻訳）",
"(not translated)"
],
"translations": [
"译文",
"訳文",
"Translations"
],
"liveCaps": [
"实时字幕",
"リアルタイム字幕",
"Live captions"
],
"liveOpt": [
"实时字幕（须在开始录音前勾选，录音中不能开启）",
"リアルタイム字幕（録音開始前に選択。録音中は有効にできません）",
"Live captions (tick before you start; cannot be turned on mid-recording)"
],
"liveTl": [
"同时实时翻译成",
"同時に翻訳する言語",
"Also translate live into"
],
"liveNoTl": [
"不翻译，只要字幕",
"翻訳しない（字幕のみ）",
"No translation, captions only"
],
"liveLocal": [
"“仅本地”时不能实时翻译，只能显示字幕。",
"「ローカルのみ」ではリアルタイム翻訳は使えません（字幕のみ）。",
"Local-only: captions only, no live translation."
],
"liveLag": [
"服务器跟不上说话速度，已跳过部分字幕。建议在服务器改用云端识别。",
"サーバーが追いつかず一部の字幕を省略しました。クラウド認識の利用をおすすめします。",
"The server cannot keep up, some captions were skipped. Consider cloud ASR on the server."
],
"liveWait": [
"正在整理最后的字幕…",
"最後の字幕を処理中…",
"Finishing the last captions…"
],
"liveNone": [
"这场会议没有实时字幕。",
"この会議にリアルタイム字幕はありません。",
"No live captions for this meeting."
],
"liveSaved": [
"录音时的实时字幕（只用于现场查看，正式逐字稿见“转写”）",
"録音中のリアルタイム字幕（正式な文字起こしは「文字起こし」タブ）",
"Captions shown while recording (the final transcript is in the Transcript tab)"
],
"withTl": [
"包含译文",
"訳文を含める",
"Include translation"
],
"noTl": [
"不含译文",
"訳文なし",
"No translation"
],
"took": [
"处理用时",
"処理時間",
"Processing took"
],
"tAsr": [
"识别",
"認識",
"speech recognition"
],
"tDiar": [
"说话人分离",
"話者分離",
"speaker separation"
],
"oneSpk": [
"1（单人，更快）",
"1（1人・高速）",
"1 (single, faster)"
],
"meetingData": [
"会议数据（音频 + 数据库）",
"会議データ（音声＋DB）",
"Meeting data (audio + database)"
],
"modelsNote": [
"另有识别模型 {s}（不随会议增长）。本应用合计 {t}。",
"別に認識モデル {s}（会議数で増えません）。合計 {t}。",
"Plus {s} of speech models (fixed). App total {t}."
],
"overview": [
"总体进展",
"全体の進捗",
"Overview"
],
"meetingsN": [
"场会议",
"件の会議",
"meetings"
],
"hoursN": [
"录音总时长",
"録音の合計時間",
"Total recorded"
],
"usedByApp": [
"本应用占用",
"アプリ使用量",
"Used by this app"
],
"diskFree": [
"磁盘剩余",
"ディスク空き",
"Disk free"
],
"audio": [
"音频",
"音声",
"Audio"
],
"text": [
"转写文本",
"文字起こし",
"Transcripts"
],
"mins": [
"纪要",
"議事録",
"Minutes"
],
"db": [
"数据库文件",
"データベース",
"Database file"
],
"models": [
"识别模型",
"認識モデル",
"Speech models"
],
"other": [
"其他",
"その他",
"Other"
],
"calcExports": [
"计算导出大小",
"エクスポートサイズを計算",
"Compute export sizes"
],
"exportTotals": [
"全部会议导出后的大小",
"全会議をエクスポートした場合",
"If every meeting were exported"
],
"largest": [
"占用最大的会议",
"サイズの大きい会議",
"Largest meetings"
],
"cleanup": [
"清理",
"クリーンアップ",
"Clean up"
],
"cleanAudio": [
"删除 {d} 天前会议的音频（保留文字）",
"{d} 日より前の会議の音声を削除（テキストは保持）",
"Delete audio of meetings older than {d} days (keep text)"
],
"cleanFailed": [
"删除所有失败的会议",
"失敗した会議をすべて削除",
"Delete all failed meetings"
],
"preview": [
"预览",
"プレビュー",
"Preview"
],
"willAffect": [
"将影响 {n} 场会议，释放约 {s}",
"{n} 件の会議、約 {s} を解放",
"Affects {n} meeting(s), frees about {s}"
],
"run": [
"执行",
"実行",
"Run"
],
"audioPolicy": [
"音频保留",
"音声の保存",
"Audio retention"
],
"keepAudio": [
"转写后保留压缩音频（可回放、可重新转写）",
"文字起こし後も圧縮音声を保存（再生・再文字起こし可）",
"Keep compressed audio after transcription (playback, re-transcription)"
],
"bitrate": [
"压缩码率",
"ビットレート",
"Bitrate"
],
"perHour": [
"约 {s}/小时",
"約 {s}/時間",
"≈ {s}/hour"
],
"llm": [
"大模型（BYOK）",
"LLM（BYOK）",
"LLM (bring your own key)"
],
"provider": [
"服务商",
"プロバイダー",
"Provider"
],
"baseUrl": [
"Base URL",
"Base URL",
"Base URL"
],
"refineModel": [
"纠错模型",
"校正モデル",
"Correction model"
],
"summaryModel": [
"纪要模型",
"議事録モデル",
"Minutes model"
],
"apiKey": [
"API Key",
"API キー",
"API key"
],
"test": [
"测试连接",
"接続テスト",
"Test"
],
"cloudAsr": [
"云端语音识别（MRA_ASR=cloud 时使用）",
"クラウド音声認識（MRA_ASR=cloud のとき）",
"Cloud speech recognition (MRA_ASR=cloud)"
],
"asrModel": [
"模型",
"モデル",
"Model"
],
"language": [
"语言（留空自动）",
"言語（空欄で自動）",
"Language (empty = auto)"
],
"saved": [
"已保存",
"保存しました",
"Saved"
],
"serverInfo": [
"服务器",
"サーバー",
"Server"
],
"empty": [
"还没有会议。点左上角“新会议”开始录音或上传。",
"会議はまだありません。「新しい会議」から始めましょう。",
"No meetings yet. Start with “New meeting”."
],
"noMatch": [
"没有符合条件的会议",
"該当する会議はありません",
"No matching meetings"
],
"micDenied": [
"无法使用麦克风：请允许浏览器访问麦克风（需要 HTTPS）。",
"マイクを使えません。ブラウザで許可してください（HTTPS が必要）。",
"Cannot use the microphone. Allow it in the browser (HTTPS required)."
],
"tabNoAudio": [
"没有拿到标签页声音：分享时请勾选“分享标签页音频”。",
"タブの音声を取得できませんでした。「タブの音声を共有」をオンにしてください。",
"No tab audio: tick “Share tab audio” when sharing."
],
"leaveWarn": [
"正在录音，离开会丢失录音。",
"録音中です。離れると録音が失われます。",
"Recording in progress; leaving loses it."
],
"tooLong": [
"录音超过服务器上限",
"録音がサーバーの上限を超えています",
"Recording exceeds the server limit"
],
"secureCtx": [
"浏览器只在 HTTPS 下允许录音。请用 https:// 访问，或先上传录音文件。",
"録音は HTTPS でのみ使えます。https:// でアクセスするか、ファイルをアップロードしてください。",
"Browsers only allow recording over HTTPS. Use https:// or upload a file."
],
"usage": [
"用量",
"使用量",
"Usage"
],
"lines": [
"句",
"行",
"lines"
],
"back": [
"会议库",
"ライブラリ",
"Library"
],
"more": [
"更多",
"その他",
"More"
],
"aiTab": [
"AI 处理",
"AI 処理",
"AI"
],
"usagePage": [
"用量",
"使用量",
"Usage"
],
"meetingType": [
"会议类型",
"会議の種類",
"Meeting type"
],
"manageTpl": [
"管理模板",
"テンプレート管理",
"Templates"
],
"sec_topics": [
"议题纪要",
"議題別議事録",
"Topics"
],
"sec_decisions": [
"决策记录",
"決定事項",
"Decisions"
],
"sec_actions": [
"待办清单",
"ToDo",
"Action items"
],
"sec_open_questions": [
"未决问题",
"未解決の課題",
"Open questions"
],
"sec_email": [
"会后邮件",
"フォローアップメール",
"Follow-up email"
],
"aiGenerate": [
"生成所选",
"選択項目を生成",
"Generate selected"
],
"aiRegen": [
"重新生成",
"再生成",
"Regenerate"
],
"aiStale": [
"已过期：转写改过",
"期限切れ：文字起こしが変更されました",
"Out of date: transcript changed"
],
"aiEdited": [
"已手改",
"手動編集済み",
"Edited"
],
"aiRunning": [
"AI 处理中",
"AI 処理中",
"AI running"
],
"aiFailed": [
"AI 处理失败：",
"AI 処理に失敗：",
"AI run failed: "
],
"aiEmpty": [
"还没有 AI 处理结果。选好会议类型和要生成的内容，点“生成所选”。",
"AI 処理の結果はまだありません。会議の種類と項目を選んで「選択項目を生成」を押してください。",
"No AI results yet. Pick a meeting type and sections, then Generate."
],
"aiLocal": [
"这场会议设为“仅本地”，不能使用 AI 处理（需要把文字发给大模型）。",
"この会議は「ローカルのみ」のため AI 処理は使えません。",
"This meeting is local-only, so AI processing is unavailable."
],
"aiNoKey": [
"还没有配置 AI Key，请先到“设置”填写。",
"AI キーが未設定です。「設定」で入力してください。",
"No AI key configured; add one in Settings."
],
"topicRange": [
"时间",
"時間",
"Time"
],
"conclusion": [
"结论",
"結論",
"Conclusion"
],
"reason": [
"理由",
"理由",
"Reason"
],
"followUp": [
"跟进",
"フォロー",
"Follow-up"
],
"copyMd": [
"复制为 Markdown",
"Markdown でコピー",
"Copy as Markdown"
],
"exportCsv": [
"导出 CSV",
"CSV を書き出す",
"Export CSV"
],
"addRow": [
"新增一条",
"追加",
"Add"
],
"copied": [
"已复制",
"コピーしました",
"Copied"
],
"copy": [
"复制",
"コピー",
"Copy"
],
"subject": [
"主题",
"件名",
"Subject"
],
"tone": [
"语气",
"口調",
"Tone"
],
"tone_formal": [
"正式",
"フォーマル",
"Formal"
],
"tone_brief": [
"简洁",
"簡潔",
"Brief"
],
"emailLang": [
"语言",
"言語",
"Language"
],
"sameLang": [
"同会议语言",
"会議と同じ",
"Same as meeting"
],
"emailNote": [
"只生成草稿供你复制，不会代发邮件。",
"下書きを作るだけで、送信はしません。",
"Draft only; nothing is sent."
],
"estTitle": [
"用量预估",
"使用量の見積もり",
"Usage estimate"
],
"estCalls": [
"调用次数",
"呼び出し回数",
"Calls"
],
"estIn": [
"输入 token",
"入力トークン",
"Input tokens"
],
"estOut": [
"输出 token",
"出力トークン",
"Output tokens"
],
"estCost": [
"预估费用",
"見積もり費用",
"Estimated cost"
],
"estNoPrice": [
"未设置单价，只显示 token",
"単価未設定のためトークンのみ",
"No price set; tokens only"
],
"estCal": [
"已按最近 {n} 次实际用量校准",
"直近 {n} 回の実績で補正済み",
"Calibrated on the last {n} calls"
],
"estUncal": [
"尚未校准，按字数估算",
"未補正（文字数から推定）",
"Not calibrated yet (from character counts)"
],
"estReads": [
"这次会把逐字稿再发给大模型读一遍。",
"今回は文字起こし全体をもう一度モデルに送ります。",
"This run sends the whole transcript to the model again."
],
"estOver": [
"预估费用超过 {v}，请确认后再开始。",
"見積もりが {v} を超えています。確認してから開始してください。",
"Estimated cost exceeds {v}; please confirm."
],
"estBill": [
"费用按单价估算，以服务商账单为准。",
"費用は単価からの推定です。正確な金額はプロバイダーの請求をご確認ください。",
"Costs are estimates from unit prices; your provider bill is authoritative."
],
"startRun": [
"开始生成",
"生成を開始",
"Start"
],
"overwriteEdited": [
"待办清单有手动修改，重新生成会覆盖这些修改。继续？",
"ToDo は手動で編集されています。再生成すると上書きされます。続けますか？",
"Action items were edited by hand; regenerating replaces those edits. Continue?"
],
"meetingUsage": [
"本场 AI 用量",
"この会議の AI 使用量",
"AI usage for this meeting"
],
"calls": [
"次",
"回",
"calls"
],
"tokensIn": [
"输入",
"入力",
"In"
],
"tokensOut": [
"输出",
"出力",
"Out"
],
"cost": [
"费用",
"費用",
"Cost"
],
"f_refine": [
"转写精修",
"文字起こし校正",
"Transcript refine"
],
"f_ai:generate": [
"AI 纪要（议题/决策/待办/未决）",
"AI 議事録",
"AI minutes"
],
"f_ai:email": [
"会后邮件",
"フォローアップメール",
"Follow-up email"
],
"f_translate": [
"会后翻译",
"会議後翻訳",
"Translation"
],
"f_live": [
"实时翻译",
"リアルタイム翻訳",
"Live translation"
],
"f_legacy": [
"升级前的历史用量",
"アップデート前の使用量",
"Before this update"
],
"today": [
"今天",
"今日",
"Today"
],
"thisMonth": [
"本月",
"今月",
"This month"
],
"allTime": [
"全部",
"全期間",
"All time"
],
"last30": [
"最近 30 天",
"直近 30 日",
"Last 30 days"
],
"byFeature": [
"按功能",
"機能別",
"By feature"
],
"byModel": [
"按模型",
"モデル別",
"By model"
],
"byMeeting": [
"按会议（前 20）",
"会議別（上位 20）",
"By meeting (top 20)"
],
"usageCsv": [
"导出明细 CSV",
"明細 CSV を書き出す",
"Export CSV"
],
"noUsage": [
"还没有 AI 调用记录。",
"AI の呼び出し記録はまだありません。",
"No AI calls yet."
],
"aiSettings": [
"AI 处理与费用",
"AI 処理と費用",
"AI processing & cost"
],
"aiAuto": [
"转写完成后自动生成议题纪要、决策、待办和未决问题",
"文字起こし後に議事録などを自動生成する",
"Generate minutes automatically after transcription"
],
"prices": [
"模型单价（每 100 万 token）",
"モデル単価（100 万トークンあたり）",
"Model prices (per 1M tokens)"
],
"model": [
"模型",
"モデル",
"Model"
],
"inPrice": [
"输入价",
"入力単価",
"Input"
],
"outPrice": [
"输出价",
"出力単価",
"Output"
],
"currency": [
"币种",
"通貨",
"Currency"
],
"presetHint": [
"未填写的模型使用预置官方价（美元）：",
"未入力のモデルはプリセット価格（USD）を使います：",
"Models without a price use the preset (USD): "
],
"confirmOver": [
"单次预估超过以下金额时再确认一次",
"1 回の見積もりがこの金額を超えたら確認する",
"Ask to confirm when one run is estimated above"
],
"newTpl": [
"新建模板",
"新規テンプレート",
"New template"
],
"tplName": [
"名称",
"名前",
"Name"
],
"tplSections": [
"包含的板块",
"含める項目",
"Sections"
],
"tplInstr": [
"补充要求（选填）",
"追加の指示（任意）",
"Extra instructions (optional)"
],
"builtin": [
"内置",
"組み込み",
"Built-in"
],
"edit": [
"编辑",
"編集",
"Edit"
],
"close": [
"关闭",
"閉じる",
"Close"
],
"sec_chapters": [
"章节",
"チャプター",
"Chapters"
],
"sec_speakers": [
"发言分析",
"発言分析",
"Speakers"
],
"sec_keywords": [
"关键词",
"キーワード",
"Keywords"
],
"sec_signals": [
"风险与分歧",
"リスクと対立",
"Risks & disagreements"
],
"f_ai:qa": [
"会议问答",
"会議 Q&A",
"Meeting Q&A"
],
"f_ai:cross": [
"项目汇总",
"プロジェクトまとめ",
"Project summary"
],
"talkShare": [
"发言时长占比（本地统计，不花费用）",
"発言時間の割合（ローカル集計・無料）",
"Talk time (local, free)"
],
"turns": [
"次发言",
"回",
"turns"
],
"longest": [
"最长",
"最長",
"longest"
],
"sig_disagreement": [
"分歧",
"意見の相違",
"Disagreement"
],
"sig_risk": [
"风险",
"リスク",
"Risk"
],
"sig_concern": [
"顾虑",
"懸念",
"Concern"
],
"sig_tension": [
"紧张",
"緊張",
"Tension"
],
"lvl_high": [
"高",
"高",
"High"
],
"lvl_medium": [
"中",
"中",
"Medium"
],
"lvl_low": [
"低",
"低",
"Low"
],
"kw_term": [
"术语",
"用語",
"Term"
],
"kw_person": [
"人名",
"人名",
"Person"
],
"kw_org": [
"机构",
"組織",
"Org"
],
"kw_product": [
"产品",
"製品",
"Product"
],
"kw_other": [
"其他",
"その他",
"Other"
],
"addGlossary": [
"+词库",
"+用語集",
"+Glossary"
],
"inGlossary": [
"已在词库",
"登録済み",
"In glossary"
],
"glossaryHits": [
"词库命中",
"用語集ヒット",
"Glossary hits"
],
"kwHint": [
"点关键词可在转写里高亮出现位置。",
"キーワードをクリックすると文字起こしで強調表示します。",
"Click a keyword to highlight it in the transcript."
],
"qaTitle": [
"问这场会议",
"この会議に質問",
"Ask this meeting"
],
"qaPh": [
"例如：预算最后定了多少？谁负责上线？",
"例：予算はいくらに決まった？",
"e.g. What budget was agreed?"
],
"qaAsk": [
"提问",
"質問",
"Ask"
],
"qaEach": [
"每问约 {v}",
"1 問あたり約 {v}",
"About {v} per question"
],
"qaNotFound": [
"会议中没有提到",
"会議では言及されていません",
"Not mentioned in the meeting"
],
"qaClear": [
"清空问答",
"履歴を消去",
"Clear history"
],
"qaOnly": [
"只根据本场转写回答，每条回答都带出处。",
"この会議の文字起こしだけを根拠に、出典つきで答えます。",
"Answers only from this transcript, with sources."
],
"qaConfirm": [
"这次提问预估 {v}，超过了确认金额，继续吗？",
"今回の質問は約 {v} で確認金額を超えます。続けますか？",
"This question is estimated at {v}, above your confirmation amount. Continue?"
],
"cross": [
"项目汇总",
"プロジェクトまとめ",
"Project summary"
],
"glossary": [
"词库",
"用語集",
"Glossary"
],
"crossIntro": [
"按标签或手动挑选，把多场会议的 AI 结果汇总成一份项目进展。只读取各场已生成的 AI 结果，不重读全文。",
"タグまたは手動選択で、複数会議の AI 結果をまとめます。",
"Combine the AI results of several meetings, by tag or by hand."
],
"byTag": [
"按标签",
"タグで選ぶ",
"By tag"
],
"pickTag": [
"选择标签…",
"タグを選択…",
"Pick a tag…"
],
"byPick": [
"在会议库勾选会议后点“汇总所选”。",
"ライブラリで会議を選び「まとめる」を押してください。",
"Or select meetings in the Library and press “Summarize selected”."
],
"members": [
"包含的会议",
"対象の会議",
"Meetings"
],
"noAi": [
"无 AI 结果，跳过",
"AI 結果なし・除外",
"No AI result, skipped"
],
"runCross": [
"生成汇总…",
"まとめを生成…",
"Summarize…"
],
"crossStale": [
"会议有变化，可重新汇总",
"会議が更新されています",
"Meetings changed since this summary"
],
"timeline": [
"时间线",
"タイムライン",
"Timeline"
],
"actionTrack": [
"待办跟踪",
"ToDo 追跡",
"Action tracking"
],
"st_open": [
"未完成",
"未完了",
"Open"
],
"st_done": [
"已完成",
"完了",
"Done"
],
"st_maybe_done": [
"可能已完成",
"完了の可能性",
"Maybe done"
],
"needTwo": [
"至少要有两场带 AI 结果的会议。",
"AI 結果のある会議が 2 件以上必要です。",
"Needs at least two meetings with AI results."
],
"sumSel": [
"汇总所选",
"選択をまとめる",
"Summarize selected"
],
"glossaryIntro": [
"这里的词条会用于转写精修和词典纠错，也能在会议的关键词里一键加入。",
"ここの用語は文字起こしの校正に使われます。",
"Terms here are used to correct transcripts."
],
"term": [
"词条",
"用語",
"Term"
],
"aliases": [
"别名（用 | 分隔）",
"別名（| 区切り）",
"Aliases (| separated)"
],
"note": [
"备注",
"メモ",
"Note"
],
"source": [
"来源",
"出典",
"Source"
],
"importCsv": [
"导入 CSV",
"CSV 取り込み",
"Import CSV"
],
"exportCsv2": [
"导出 CSV",
"CSV 書き出し",
"Export CSV"
],
"addTerm": [
"添加",
"追加",
"Add"
],
"imported": [
"已导入 {n} 条",
"{n} 件取り込みました",
"Imported {n}"
],
"noTerms": [
"词库还是空的。",
"用語集は空です。",
"No terms yet."
],
"src_user": [
"手动",
"手動",
"Manual"
],
"src_learned": [
"来自会议",
"会議から",
"From meeting"
],
"src_import": [
"导入",
"取り込み",
"Import"
],
"tabAiDesk": [
"AI 处理",
"AI 処理",
"AI"
],
"tabTranslate": [
"翻译",
"翻訳",
"Translation"
],
"tabCaptions": [
"实时字幕",
"ライブ字幕",
"Live captions"
],
"speakersCard": [
"说话人",
"話者",
"Speakers"
],
"genderUnknown": [
"未标注",
"未設定",
"Unlabeled"
],
"genderNote": [
"男声/女声按声音判断，可能判错，可以手动改。",
"男声/女声は声から推定しています。誤りは手動で直せます。",
"Voice labels are guessed from the voice and can be wrong; change them by hand."
],
"spkModels": [
"说话人分离",
"話者分離",
"Speaker separation"
],
"spkModelsIntro": [
"会后把“对方”声音分成不同的人，并标出男声或女声。需下载约 {n}MB 模型。",
"会議後に相手側の声を人ごとに分け、男声/女声を付けます。約 {n}MB のモデルが必要です。",
"After a meeting, splits the remote audio into speakers and labels male/female voices. Needs about {n} MB of models."
],
"spkEnabled": [
"会后自动区分说话人",
"会議後に話者を自動で分ける",
"Separate speakers after each meeting"
],
"roomMode": [
"会议室模式：麦克风里也有多人（多人共用一台电脑开会）",
"会議室モード：マイク側にも複数人がいる",
"Meeting-room mode: several people on the microphone too"
],
"genderLabels": [
"显示男声/女声",
"男声/女声を表示",
"Show male/female voice labels"
],
"install": [
"下载",
"ダウンロード",
"Download"
],
"installed": [
"已安装",
"インストール済み",
"Installed"
],
"remove": [
"删除",
"削除",
"Remove"
],
"liveCapsDesk": [
"实时字幕与翻译（录音前勾选才生效）",
"ライブ字幕と翻訳（録音前に設定）",
"Live captions and translation (set before recording)"
],
"liveTlTo": [
"同时翻译成",
"同時に翻訳",
"Also translate into"
],
"liveTlNone": [
"只要字幕，不翻译",
"字幕のみ",
"Captions only"
],
"liveLocalDesk": [
"“仅本地”会议只能开字幕，不能翻译。",
"「ローカルのみ」の会議では翻訳できません。",
"Local-only meetings can have captions but no translation."
],
"tlExport": [
"导出带译文",
"訳文つきで書き出し",
"Export with translation"
],
"tlStart": [
"翻译",
"翻訳する",
"Translate"
],
"usageNav": [
"用量",
"使用量",
"Usage"
],
"crossNav": [
"项目汇总",
"プロジェクトまとめ",
"Projects"
],
"storageCard": [
"存储",
"ストレージ",
"Storage"
],
"deleteAudioOnly": [
"只删录音",
"録音だけ削除",
"Delete audio only"
],
"selectMode": [
"多选",
"複数選択",
"Select"
],
"tagFilter": [
"按标签筛选",
"タグで絞り込み",
"Filter by tag"
],
"tagsPh": [
"标签，用逗号分隔",
"タグ（カンマ区切り）",
"Tags, comma separated"
],
"confirmRun": [
"预估 {v}，超过了确认金额，继续吗？",
"見積もり {v} は確認金額を超えます。続けますか？",
"Estimated {v}, above your confirmation amount. Continue?"
],
"overwriteQ": [
"待办被手动改过，重新生成会覆盖这些修改，继续吗？",
"ToDo は手動で編集されています。再生成すると上書きされます。続けますか？",
"The action items were edited by hand; regenerating replaces those edits. Continue?"
],
"jumpLine": [
"跳到原文",
"原文へ",
"Go to line"
],
"none": [
"无",
"なし",
"None"
],
"refresh": [
"刷新",
"更新",
"Refresh"
],
"spkInTalk": [
"发言人",
"話者",
"Speaker"
],
"aiTemplate": [
"会议类型",
"会議タイプ",
"Meeting type"
],
"importMedia": [
"导入音视频",
"音声・動画を取り込む",
"Import audio/video"
],
"importStarted": [
"已开始导入 {n} 个文件，完成后会出现在列表里",
"{n} 件の取り込みを開始しました。終わると一覧に表示されます",
"Importing {n} file(s); they appear in the list when done"
],
"stage_importing": [
"正在读取文件",
"ファイルを読み込み中",
"Reading file"
],
"stage_transcribing": [
"正在转写",
"文字起こし中",
"Transcribing"
],
"stage_diarizing": [
"正在区分说话人",
"話者を識別中",
"Separating speakers"
],
"stage_local_minutes": [
"本地模型正在写纪要",
"ローカルモデルが議事録を作成中",
"Local model is writing the minutes"
],
"localByModel": [
"本地生成（{m}）",
"ローカル生成（{m}）",
"Generated locally ({m})"
],
"localRun": [
"用本地模型写纪要",
"ローカルモデルで議事録を作成",
"Write minutes with the local model"
],
"localRunning": [
"录音时不能运行本地模型，请在录音结束后再试",
"録音中はローカルモデルを使えません。録音後にお試しください",
"The local model cannot run while recording; try again afterwards"
],
"localTitle": [
"本地小模型（离线纪要）",
"ローカル小型モデル（オフライン議事録）",
"Local model (offline minutes)"
],
"localIntro": [
"“仅本地”、断网或没有 Key 的会议，用本机模型写摘要、决策和待办，内容不离开这台电脑。质量低于云端大模型，分析需要几分钟。",
"「ローカルのみ」、オフライン、キー未設定の会議で、要約・決定事項・ToDo をこの PC 内で作成します。クラウドの大規模モデルより精度は低く、数分かかります。",
"For local-only meetings, or without network or key, a model on this computer writes the summary, decisions and action items. Nothing leaves the computer. Quality is below large cloud models and it takes a few minutes."
],
"localEnabled": [
"会后自动使用",
"会議後に自動で使う",
"Use automatically after meetings"
],
"localUnsupported": [
"这台电脑的处理器不支持（需要 AVX2），会继续使用规则版分析。",
"この PC のプロセッサーは対応していません（AVX2 が必要）。ルール版の分析を使います。",
"This processor is not supported (AVX2 needed); rule-based analysis stays in use."
],
"localBest": [
"推荐，需约 3 GB 空闲内存",
"推奨。空きメモリ約 3 GB が必要",
"Recommended; needs about 3 GB of free memory"
],
"localSmall": [
"空闲内存不足 3 GB 时使用",
"空きメモリが 3 GB 未満のときに使用",
"Used when less than 3 GB of memory is free"
],
"localFree": [
"当前空闲内存约 {n} GB",
"現在の空きメモリ 約 {n} GB",
"About {n} GB of memory is free now"
],
"voicesTitle": [
"跨会议认人",
"会議をまたいだ話者の認識",
"Recognise people across meetings"
],
"voicesIntro": [
"在会议的说话人卡片里点“记住这个人”后，以后的会议会自动显示姓名。声纹加密存放在本机，不上传、不导出。",
"会議の話者カードで「この人を覚える」を押すと、以降の会議で名前が自動表示されます。声紋は暗号化してこの PC に保存し、送信や書き出しはしません。",
"After “Remember this person” on a meeting's speaker card, later meetings show the name by themselves. Voiceprints are stored encrypted on this computer, never uploaded or exported."
],
"voicesOn": [
"自动识别已记住的人",
"覚えた人を自動で認識する",
"Recognise remembered people automatically"
],
"voicesNone": [
"还没有记住任何人",
"まだ誰も覚えていません",
"Nobody remembered yet"
],
"voicesDelAll": [
"删除全部声纹",
"すべての声紋を削除",
"Delete all voiceprints"
],
"voicesDelConfirm": [
"删除后无法恢复，以后的会议不再识别。已显示的姓名不变。确定删除？",
"削除すると元に戻せず、以降の会議で認識されません。表示済みの名前は残ります。削除しますか？",
"This cannot be undone and later meetings will not recognise them. Names already shown stay. Delete?"
],
"voicesNeedModels": [
"需要先安装“说话人识别”模型",
"先に話者識別モデルをインストールしてください",
"Install the speaker models first"
],
"voiceRemember": [
"记住这个人",
"この人を覚える",
"Remember this person"
],
"voiceName": [
"姓名",
"名前",
"Name"
],
"voiceConsent": [
"已取得本人同意",
"本人の同意を得ました",
"This person has agreed"
],
"voiceConsentNote": [
"声纹属于生物特征信息。请先告诉对方：声纹只加密保存在这台电脑，用于以后的会议自动显示姓名，可随时删除。",
"声紋は生体情報です。この PC に暗号化して保存し、以降の会議で名前を表示するために使うこと、いつでも削除できることを本人に伝えてください。",
"A voiceprint is biometric data. Tell the person that it is stored encrypted on this computer only, is used to show their name in later meetings, and can be deleted at any time."
],
"voiceSaved": [
"已记住 {n}，以后的会议会自动识别",
"{n} さんを覚えました。以降の会議で自動認識します",
"{n} is remembered and will be recognised in later meetings"
],
"voiceNoAudio": [
"这位说话人的录音已删除，无法记住",
"この話者の録音は削除済みのため覚えられません",
"The audio of this speaker is gone, so the voice cannot be remembered"
],
"voiceTooShort": [
"这位说话人说话太少（至少需要约 4 秒）",
"この話者の発言が短すぎます（約 4 秒以上必要）",
"Too little speech from this person (about 4 seconds needed)"
],
"voiceAuto": [
"自动识别",
"自動認識",
"Recognised"
],
"voiceAutoTip": [
"由声纹自动识别，可能有误。改名即可纠正。",
"声紋による自動認識です。違う場合は名前を変更してください。",
"Recognised by voice and may be wrong. Rename to correct it."
],
"mergeInto": [
"合并到…",
"統合先…",
"Merge into…"
],
"mergeConfirm": [
"把“{a}”的全部发言归到“{b}”，不能拆回。确定合并？",
"「{a}」の発言をすべて「{b}」にまとめます。元に戻せません。統合しますか？",
"All lines of “{a}” move to “{b}”. This cannot be split again. Merge?"
],
"learnAsk": [
"把这个改动加入词库？以后自动替换。",
"この修正を用語集に追加しますか？以降は自動で置き換えます。",
"Add this correction to the glossary? It will be replaced automatically from now on."
],
"learnAdd": [
"加入词库",
"用語集に追加",
"Add to glossary"
],
"learnDone": [
"已加入词库：{a} → {b}",
"用語集に追加しました：{a} → {b}",
"Added to the glossary: {a} → {b}"
],
"learnPick": [
"选择词库",
"用語集を選択",
"Pick a glossary"
],
"learnToggle": [
"手动改逐字稿后，提示加入词库",
"文字起こしを手直ししたとき、用語集への追加を提案する",
"Offer to add manual transcript corrections to the glossary"
],
"learnFrom": [
"来自会议",
"会議から",
"From meeting"
],
"undo": [
"撤销",
"元に戻す",
"Undo"
],
"dismiss": [
"忽略",
"無視",
"Dismiss"
],
"pushBtn": [
"发送纪要…",
"議事録を送信…",
"Send minutes…"
],
"pushTitle": [
"发送纪要",
"議事録を送信",
"Send minutes"
],
"pushTo": [
"发送到",
"送信先",
"Send to"
],
"pushNoTarget": [
"还没有配置发送目标。请到“设置 → 发送纪要”添加。",
"送信先がありません。「設定 → 議事録の送信」で追加してください。",
"No target yet. Add one in Settings → Sending minutes."
],
"pushLocal": [
"这场会议设为“仅本地”，不能发送。要发送请先改为“允许上云”。",
"この会議は「ローカルのみ」のため送信できません。送信するには「クラウド許可」に変更してください。",
"This meeting is local only and cannot be sent. Allow cloud for it first."
],
"pushWarn": [
"将发送下面的纪要文字，不含录音和逐字稿。发出后无法撤回。",
"以下の議事録テキストを送信します。録音と文字起こしは含みません。送信後は取り消せません。",
"The minutes below will be sent, without audio or transcript. This cannot be taken back."
],
"pushParts": [
"内容较长，将分 {n} 条发送",
"長いため {n} 件に分けて送信します",
"Long text: sent as {n} messages"
],
"pushSend": [
"确认发送",
"送信する",
"Send now"
],
"pushSending": [
"发送中…",
"送信中…",
"Sending…"
],
"pushOk": [
"已发送",
"送信しました",
"Sent"
],
"pushFailed": [
"发送失败",
"送信に失敗しました",
"Sending failed"
],
"pushChanged": [
"预览后纪要有变化，已更新预览，请再确认一次",
"プレビュー後に議事録が変わりました。更新したので再度ご確認ください",
"The minutes changed after the preview. It is updated; please check again"
],
"pushHistory": [
"发送记录",
"送信履歴",
"Sent before"
],
"pushRetry": [
"重新发送",
"再送信",
"Send again"
],
"pushAttempts": [
"尝试 {n} 次",
"{n} 回試行",
"{n} attempt(s)"
],
"pushSettings": [
"发送纪要",
"議事録の送信",
"Sending minutes"
],
"pushIntro": [
"使用你自己的群机器人或邮箱。地址、密钥和密码只存在系统钥匙串，保存后不再显示。每次发送前都会预览并确认。",
"ご自身のグループボットまたはメールを使います。アドレス、シークレット、パスワードは OS のキーチェーンだけに保存し、再表示しません。送信前に毎回プレビューで確認します。",
"Uses your own group bot or mailbox. Addresses, secrets and passwords are kept only in the system keychain and not shown again. Every message is previewed and confirmed before sending."
],
"ch_feishu": [
"飞书群机器人",
"Feishu / Lark ボット",
"Feishu / Lark bot"
],
"ch_dingtalk": [
"钉钉群机器人",
"DingTalk ボット",
"DingTalk bot"
],
"ch_slack": [
"Slack",
"Slack",
"Slack"
],
"ch_email": [
"邮箱",
"メール",
"E-mail"
],
"pushName": [
"备注名（如：产品组群）",
"名前（例：製品チーム）",
"Name (e.g. product team)"
],
"pushUrl": [
"Webhook 地址",
"Webhook URL",
"Webhook address"
],
"pushSecret": [
"签名密钥（可选）",
"署名シークレット（任意）",
"Signing secret (optional)"
],
"pushKeep": [
"已保存，留空表示不改",
"保存済み。空欄なら変更しません",
"Saved; leave empty to keep"
],
"pushSet": [
"已配置",
"設定済み",
"Set up"
],
"mailHost": [
"SMTP 服务器",
"SMTP サーバー",
"SMTP server"
],
"mailPort": [
"端口",
"ポート",
"Port"
],
"mailUser": [
"用户名",
"ユーザー名",
"User name"
],
"mailPass": [
"密码或授权码",
"パスワード",
"Password"
],
"mailFrom": [
"发件人",
"差出人",
"From"
],
"mailTo": [
"收件人（逗号分隔）",
"宛先（カンマ区切り）",
"To (comma separated)"
],
"mailPdf": [
"附上纪要 PDF（不含逐字稿）",
"議事録 PDF を添付（文字起こしは含まない）",
"Attach the minutes as PDF (without transcript)"
],
"cleanTitle": [
"录音自动清理",
"録音の自動削除",
"Automatic audio cleanup"
],
"cleanIntro": [
"只删除录音文件，逐字稿和纪要保留。正在录音、处理中或处理失败的会议不会清理。",
"録音ファイルだけを削除し、文字起こしと議事録は残します。録音中・処理中・処理失敗の会議は対象外です。",
"Deletes audio files only; transcript and minutes stay. Meetings being recorded or processed, or that failed, are left alone."
],
"cleanKeep": [
"录音保留天数",
"録音を残す日数",
"Days to keep audio"
],
"cleanOn": [
"开启",
"オンにする",
"Turn on"
],
"cleanOff": [
"关闭",
"オフにする",
"Turn off"
],
"cleanApply": [
"修改",
"変更",
"Change"
],
"cleanConfirm": [
"现在有 {n} 场会议的录音超过 {d} 天，共 {s}，开启后会立即删除，无法恢复。确定开启？",
"{d} 日を過ぎた録音が {n} 件（{s}）あり、オンにするとすぐに削除され、元に戻せません。オンにしますか？",
"{n} meeting(s) have audio older than {d} days ({s}). Turning this on deletes it now, for good. Continue?"
],
"cleanConfirm0": [
"现在没有超过 {d} 天的录音。以后到期的录音会自动删除，无法恢复。确定开启？",
"{d} 日を過ぎた録音は今はありません。今後は期限が来ると自動で削除され、元に戻せません。オンにしますか？",
"No audio is older than {d} days now. From now on, audio that gets older is deleted for good. Continue?"
],
"cleanActive": [
"已开启：录音保留 {d} 天",
"オン：録音を {d} 日間保存",
"On: audio is kept for {d} days"
],
"cleanLog": [
"清理日志",
"削除の記録",
"Cleanup log"
],
"cleanLogNone": [
"还没有清理过",
"まだ削除はありません",
"Nothing cleaned yet"
],
"overlayOpen": [
"字幕悬浮窗",
"字幕ウィンドウ",
"Caption window"
],
"overlayWait": [
"等待说话…",
"発話を待っています…",
"Waiting for speech…"
],
"overlayFont": [
"字号",
"文字サイズ",
"Text size"
],
"overlayOpacity": [
"背景不透明度",
"背景の濃さ",
"Background opacity"
],
"overlayClose": [
"关闭",
"閉じる",
"Close"
],
"scTitle": [
"收音自检",
"録音前の音声チェック",
"Audio check"
],
"scPrivacy": [
"只在本机计算音量，不保存录音，也不上传。",
"この端末で音量を測るだけです。録音の保存も送信もしません。",
"Only measures levels on this device. Nothing is saved or uploaded."
],
"scMe": [
"我（麦克风）",
"自分（マイク）",
"Me (microphone)"
],
"scThem": [
"对方（电脑播放的声音）",
"相手（パソコンの再生音）",
"Them (computer audio)"
],
"scLevel": [
"电平",
"音量",
"Level"
],
"scNoDevice": [
"没有找到设备",
"デバイスが見つかりません",
"No device found"
],
"scChecking": [
"检测中",
"確認中",
"Checking"
],
"scPhase_starting": [
"正在打开设备。如果弹出权限请求，请选择允许。",
"デバイスを開いています。許可を求められたら許可してください。",
"Opening devices. If asked for permission, choose Allow."
],
"scPhase_tone": [
"正在播放测试音，请先不要说话。",
"テスト音を再生しています。まだ話さないでください。",
"Playing a test sound. Please don't speak yet."
],
"scPhase_speak": [
"请用平时开会的音量说一句话。",
"会議のときの声の大きさで、ひとこと話してください。",
"Now say a sentence at your normal meeting volume."
],
"scPhase_listen": [
"请在会议软件里播放它的测试音。",
"会議アプリでテスト音を再生してください。",
"Play the test sound in your meeting app now."
],
"scAllPass": [
"两路声音都能录到。",
"両方の音声を録音できます。",
"Both sides can be recorded."
],
"scSomeFail": [
"检测完成，请查看下面的结果。",
"確認が終わりました。下の結果をご覧ください。",
"Check finished. See the results below."
],
"scV_pass": [
"通过",
"OK",
"OK"
],
"scV_too_quiet": [
"音量过低",
"音量が小さい",
"Too quiet"
],
"scV_no_signal": [
"无信号",
"信号なし",
"No signal"
],
"scV_device_unavailable": [
"设备不可用",
"デバイス使用不可",
"Device unavailable"
],
"scV_permission_denied": [
"权限不足",
"権限なし",
"No permission"
],
"scV_pending": [
"待验证",
"未確認",
"Not verified"
],
"scV_unsupported": [
"当前环境不支持",
"この環境では非対応",
"Not supported here"
],
"scUnsupported": [
"当前系统不能录制电脑播放的声音，只能录麦克风。",
"このシステムではパソコンの再生音を録音できません。マイクのみ録音します。",
"This system cannot record computer audio. Only the microphone is recorded."
],
"scMicPending": [
"没有听到说话声。请重新检测，并在提示后说一句话。",
"話し声が確認できませんでした。もう一度確認し、案内が出たら話してください。",
"No speech was heard. Check again and speak when prompted."
],
"scMicWin": [
"1. 打开“设置 → 系统 → 声音 → 输入”，选择实际使用的麦克风。\n2. 确认没有静音，并调高输入音量；也检查耳机上的静音键。\n3. 在同一页运行麦克风测试并试听。\n4. 仍然过弱时，换耳机或 USB 麦克风后重新检测。",
"1. 「設定 → システム → サウンド → 入力」で、実際に使うマイクを選びます。\n2. ミュートを解除し、入力音量を上げます。ヘッドセットのミュートボタンも確認します。\n3. 同じ画面でマイクのテストを行い、聞いてみます。\n4. まだ小さい場合は、ヘッドセットや USB マイクに替えて再確認します。",
"1. Open Settings → System → Sound → Input and choose the microphone you use.\n2. Make sure it is not muted and raise the input volume; check the mute button on your headset too.\n3. Run the microphone test on the same page and listen to it.\n4. If it is still weak, switch to a headset or USB microphone and check again."
],
"scMicMac": [
"1. 打开“系统设置 → 声音 → 输入”，选择实际使用的麦克风。\n2. 调高输入音量，说话时确认输入电平会动；也检查耳机上的静音键。\n3. 仍然过弱时，换耳机或 USB 麦克风后重新检测。",
"1. 「システム設定 → サウンド → 入力」で、実際に使うマイクを選びます。\n2. 入力音量を上げ、話すと入力レベルが動くことを確認します。ヘッドセットのミュートボタンも確認します。\n3. まだ小さい場合は、ヘッドセットや USB マイクに替えて再確認します。",
"1. Open System Settings → Sound → Input and choose the microphone you use.\n2. Raise the input volume and check that the input level moves when you speak; check the mute button on your headset too.\n3. If it is still weak, switch to a headset or USB microphone and check again."
],
"scMicDeniedWin": [
"打开“设置 → 隐私和安全性 → 麦克风”，允许应用和桌面应用访问麦克风，然后重新检测。",
"「設定 → プライバシーとセキュリティ → マイク」で、アプリとデスクトップアプリのアクセスを許可してから再確認してください。",
"Open Settings → Privacy & security → Microphone, allow apps and desktop apps to use the microphone, then check again."
],
"scMicDeniedMac": [
"打开“系统设置 → 隐私与安全性 → 麦克风”，允许本应用，然后重新检测。如果仍然无效，请退出并重新打开本应用。",
"「システム設定 → プライバシーとセキュリティ → マイク」で本アプリを許可してから再確認してください。変わらない場合は、本アプリを終了して開き直してください。",
"Open System Settings → Privacy & Security → Microphone, allow this app, then check again. If nothing changes, quit and reopen this app."
],
"scSysPending": [
"测试音没有播放成功，还不能判断。请确认扬声器或耳机已连接，然后重新检测。",
"テスト音を再生できなかったため、判断できません。スピーカーやイヤホンの接続を確認し、再確認してください。",
"The test sound could not be played, so this is not verified yet. Check that speakers or headphones are connected, then check again."
],
"scSysWin": [
"1. 打开“音量混合器”，确认输出设备是你正在用的耳机或扬声器。\n2. 确认本应用和会议软件都没有静音，音量不要过低。\n3. 重新检测。",
"1. 「音量ミキサー」で、出力デバイスが使用中のイヤホンやスピーカーになっているか確認します。\n2. 本アプリと会議アプリがミュートでなく、音量が小さすぎないことを確認します。\n3. もう一度確認します。",
"1. Open the volume mixer and make sure the output device is the headphones or speakers you are using.\n2. Make sure neither this app nor your meeting app is muted or very low.\n3. Check again."
],
"scSysMac": [
"1. 打开“系统设置 → 声音 → 输出”，选择你正在用的耳机或扬声器。\n2. 重新检测。",
"1. 「システム設定 → サウンド → 出力」で、使用中のイヤホンやスピーカーを選びます。\n2. もう一度確認します。",
"1. Open System Settings → Sound → Output and choose the headphones or speakers you are using.\n2. Check again."
],
"scSysDeniedMac": [
"测试音已播放，但录到的全是静音，可能没有权限。打开“系统设置 → 隐私与安全性 → 录屏与系统录音”，在“仅系统录音”里允许本应用，然后重新检测。",
"テスト音は再生されましたが、録音は無音でした。権限がない可能性があります。「システム設定 → プライバシーとセキュリティ → 画面収録とシステムオーディオ録音」の「システムオーディオ録音のみ」で本アプリを許可し、再確認してください。",
"The test sound played but only silence was captured, so permission may be missing. Open System Settings → Privacy & Security → Screen & System Audio Recording, allow this app under System Audio Recording Only, then check again."
],
"scOpenSound": [
"打开声音设置",
"サウンド設定を開く",
"Open sound settings"
],
"scOpenPrivacy": [
"打开权限设置",
"権限の設定を開く",
"Open permission settings"
],
"scMeetTitle": [
"再核对一下会议软件",
"会議アプリも確認",
"Check your meeting app too"
],
"scMeetHow": [
"会议软件可能用了另一个输出设备，那样就录不到对方。点下面的按钮，然后在会议软件的音频设置里播放它的扬声器测试音。",
"会議アプリが別の出力デバイスを使っていると、相手の声を録音できません。下のボタンを押してから、会議アプリの音声設定でスピーカーのテスト音を再生してください。",
"Your meeting app may use a different output device, and then the other side is not recorded. Press the button below, then play the speaker test in your meeting app's audio settings."
],
"scMeetGo": [
"检测会议软件",
"会議アプリを確認",
"Check meeting app"
],
"scMeetAgain": [
"再检测一次会议软件",
"会議アプリを再確認",
"Check meeting app again"
],
"scMeetOk": [
"录到了声音。请确认刚才响的是会议软件的测试音。",
"音声を録音できました。鳴ったのが会議アプリのテスト音か確認してください。",
"Sound was captured. Make sure it was the meeting app's test sound."
],
"scMeetBad": [
"没有录到会议软件的声音。请把它的扬声器改成“与系统相同”或上面显示的设备，再检测一次。",
"会議アプリの音声を録音できませんでした。アプリのスピーカーを「システムと同じ」または上に表示されたデバイスに変えて、再確認してください。",
"No sound from the meeting app was captured. Set its speaker to \"Same as system\" or to the device shown above, then check again."
],
"scAgain": [
"重新检测",
"もう一度確認",
"Check again"
],
"scStart": [
"开始录音",
"録音を開始",
"Start recording"
],
"scStartAnyway": [
"知道了，仍然开始录音",
"了解して録音を開始",
"I understand, record anyway"
],
"scOnlyMic": [
"现在开始录音，只能录到你的声音，录不到对方。",
"このまま録音すると、自分の声だけが録音され、相手の声は入りません。",
"If you record now, only your own voice is captured, not the other side."
],
"scOnlySystem": [
"现在开始录音，只能录到对方，录不到你的声音。",
"このまま録音すると、相手の声だけが録音され、自分の声は入りません。",
"If you record now, only the other side is captured, not your voice."
],
"scClose": [
"关闭",
"閉じる",
"Close"
],
"scOpen": [
"收音自检",
"音声チェック",
"Audio check"
],
"scAdvice_first": [
"第一次录音前，建议先用 15 秒确认两边的声音都能录到。",
"初めて録音する前に、15 秒で両方の音声が録音できるか確認することをおすすめします。",
"Before your first recording, take 15 seconds to check that both sides can be recorded."
],
"scAdvice_changed": [
"麦克风或播放设备换过了，建议重新做一次收音自检。",
"マイクまたは再生デバイスが変わりました。もう一度音声チェックをおすすめします。",
"Your microphone or output device has changed. We suggest checking again."
],
"scMissing_mic": [
"本次没有录你的麦克风。",
"この録音にはマイクの音声が入っていません。",
"Your microphone is not being recorded."
],
"scMissing_system": [
"本次没有录到对方的声音（电脑播放的声音）。",
"この録音には相手の音声（パソコンの再生音）が入っていません。",
"The other side (computer audio) is not being recorded."
],
"scSilent_mic": [
"有一段时间没有录到你的声音了。如果你正在说话，请检查麦克风。",
"しばらく自分の声が録音されていません。話している場合は、マイクを確認してください。",
"Your voice has not been heard for a while. If you are speaking, check the microphone."
],
"scSilent_system": [
"有一段时间没有录到对方的声音了。如果对方正在说话，请检查会议软件的扬声器是否是系统默认输出。",
"しばらく相手の声が録音されていません。相手が話している場合は、会議アプリのスピーカーがシステムの既定の出力か確認してください。",
"The other side has not been heard for a while. If they are speaking, check that your meeting app uses the system's default output."
]
};

const IDX = { zh: 0, ja: 1, en: 2 } as const;

/** tx("qaEach", { v: "¥0.1" }) — falls back to the key when missing. */
export function useTx() {
  const lang = useLang();
  return (key: string, vars?: Record<string, string | number>) => {
    let s = STR[key]?.[IDX[lang]] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
    return s;
  };
}

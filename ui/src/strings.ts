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

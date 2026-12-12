// Web UI for mra-server. No build step, no dependencies.
'use strict';

const I18N = {
  zh: {
    app: '会议录音 AI 助手', login: '登录', password: '密码', logout: '退出', settings: '设置',
    newMeeting: '新会议', search: '搜索会议内容…', record: '录音', upload: '上传录音文件', start: '开始', stop: '停止',
    title: '会议标题', speakers: '说话人数', auto: '自动', allowCloud: '允许用我的 AI Key 纠错和生成纪要',
    captureTab: '同时录制会议标签页 / 屏幕的声音（线上会议）', uploading: '上传中', processing: '处理中',
    stage_queued: '排队中', 'stage_asr:mic': '转写中', 'stage_asr:system': '转写中（对方）', 'stage_diarize:mic': '区分说话人',
    'stage_diarize:system': '区分说话人（对方）', stage_refine: 'AI 纠错', stage_summarize_map: '生成纪要', stage_summarize_reduce: '合并纪要',
    status_transcribing: '转写中', status_refining: 'AI 纠错中', status_summarizing: '生成纪要中', status_queued: '等待网络',
    status_done: '完成', status_failed: '失败', status_recording: '录音中',
    minutes: '纪要', transcript: '转写', analysis: '分析', summary: '摘要', decisions: '决策', actions: '待办', risks: '风险',
    questions: '待确认问题', owner: '负责人', due: '截止', exportMd: 'Markdown', exportDocx: 'Word', exportTxt: '纯文本',
    regenerate: '重新生成纪要', undoAi: '撤销全部 AI 修改', del: '删除', confirmDel: '删除这场会议及其全部内容？此操作不可恢复。',
    rename: '修改说话人名称', talkTime: '发言时长', keywords: '关键词', chapters: '章节', male: '男声', female: '女声',
    localSource: '本地规则分析（未使用 AI）', cloudSource: 'AI 生成', noKey: '还没有配置 AI Key：当前是本地规则分析。到“设置”里填入 Key 后点“重新生成纪要”。',
    llm: '大模型（BYOK）', provider: '服务商', baseUrl: 'Base URL', refineModel: '纠错模型', summaryModel: '纪要模型', apiKey: 'API Key',
    test: '测试连接', save: '保存', cancel: '取消', cloudAsr: '云端语音识别（MRA_ASR=cloud 时使用）', asrModel: '模型', language: '语言（留空自动）',
    saved: '已保存', empty: '还没有会议。点左上角“新会议”开始。', micDenied: '无法使用麦克风：请允许浏览器访问麦克风（需要 HTTPS）。',
    tabNoAudio: '没有拿到标签页声音：分享时请勾选“分享标签页音频”。', leaveWarn: '正在录音，离开会丢失录音。',
    tooLong: '录音超过服务器上限', mode: '模式', usage: '用量', lines: '句', edited: '已被修改，原文：',
    secureCtx: '浏览器只在 HTTPS 下允许录音。请用 https:// 访问（见部署文档），或先用“上传录音文件”。',
  },
  ja: {
    app: '会議録音 AI アシスタント', login: 'ログイン', password: 'パスワード', logout: 'ログアウト', settings: '設定',
    newMeeting: '新しい会議', search: '会議を検索…', record: '録音', upload: '録音ファイルをアップロード', start: '開始', stop: '停止',
    title: '会議名', speakers: '話者数', auto: '自動', allowCloud: '自分の AI キーで校正と議事録作成を行う',
    captureTab: '会議タブ / 画面の音声も録音する（オンライン会議）', uploading: 'アップロード中', processing: '処理中',
    stage_queued: '待機中', 'stage_asr:mic': '文字起こし中', 'stage_asr:system': '文字起こし中（相手）', 'stage_diarize:mic': '話者分離',
    'stage_diarize:system': '話者分離（相手）', stage_refine: 'AI 校正', stage_summarize_map: '議事録作成', stage_summarize_reduce: '統合',
    status_transcribing: '文字起こし中', status_refining: 'AI 校正中', status_summarizing: '議事録作成中', status_queued: 'ネットワーク待ち',
    status_done: '完了', status_failed: '失敗', status_recording: '録音中',
    minutes: '議事録', transcript: '文字起こし', analysis: '分析', summary: '要約', decisions: '決定事項', actions: 'ToDo', risks: 'リスク',
    questions: '未決事項', owner: '担当', due: '期限', exportMd: 'Markdown', exportDocx: 'Word', exportTxt: 'テキスト',
    regenerate: '議事録を再生成', undoAi: 'AI の修正をすべて取り消す', del: '削除', confirmDel: 'この会議を完全に削除しますか？元に戻せません。',
    rename: '話者名を変更', talkTime: '発言時間', keywords: 'キーワード', chapters: 'チャプター', male: '男性', female: '女性',
    localSource: 'ローカルのルール分析（AI 未使用）', cloudSource: 'AI 生成', noKey: 'AI キーが未設定のためルール分析です。設定でキーを入れて「議事録を再生成」を押してください。',
    llm: 'LLM（BYOK）', provider: 'プロバイダー', baseUrl: 'Base URL', refineModel: '校正モデル', summaryModel: '議事録モデル', apiKey: 'API キー',
    test: '接続テスト', save: '保存', cancel: 'キャンセル', cloudAsr: 'クラウド音声認識（MRA_ASR=cloud のとき）', asrModel: 'モデル', language: '言語（空欄で自動）',
    saved: '保存しました', empty: '会議はまだありません。「新しい会議」から始めましょう。', micDenied: 'マイクを使えません。ブラウザでマイクを許可してください（HTTPS が必要）。',
    tabNoAudio: 'タブの音声を取得できませんでした。共有時に「タブの音声を共有」をオンにしてください。', leaveWarn: '録音中です。離れると録音が失われます。',
    tooLong: '録音がサーバーの上限を超えています', mode: 'モード', usage: '使用量', lines: '行', edited: '修正済み。元の文：',
    secureCtx: '録音は HTTPS でのみ使えます。https:// でアクセスするか、ファイルをアップロードしてください。',
  },
  en: {
    app: 'AI Meeting Recorder', login: 'Log in', password: 'Password', logout: 'Log out', settings: 'Settings',
    newMeeting: 'New meeting', search: 'Search meetings…', record: 'Record', upload: 'Upload a recording', start: 'Start', stop: 'Stop',
    title: 'Title', speakers: 'Speakers', auto: 'Auto', allowCloud: 'Use my AI key to correct and summarize',
    captureTab: 'Also record a meeting tab / screen audio (online meetings)', uploading: 'Uploading', processing: 'Processing',
    stage_queued: 'Queued', 'stage_asr:mic': 'Transcribing', 'stage_asr:system': 'Transcribing (remote)', 'stage_diarize:mic': 'Finding speakers',
    'stage_diarize:system': 'Finding speakers (remote)', stage_refine: 'AI correction', stage_summarize_map: 'Writing minutes', stage_summarize_reduce: 'Merging',
    status_transcribing: 'Transcribing', status_refining: 'Correcting', status_summarizing: 'Summarizing', status_queued: 'Waiting for network',
    status_done: 'Done', status_failed: 'Failed', status_recording: 'Recording',
    minutes: 'Minutes', transcript: 'Transcript', analysis: 'Analysis', summary: 'Summary', decisions: 'Decisions', actions: 'Action items', risks: 'Risks',
    questions: 'Open questions', owner: 'Owner', due: 'Due', exportMd: 'Markdown', exportDocx: 'Word', exportTxt: 'Text',
    regenerate: 'Regenerate minutes', undoAi: 'Undo all AI edits', del: 'Delete', confirmDel: 'Delete this meeting and everything in it? This cannot be undone.',
    rename: 'Rename speaker', talkTime: 'Talk time', keywords: 'Keywords', chapters: 'Chapters', male: 'male', female: 'female',
    localSource: 'Local rule-based analysis (no AI)', cloudSource: 'AI generated', noKey: 'No AI key yet, so this is rule-based. Add a key in Settings, then Regenerate.',
    llm: 'LLM (bring your own key)', provider: 'Provider', baseUrl: 'Base URL', refineModel: 'Correction model', summaryModel: 'Minutes model', apiKey: 'API key',
    test: 'Test', save: 'Save', cancel: 'Cancel', cloudAsr: 'Cloud speech recognition (used when MRA_ASR=cloud)', asrModel: 'Model', language: 'Language (empty = auto)',
    saved: 'Saved', empty: 'No meetings yet. Click “New meeting”.', micDenied: 'Cannot use the microphone. Allow it in the browser (HTTPS required).',
    tabNoAudio: 'No tab audio: tick “Share tab audio” when sharing.', leaveWarn: 'Recording in progress; leaving loses it.',
    tooLong: 'Recording exceeds the server limit', mode: 'Mode', usage: 'Usage', lines: 'lines', edited: 'Edited. Original:',
    secureCtx: 'Browsers only allow recording over HTTPS. Open the https:// address (see the deploy guide) or upload a file.',
  },
};

let T = I18N.zh;
const S = { me: null, meetings: [], current: null, detail: null, tab: 'minutes', rec: null, pollTimer: null, query: '', hits: null };

const $ = (sel, el = document) => el.querySelector(sel);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmtTs = (ms) => { const s = Math.floor(ms / 1000); const p = (n) => String(n).padStart(2, '0'); return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}`; };
const fmtDur = (ms) => { const m = Math.round(ms / 60000); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`; };
const fmtDate = (ms) => new Date(ms).toLocaleString();
const lineId = (n) => 'L' + String(n).padStart(4, '0');

function toast(msg, ms = 2500) {
  const d = document.createElement('div'); d.className = 'toast'; d.textContent = msg; document.body.appendChild(d);
  setTimeout(() => d.remove(), ms);
}

async function api(path, opts = {}) {
  const r = await fetch(path, { credentials: 'same-origin', ...opts,
    headers: opts.body && !(opts.body instanceof FormData) ? { 'content-type': 'application/json', ...(opts.headers || {}) } : opts.headers });
  if (r.status === 401 && path !== '/api/login') { S.me.logged_in = false; render(); throw new Error('login required'); }
  const ct = r.headers.get('content-type') || '';
  const data = ct.includes('json') ? await r.json() : await r.text();
  if (!r.ok) throw new Error((data && data.error) || r.statusText);
  return data;
}

// ---------------- boot ----------------
async function boot() {
  S.me = await api('/api/me');
  T = I18N[S.me.ui_lang] || I18N.zh;
  document.documentElement.lang = S.me.ui_lang;
  document.title = T.app;
  const h = location.hash.slice(1);
  if (h.startsWith('m/')) S.current = h.slice(2);
  render();
  if (S.me.logged_in) { await loadList(); if (S.current) await openMeeting(S.current); }
}

function render() {
  const app = $('#app');
  if (!S.me.logged_in) {
    app.innerHTML = `<div class="card login"><h3>${esc(T.app)}</h3>
      <form id="lf"><label class="muted small">${esc(T.password)}</label><input type="password" id="pw" autofocus>
      <div class="row" style="margin-top:12px"><button class="primary">${esc(T.login)}</button><span id="le" class="error small"></span></div></form></div>`;
    $('#lf').onsubmit = async (e) => {
      e.preventDefault();
      try { await api('/api/login', { method: 'POST', body: JSON.stringify({ password: $('#pw').value }) }); S.me.logged_in = true; render(); loadList(); }
      catch (err) { $('#le').textContent = err.message; }
    };
    return;
  }
  app.innerHTML = `<header><h1>${esc(T.app)}</h1>
      <span class="badge" title="${esc(T.mode)}">${esc(S.me.profile)} · ASR ${esc(S.me.asr)}</span><span class="spacer"></span>
      <button id="bset">${esc(T.settings)}</button>${S.me.auth_required ? `<button id="bout">${esc(T.logout)}</button>` : ''}</header>
    <div class="layout ${S.current ? 'detail-open' : ''}"><aside>
      <button class="primary" id="bnew" style="width:100%;margin-bottom:10px">＋ ${esc(T.newMeeting)}</button>
      <input type="search" id="q" placeholder="${esc(T.search)}" value="${esc(S.query)}">
      <div id="list" style="margin-top:10px"></div></aside><main id="main"></main></div>`;
  $('#bset').onclick = openSettings;
  if ($('#bout')) $('#bout').onclick = async () => { await api('/api/logout', { method: 'POST' }); S.me.logged_in = false; render(); };
  $('#bnew').onclick = () => { S.current = null; S.detail = null; location.hash = ''; renderMain(); renderList(); };
  let qt; $('#q').oninput = (e) => { clearTimeout(qt); qt = setTimeout(async () => {
    S.query = e.target.value.trim(); S.hits = S.query ? await api('/api/search?q=' + encodeURIComponent(S.query)) : null; renderList(); }, 250); };
  renderList(); renderMain();
}

async function loadList() { S.meetings = await api('/api/meetings'); renderList(); schedulePoll(); }

function statusText(m, p) {
  if (p && p.stage) return (T['stage_' + p.stage] || p.stage) + (p.total > 1 ? ` ${Math.round(100 * p.done / p.total)}%` : '');
  return T['status_' + m.status] || m.status;
}

function renderList() {
  const el = $('#list'); if (!el) return;
  let items = S.meetings;
  if (S.hits) items = items.filter((x) => S.hits.includes(x.meeting.id));
  if (!items.length) { el.innerHTML = `<p class="muted small">${esc(S.hits ? '—' : T.empty)}</p>`; return; }
  el.innerHTML = items.map(({ meeting: m, progress: p }) => `<div class="list-item ${m.id === S.current ? 'active' : ''}" data-id="${esc(m.id)}">
      <div class="title">${esc(m.title)}</div>
      <div class="muted small">${esc(fmtDate(m.started_at))}${m.duration_ms ? ' · ' + esc(fmtDur(m.duration_ms)) : ''} · ${esc(statusText(m, p))}</div></div>`).join('');
  el.querySelectorAll('.list-item').forEach((d) => d.onclick = () => openMeeting(d.dataset.id));
}

function busy(m, p) { return !!p || ['transcribing', 'refining', 'summarizing'].includes(m.status); }

function schedulePoll() {
  clearTimeout(S.pollTimer);
  const anyBusy = S.meetings.some((x) => busy(x.meeting, x.progress));
  if (!anyBusy) return;
  S.pollTimer = setTimeout(async () => {
    try {
      S.meetings = await api('/api/meetings'); renderList();
      if (S.current) { const d = await api('/api/meetings/' + S.current); const was = S.detail && busy(S.detail.meeting, S.detail.progress);
        S.detail = d; if (was || busy(d.meeting, d.progress)) renderMain(); }
    } catch (e) { /* keep polling */ }
    schedulePoll();
  }, 2000);
}

async function openMeeting(id) {
  S.current = id; location.hash = 'm/' + id;
  try { S.detail = await api('/api/meetings/' + id); } catch (e) { S.detail = null; S.current = null; location.hash = ''; }
  document.querySelector('.layout')?.classList.toggle('detail-open', !!S.current);
  renderList(); renderMain(); schedulePoll();
}

// ---------------- new meeting: record / upload ----------------
function renderNew(main) {
  const secure = window.isSecureContext;
  main.innerHTML = `<div class="card"><h3>${esc(T.newMeeting)}</h3>
      <label class="muted small">${esc(T.title)}</label><input type="text" id="ntitle" placeholder="${esc(new Date().toLocaleString())}">
      <div class="row" style="margin-top:10px">
        <label class="small">${esc(T.speakers)} <select id="nspk" style="width:auto">${['0', '1', '2', '3', '4', '5', '6', '8', '10'].map((v) => `<option value="${v}">${v === '0' ? esc(T.auto) : v}</option>`).join('')}</select></label>
        <label class="small"><input type="checkbox" id="ncloud" checked> ${esc(T.allowCloud)}</label>
      </div></div>
    <div class="card"><h3>🎙 ${esc(T.record)}</h3>
      ${secure ? '' : `<p class="notice">${esc(T.secureCtx)}</p>`}
      <label class="small"><input type="checkbox" id="ntab" ${secure && navigator.mediaDevices?.getDisplayMedia ? '' : 'disabled'}> ${esc(T.captureTab)}</label>
      <div class="row" style="margin-top:14px;gap:18px">
        <button class="rec-btn" id="brec" ${secure ? '' : 'disabled'}>${esc(T.start)}</button>
        <div><div class="timer" id="rtime">00:00:00</div><div class="meter"><div id="rlvl"></div></div></div>
      </div><p id="rerr" class="error small"></p></div>
    <div class="card"><h3>📁 ${esc(T.upload)}</h3>
      <input type="file" id="nfile" accept="audio/*,video/*,.m4a,.mp3,.wav,.webm,.ogg,.aac,.flac,.mp4">
      <p class="muted small">≤ ${S.me.max_upload_mb} MB · ≤ ${S.me.max_minutes} min</p></div>
    <div id="up" class="card" hidden><div class="small" id="uptext"></div><div class="progress"><div id="upbar" style="width:0"></div></div></div>`;
  $('#brec').onclick = () => (S.rec ? stopRecording() : startRecording());
  $('#nfile').onchange = (e) => { const f = e.target.files[0]; if (f) uploadMeeting({ file: f }); };
}

function pickMime() {
  for (const m of ['audio/webm;codecs=opus', 'audio/ogg;codecs=opus', 'audio/mp4', 'audio/webm']) if (window.MediaRecorder?.isTypeSupported(m)) return m;
  return '';
}

async function startRecording() {
  $('#rerr').textContent = '';
  let mic, tab;
  try { mic = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, channelCount: 1 } }); }
  catch (e) { $('#rerr').textContent = T.micDenied; return; }
  if ($('#ntab').checked) {
    try {
      const ds = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
      ds.getVideoTracks().forEach((t) => t.stop());
      if (ds.getAudioTracks().length) tab = new MediaStream(ds.getAudioTracks()); else $('#rerr').textContent = T.tabNoAudio;
    } catch (e) { $('#rerr').textContent = T.tabNoAudio; }
  }
  const mime = pickMime();
  const mk = (stream) => { const chunks = []; const r = new MediaRecorder(stream, mime ? { mimeType: mime, audioBitsPerSecond: 32000 } : {});
    r.ondataavailable = (e) => e.data.size && chunks.push(e.data); r.start(1000); return { r, chunks, stream }; };
  const ctx = new AudioContext(); const an = ctx.createAnalyser(); an.fftSize = 1024; ctx.createMediaStreamSource(mic).connect(an);
  const buf = new Float32Array(an.fftSize);
  S.rec = { mic: mk(mic), tab: tab ? mk(tab) : null, t0: Date.now(), ctx, mime };
  try { S.rec.lock = await navigator.wakeLock?.request('screen'); } catch (e) { /* optional */ }
  window.onbeforeunload = () => T.leaveWarn;
  const btn = $('#brec'); btn.textContent = T.stop; btn.classList.add('stop');
  const tick = () => {
    if (!S.rec) return;
    an.getFloatTimeDomainData(buf); let p = 0; for (const v of buf) p = Math.max(p, Math.abs(v));
    const el = $('#rlvl'); if (el) el.style.width = Math.min(100, p * 140) + '%';
    const t = $('#rtime'); const ms = Date.now() - S.rec.t0; if (t) t.textContent = fmtTs(ms);
    if (ms > S.me.max_minutes * 60000) { toast(T.tooLong); stopRecording(); return; }
    requestAnimationFrame(tick);
  };
  tick();
}

async function stopRecording() {
  const rec = S.rec; if (!rec) return; S.rec = null;
  const stop = (x) => new Promise((res) => { if (!x) return res(null); x.r.onstop = () => res(new Blob(x.chunks, { type: x.r.mimeType || rec.mime })); x.r.stop(); x.stream.getTracks().forEach((t) => t.stop()); });
  const [micBlob, tabBlob] = await Promise.all([stop(rec.mic), stop(rec.tab)]);
  rec.ctx.close(); rec.lock?.release?.(); window.onbeforeunload = null;
  const ext = (rec.mime || '').includes('mp4') ? 'm4a' : (rec.mime || '').includes('ogg') ? 'ogg' : 'webm';
  await uploadMeeting({ mic: micBlob, system: tabBlob, ext });
}

function uploadMeeting({ file, mic, system, ext }) {
  const fd = new FormData();
  fd.append('title', $('#ntitle').value);
  fd.append('num_speakers', $('#nspk').value);
  fd.append('cloud_policy', $('#ncloud').checked ? 'allow_cloud' : 'local_only');
  if (file) fd.append('file', file, file.name);
  if (mic) fd.append('mic', mic, 'mic.' + ext);
  if (system) fd.append('system', system, 'system.' + ext);
  $('#up').hidden = false;
  return new Promise((resolve) => {
    const x = new XMLHttpRequest(); x.open('POST', '/api/meetings');
    x.upload.onprogress = (e) => { if (e.lengthComputable) { const p = Math.round(100 * e.loaded / e.total); $('#upbar').style.width = p + '%'; $('#uptext').textContent = `${T.uploading} ${p}%`; } };
    x.onload = async () => {
      let d = {}; try { d = JSON.parse(x.responseText); } catch (e) { /* ignore */ }
      if (x.status === 200 && d.id) { await loadList(); await openMeeting(d.id); }
      else { $('#uptext').innerHTML = `<span class="error">${esc(d.error || x.statusText || 'upload failed')}</span>`; }
      resolve();
    };
    x.onerror = () => { $('#uptext').innerHTML = `<span class="error">network error</span>`; resolve(); };
    x.send(fd);
  });
}

// ---------------- meeting detail ----------------
function renderMain() {
  const main = $('#main'); if (!main) return;
  if (!S.current || !S.detail) { if (!S.rec) renderNew(main); return; }
  const d = S.detail, m = d.meeting, p = d.progress;
  const isBusy = busy(m, p);
  const pct = p && p.total ? Math.round(100 * p.done / p.total) : 0;
  main.innerHTML = `<div class="row"><a id="back" class="small">‹ ${esc(T.newMeeting)}</a></div>
    <div class="row" style="margin-top:6px"><h2 id="mtitle" style="margin:0;cursor:text" title="✎">${esc(m.title)}</h2></div>
    <div class="muted small">${esc(fmtDate(m.started_at))} · ${esc(fmtDur(m.duration_ms))} · ${d.segments.length} ${esc(T.lines)}${d.language ? ' · ' + esc(d.language) : ''} · ${esc(statusText(m, p))}
      ${d.usage.tokens_in ? ` · ${esc(T.usage)} ${d.usage.tokens_in + d.usage.tokens_out} tokens${d.usage.cost_usd ? ' ≈ $' + d.usage.cost_usd.toFixed(3) : ''}` : ''}</div>
    ${isBusy ? `<div class="progress"><div style="width:${pct}%"></div></div>` : ''}
    ${d.error ? `<p class="error small">${esc(d.error)}</p>` : ''}
    <div class="row" style="margin-top:10px">
      <a class="small" href="/api/meetings/${esc(m.id)}/export/docx">⬇ ${esc(T.exportDocx)}</a>
      <a class="small" href="/api/meetings/${esc(m.id)}/export/md">⬇ ${esc(T.exportMd)}</a>
      <a class="small" href="/api/meetings/${esc(m.id)}/export/txt">⬇ ${esc(T.exportTxt)}</a><span class="spacer"></span>
      <button id="bregen" ${isBusy ? 'disabled' : ''}>${esc(T.regenerate)}</button>
      ${d.corrections.some((c) => c.source === 'llm' && c.status === 'applied') ? `<button id="bundo">${esc(T.undoAi)}</button>` : ''}
      <button id="bdel" class="danger" ${isBusy ? 'disabled' : ''}>${esc(T.del)}</button></div>
    <div class="tabs">${['minutes', 'transcript', 'analysis'].map((t) => `<button data-t="${t}" class="${S.tab === t ? 'active' : ''}">${esc(T[t])}</button>`).join('')}</div>
    <div id="tabbody"></div>`;
  $('#back').onclick = () => { S.current = null; S.detail = null; location.hash = ''; document.querySelector('.layout')?.classList.remove('detail-open'); renderMain(); renderList(); };
  main.querySelectorAll('.tabs button').forEach((b) => b.onclick = () => { S.tab = b.dataset.t; renderMain(); });
  $('#mtitle').onclick = async () => { const t = prompt(T.title, m.title); if (t && t.trim()) { await api('/api/meetings/' + m.id, { method: 'PATCH', body: JSON.stringify({ title: t }) }); await refresh(); } };
  $('#bregen').onclick = async () => { try { await api(`/api/meetings/${m.id}/reprocess`, { method: 'POST' }); await refresh(); schedulePoll(); } catch (e) { toast(e.message); } };
  if ($('#bundo')) $('#bundo').onclick = async () => { await api(`/api/meetings/${m.id}/undo-ai`, { method: 'POST' }); await refresh(); };
  $('#bdel').onclick = async () => { if (!confirm(T.confirmDel)) return; try { await api('/api/meetings/' + m.id, { method: 'DELETE' }); S.current = null; S.detail = null; location.hash = ''; await loadList(); renderMain(); } catch (e) { toast(e.message); } };
  const body = $('#tabbody');
  if (S.tab === 'minutes') renderMinutes(body, d); else if (S.tab === 'transcript') renderTranscript(body, d); else renderAnalysis(body, d);
}

async function refresh() { S.detail = await api('/api/meetings/' + S.current); S.meetings = await api('/api/meetings'); renderList(); renderMain(); }

function evLinks(ev) { return (ev || []).map((n) => `<a class="ev" data-line="${n}">${lineId(n)}</a>`).join(''); }

function renderMinutes(body, d) {
  const s = d.summary && d.summary.minutes;
  if (!s) { body.innerHTML = `<p class="muted">${esc(T.processing)}…</p>`; return; }
  const local = s.source !== 'cloud';
  const sec = (title, items, fn) => items && items.length ? `<div class="card"><h3>${esc(title)}</h3><ul class="items">${items.map(fn).join('')}</ul></div>` : '';
  body.innerHTML = `${local && !d.llm_configured ? `<p class="notice">${esc(T.noKey)}</p>` : ''}
    <p class="muted small">${esc(local ? T.localSource : `${T.cloudSource} · ${d.summary.model}`)}</p>
    <div class="card"><h3>${esc(T.summary)}</h3><div>${esc(s.summary)}</div></div>
    ${sec(T.actions, s.action_items, (a) => `<li>${esc(a.task)} <span class="muted small">· ${esc(T.owner)}: ${esc(a.owner || '—')}${a.due ? ' · ' + esc(T.due) + ': ' + esc(a.due) : ''}</span>${evLinks(a.evidence)}</li>`)}
    ${sec(T.decisions, s.decisions, (x) => `<li>${esc(x.text)}${evLinks(x.evidence)}</li>`)}
    ${sec(T.risks, s.risks, (x) => `<li>${esc(x.text)}${evLinks(x.evidence)}</li>`)}
    ${sec(T.questions, s.open_questions, (x) => `<li>${esc(x.text)}${evLinks(x.evidence)}</li>`)}`;
  body.querySelectorAll('a.ev').forEach((a) => a.onclick = () => jumpTo(+a.dataset.line));
}

function jumpTo(line) {
  S.tab = 'transcript'; renderMain();
  const el = document.getElementById(lineId(line));
  if (el) { el.scrollIntoView({ block: 'center' }); el.classList.add('flash'); setTimeout(() => el.classList.remove('flash'), 2000); }
}

function speakerOf(d, seg) {
  const sp = d.speakers.find((x) => x.name === seg.speaker_id);
  const fallback = seg.track_kind === 'system' ? ({ zh: '对方', ja: '相手', en: 'Them' }[S.me.ui_lang]) : ({ zh: '我', ja: '自分', en: 'Me' }[S.me.ui_lang]);
  return { name: seg.speaker_id || fallback, gender: sp ? sp.gender : '' };
}

function renderTranscript(body, d) {
  if (!d.segments.length) { body.innerHTML = `<p class="muted">${esc(T.processing)}…</p>`; return; }
  body.innerHTML = `<div class="card">${d.segments.map((s) => {
    const sp = speakerOf(d, s); const g = sp.gender ? ` title="${esc(T[sp.gender])}"` : '';
    const edited = s.text_final !== s.text_raw;
    return `<div class="seg" id="${lineId(s.line_no)}"><div class="ts">${fmtTs(s.start_ms)}</div>
      <div class="spk ${esc(sp.gender)}" data-name="${esc(sp.name)}"${g}>${sp.gender === 'male' ? '♂ ' : sp.gender === 'female' ? '♀ ' : ''}${esc(sp.name)}</div>
      <div${edited ? ` class="edited" title="${esc(T.edited)} ${esc(s.text_raw)}"` : ''}>${esc(s.text_final)}</div></div>`;
  }).join('')}</div>`;
  body.querySelectorAll('.spk').forEach((el) => el.onclick = async () => {
    const old = el.dataset.name; if (!d.speakers.some((x) => x.name === old)) return;
    const nn = prompt(T.rename, old); if (!nn || !nn.trim() || nn === old) return;
    try { await api(`/api/meetings/${d.meeting.id}/speakers`, { method: 'PUT', body: JSON.stringify({ old, new: nn }) }); await refresh(); } catch (e) { toast(e.message); }
  });
  if (location.hash.includes('#L')) { /* noop */ }
}

function renderAnalysis(body, d) {
  const a = d.analysis; if (!a) { body.innerHTML = `<p class="muted">${esc(T.processing)}…</p>`; return; }
  const max = Math.max(1, ...a.talk_time.map((x) => x.ms));
  const gender = (name) => { const s = d.speakers.find((x) => x.name === name); return s && s.gender ? ` <span class="muted small">${esc(T[s.gender])}</span>` : ''; };
  body.innerHTML = `<div class="card"><h3>${esc(T.talkTime)}</h3>${a.talk_time.map((t) => `<div class="row small" style="margin:6px 0">
      <div style="width:120px">${esc(t.speaker)}${gender(t.speaker)}</div><div style="flex:1"><div class="bar" style="width:${100 * t.ms / max}%"></div></div>
      <div style="width:110px;text-align:right">${esc(fmtTs(t.ms))} · ${Math.round(100 * t.share)}%</div></div>`).join('')}</div>
    <div class="card"><h3>${esc(T.keywords)}</h3><div class="row">${a.keywords.map((k) => `<span class="badge">${esc(k.text)} · ${k.count}</span>`).join('')}</div></div>
    <div class="card"><h3>${esc(T.chapters)}</h3><ul class="items">${a.chapters.map((c) => `<li><a class="ev" data-line="${c.start_line}">${fmtTs(c.start_ms)}</a> ${esc(c.title)}</li>`).join('')}</ul></div>`;
  body.querySelectorAll('a.ev').forEach((el) => el.onclick = () => jumpTo(+el.dataset.line));
}

// ---------------- settings ----------------
async function openSettings() {
  const s = await api('/api/settings');
  const bg = document.createElement('div'); bg.className = 'modal-bg';
  bg.innerHTML = `<div class="modal"><h3>${esc(T.settings)}</h3>
    <h4>${esc(T.llm)}</h4>
    <label>${esc(T.provider)}</label><select id="sp"><option value="">—</option>${s.presets.map((p) => `<option value="${esc(p.id)}" ${p.id === s.llm.provider_id ? 'selected' : ''}>${esc(p.name)}</option>`).join('')}</select>
    <label>${esc(T.baseUrl)}</label><input type="text" id="sb" value="${esc(s.llm.base_url)}">
    <label>${esc(T.refineModel)}</label><input type="text" id="sr" value="${esc(s.llm.refine_model)}">
    <label>${esc(T.summaryModel)}</label><input type="text" id="ss" value="${esc(s.llm.summary_model)}">
    <label>${esc(T.apiKey)}</label><input type="password" id="sk" value="${esc(s.llm.api_key)}" autocomplete="off">
    <div class="row" style="margin-top:8px"><button id="stest">${esc(T.test)}</button><span id="sres" class="small"></span></div>
    <h4 style="margin-top:20px">${esc(T.cloudAsr)}</h4>
    <label>${esc(T.baseUrl)}</label><input type="text" id="ab" value="${esc(s.cloud_asr.base_url)}" placeholder="https://api.openai.com/v1">
    <label>${esc(T.asrModel)}</label><input type="text" id="am" value="${esc(s.cloud_asr.model)}" placeholder="whisper-1">
    <label>${esc(T.language)}</label><input type="text" id="al" value="${esc(s.cloud_asr.language)}" placeholder="zh / ja / en">
    <label>${esc(T.apiKey)}</label><input type="password" id="ak" value="${esc(s.cloud_asr.api_key)}" autocomplete="off">
    <div class="row" style="margin-top:18px"><span class="spacer"></span><button id="scancel">${esc(T.cancel)}</button><button class="primary" id="ssave">${esc(T.save)}</button></div></div>`;
  document.body.appendChild(bg);
  const close = () => bg.remove();
  bg.onclick = (e) => { if (e.target === bg) close(); };
  $('#scancel', bg).onclick = close;
  $('#sp', bg).onchange = (e) => { const p = s.presets.find((x) => x.id === e.target.value); if (p) { $('#sb', bg).value = p.base_url; $('#sr', bg).value = p.refine_model; $('#ss', bg).value = p.summary_model; } };
  const save = () => api('/api/settings', { method: 'PUT', body: JSON.stringify({
    llm: { provider_id: $('#sp', bg).value, base_url: $('#sb', bg).value.trim(), refine_model: $('#sr', bg).value.trim(), summary_model: $('#ss', bg).value.trim(), api_key: $('#sk', bg).value },
    cloud_asr: { base_url: $('#ab', bg).value.trim(), model: $('#am', bg).value.trim(), language: $('#al', bg).value.trim(), api_key: $('#ak', bg).value } }) });
  $('#stest', bg).onclick = async () => { $('#sres', bg).textContent = '…'; try { await save(); const r = await api('/api/settings/test-llm', { method: 'POST' });
    $('#sres', bg).innerHTML = `<span class="${r.ok ? '' : 'error'}">${esc(r.message)}</span>`; } catch (e) { $('#sres', bg).innerHTML = `<span class="error">${esc(e.message)}</span>`; } };
  $('#ssave', bg).onclick = async () => { try { await save(); toast(T.saved); close(); if (S.current) refresh(); } catch (e) { toast(e.message); } };
}

window.addEventListener('hashchange', () => { const h = location.hash.slice(1); if (h.startsWith('m/') && h.slice(2) !== S.current) openMeeting(h.slice(2)); });
boot().catch((e) => { document.body.textContent = 'Error: ' + e.message; });

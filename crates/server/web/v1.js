// V1 features on the web (PRD 5.15): known voices, merging speakers, PDF,
// sending minutes, glossary learning, audio cleanup, redaction.
// Loaded before app.js, whose helpers (api, modal, T, ...) are used at call time.
'use strict';

const V1 = (() => {
  const STR = {
    // speakers
    speakerTitle: ['说话人', '話者', 'Speaker'], spkName: ['姓名（全场生效）', '名前（会議全体）', 'Name (whole meeting)'],
    voicesTitle: ['跨会议认人', '会議をまたいだ話者の認識', 'Recognise people across meetings'],
    voicesIntro: ['在逐字稿里点说话人，选“记住这个人”后，以后的会议会自动显示姓名。声纹加密存放在这台服务器，不发给第三方、不导出。以前的会议重新转写后也能识别。',
      '文字起こしの話者をクリックして「この人を覚える」を選ぶと、以降の会議で名前が自動表示されます。声紋は暗号化してこのサーバーに保存し、外部への送信や書き出しはしません。過去の会議は再文字起こしで認識されます。',
      'Click a speaker in a transcript and choose “Remember this person”: later meetings then show the name by themselves. Voiceprints are stored encrypted on this server, never sent to others or exported. Earlier meetings are matched when transcribed again.'],
    voicesOn: ['自动识别已记住的人', '覚えた人を自動で認識する', 'Recognise remembered people automatically'], voicesNone: ['还没有记住任何人', 'まだ誰も覚えていません', 'Nobody remembered yet'],
    voicesDelAll: ['删除全部声纹', 'すべての声紋を削除', 'Delete all voiceprints'],
    voicesDelConfirm: ['删除后无法恢复，以后的会议不再识别。已显示的姓名不变。确定删除？', '削除すると元に戻せず、以降の会議で認識されません。表示済みの名前は残ります。削除しますか？', 'This cannot be undone and later meetings will not recognise them. Names already shown stay. Delete?'],
    voicesNeedModels: ['服务器没有说话人模型，或说话人分离已关闭（MRA_DIARIZATION）', 'サーバーに話者モデルがないか、話者分離がオフです（MRA_DIARIZATION）', 'The server has no speaker models, or diarization is off (MRA_DIARIZATION)'],
    voiceRemember: ['记住这个人', 'この人を覚える', 'Remember this person'], voiceConsent: ['已取得本人同意', '本人の同意を得ました', 'This person has agreed'],
    voiceConsentNote: ['声纹属于生物特征信息。请先告诉对方：声纹只加密保存在这台服务器，用于以后的会议自动显示姓名，可随时删除。', '声紋は生体情報です。このサーバーに暗号化して保存し、以降の会議で名前を表示するために使うこと、いつでも削除できることを本人に伝えてください。', 'A voiceprint is biometric data. Tell the person that it is stored encrypted on this server only, is used to show their name in later meetings, and can be deleted at any time.'],
    voiceSaved: ['已记住 {n}，以后的会议会自动识别', '{n} さんを覚えました。以降の会議で自動認識します', '{n} is remembered and will be recognised in later meetings'],
    voiceNoAudio: ['这位说话人的录音已删除，无法记住', 'この話者の録音は削除済みのため覚えられません', 'The audio of this speaker is gone, so the voice cannot be remembered'],
    voiceTooShort: ['这位说话人说话太少（至少需要约 4 秒）', 'この話者の発言が短すぎます（約 4 秒以上必要）', 'Too little speech from this person (about 4 seconds needed)'],
    voiceAuto: ['自动识别', '自動認識', 'Recognised'], voiceAutoTip: ['由声纹自动识别，可能有误。改名即可纠正。', '声紋による自動認識です。違う場合は名前を変更してください。', 'Recognised by voice and may be wrong. Rename to correct it.'],
    mergeInto: ['合并到…', '統合先…', 'Merge into…'], mergeHint: ['同一个人被分成两个时使用', '1 人が 2 人に分かれたときに使います', 'For one person split in two'],
    mergeConfirm: ['把“{a}”的全部发言归到“{b}”，不能拆回。确定合并？', '「{a}」の発言をすべて「{b}」にまとめます。元に戻せません。統合しますか？', 'All lines of “{a}” move to “{b}”. This cannot be split again. Merge?'],
    // glossary learning
    learnAsk: ['把这个改动加入词库？以后自动替换。', 'この修正を用語集に追加しますか？以降は自動で置き換えます。', 'Add this correction to the glossary? It will be replaced automatically from now on.'],
    learnAdd: ['加入词库', '用語集に追加', 'Add to glossary'], learnDone: ['已加入词库：{a} → {b}', '用語集に追加しました：{a} → {b}', 'Added to the glossary: {a} → {b}'],
    learnToggle: ['手动改逐字稿后，提示加入词库', '文字起こしを手直ししたとき、用語集への追加を提案する', 'Offer to add manual transcript corrections to the glossary'],
    undo: ['撤销', '元に戻す', 'Undo'], dismiss: ['忽略', '無視', 'Dismiss'],
    // sending minutes
    pushBtn: ['发送纪要…', '議事録を送信…', 'Send minutes…'], pushTitle: ['发送纪要', '議事録を送信', 'Send minutes'], pushTo: ['发送到', '送信先', 'Send to'],
    pushNoTarget: ['还没有配置发送目标，请先到设置里添加。', '送信先がありません。先に設定で追加してください。', 'No target yet. Add one in Settings first.'], pushGoSet: ['去设置', '設定へ', 'Open settings'],
    pushLocal: ['这场会议设为“仅本地”，不能发送。要发送请先在会议页改为“允许上云”。', 'この会議は「ローカルのみ」のため送信できません。会議ページで「クラウド許可」に変更してください。', 'This meeting is local only and cannot be sent. Allow cloud for it on its page first.'],
    pushNoMinutes: ['这场会议还没有纪要', 'この会議にはまだ議事録がありません', 'This meeting has no minutes yet'],
    pushWarn: ['将发送下面的纪要文字，不含录音和逐字稿。发出后无法撤回。', '以下の議事録テキストを送信します。録音と文字起こしは含みません。送信後は取り消せません。', 'The minutes below will be sent, without audio or transcript. This cannot be taken back.'],
    pushParts: ['内容较长，将分 {n} 条发送', '長いため {n} 件に分けて送信します', 'Long text: sent as {n} messages'], pushSend: ['确认发送', '送信する', 'Send now'], pushSending: ['发送中…', '送信中…', 'Sending…'],
    pushOk: ['已发送', '送信しました', 'Sent'], pushFailed: ['发送失败', '送信に失敗しました', 'Sending failed'],
    pushChanged: ['预览后纪要有变化，已更新预览，请再确认一次', 'プレビュー後に議事録が変わりました。更新したので再度ご確認ください', 'The minutes changed after the preview. It is updated; please check again'],
    pushKeyLost: ['服务器密钥已更换，请到设置里重新填写这个发送目标', 'サーバーの鍵が変わりました。設定で送信先を入力し直してください', 'The server’s key changed. Enter this target again in Settings'],
    pushInterrupted: ['服务器重启，发送中断', 'サーバー再起動により中断', 'Interrupted by a server restart'],
    pushHistory: ['发送记录', '送信履歴', 'Sent before'], pushRetry: ['重新发送', '再送信', 'Send again'], pushAttempts: ['尝试 {n} 次', '{n} 回試行', '{n} attempt(s)'],
    pushIntro: ['使用你自己的群机器人或邮箱。地址、密钥和密码加密保存在这台服务器，保存后不再显示。每次发送前都会预览并确认。', 'ご自身のグループボットまたはメールを使います。アドレス、シークレット、パスワードは暗号化してこのサーバーに保存し、再表示しません。送信前に毎回プレビューで確認します。', 'Uses your own group bot or mailbox. Addresses, secrets and passwords are kept encrypted on this server and not shown again. Every message is previewed and confirmed before sending.'],
    ch_feishu: ['飞书群机器人', 'Feishu / Lark ボット', 'Feishu / Lark bot'], ch_dingtalk: ['钉钉群机器人', 'DingTalk ボット', 'DingTalk bot'], ch_slack: ['Slack', 'Slack', 'Slack'], ch_email: ['邮箱', 'メール', 'E-mail'],
    pushName: ['备注名（如：产品组群）', '名前（例：製品チーム）', 'Name (e.g. product team)'], pushUrl: ['Webhook 地址', 'Webhook URL', 'Webhook address'], pushSecret: ['签名密钥（可选）', '署名シークレット（任意）', 'Signing secret (optional)'],
    pushKeep: ['已保存，留空表示不改', '保存済み。空欄なら変更しません', 'Saved; leave empty to keep'], remove: ['移除', '削除', 'Remove'],
    mailHost: ['SMTP 服务器', 'SMTP サーバー', 'SMTP server'], mailPort: ['端口', 'ポート', 'Port'], mailUser: ['用户名', 'ユーザー名', 'User name'], mailPass: ['密码或授权码', 'パスワード', 'Password'],
    mailFrom: ['发件人', '差出人', 'From'], mailTo: ['收件人（逗号分隔）', '宛先（カンマ区切り）', 'To (comma separated)'], mailPdf: ['附上纪要 PDF（不含逐字稿）', '議事録 PDF を添付（文字起こしは含まない）', 'Attach the minutes as PDF (without transcript)'],
    mailPortNote: ['用 465（TLS）或 587（STARTTLS）。很多云服务器封禁 25 端口。', '465（TLS）または 587（STARTTLS）を使います。', 'Use 465 (TLS) or 587 (STARTTLS).'],
    // cleanup
    cleanTitle: ['录音自动清理', '録音の自動削除', 'Automatic audio cleanup'],
    cleanIntro: ['只删除录音文件，逐字稿和纪要保留。处理中或处理失败的会议不会清理。', '録音ファイルだけを削除し、文字起こしと議事録は残します。処理中・処理失敗の会議は対象外です。', 'Deletes audio files only; transcript and minutes stay. Meetings being processed, or that failed, are left alone.'],
    cleanKeep: ['录音保留天数', '録音を残す日数', 'Days to keep audio'], cleanOn: ['开启', 'オンにする', 'Turn on'], cleanOff: ['关闭', 'オフにする', 'Turn off'], cleanApply: ['修改', '変更', 'Change'],
    cleanConfirm: ['现在有 {n} 场会议的录音超过 {d} 天，共 {s}，开启后会立即删除，无法恢复。确定开启？', '{d} 日を過ぎた録音が {n} 件（{s}）あり、オンにするとすぐに削除され、元に戻せません。オンにしますか？', '{n} meeting(s) have audio older than {d} days ({s}). Turning this on deletes it now, for good. Continue?'],
    cleanConfirm0: ['现在没有超过 {d} 天的录音。以后到期的录音会自动删除，无法恢复。确定开启？', '{d} 日を過ぎた録音は今はありません。今後は期限が来ると自動で削除され、元に戻せません。オンにしますか？', 'No audio is older than {d} days now. From now on, audio that gets older is deleted for good. Continue?'],
    cleanActive: ['已开启：录音保留 {d} 天', 'オン：録音を {d} 日間保存', 'On: audio is kept for {d} days'], cleanLog: ['清理日志', '削除の記録', 'Cleanup log'], cleanLogNone: ['还没有清理过', 'まだ削除はありません', 'Nothing cleaned yet'],
    // redaction and cloud policy
    privacyTitle: ['隐私与脱敏', 'プライバシーとマスキング', 'Privacy & redaction'], redactOn: ['发给 AI 前，隐藏电话、邮箱和金额', 'AI に送る前に電話番号・メール・金額を隠す', 'Hide phone numbers, e-mail addresses and amounts before sending to AI'],
    redactNote: ['对纠错、纪要、翻译、问答和项目汇总都生效。AI 只看到代号，返回后在本机还原。中文数字金额（如“一百万”）不会隐藏；使用云端语音识别时，音频本身不脱敏。', '校正・議事録・翻訳・Q&A・まとめのすべてに適用します。AI には記号だけを送り、結果はサーバー上で元に戻します。漢数字の金額は対象外です。クラウド音声認識を使う場合、音声自体はマスクされません。', 'Applies to correction, minutes, translation, Q&A and project summaries. AI sees placeholders, and the server puts the values back. Amounts written in Chinese numerals are not hidden, and audio sent to cloud speech recognition is not redacted.'],
    redactWords: ['另外要隐藏的词（人名、客户名、项目代号，每行一个）', '追加で隠す語（人名・顧客名・案件名、1 行 1 語）', 'Other words to hide (names, customers, project codes; one per line)'],
    policyLocal: ['仅本地', 'ローカルのみ', 'Local only'], policyCloud: ['允许上云', 'クラウド許可', 'Cloud allowed'],
    policyAsk: ['改为“允许上云”后，这场会议的文字可以发给你配置的 AI 服务，纪要可以发送到群或邮箱。确定修改？', '「クラウド許可」にすると、この会議の文字を設定済みの AI に送り、議事録をグループやメールに送信できるようになります。変更しますか？', 'With cloud allowed, the text of this meeting may go to the AI provider you configured, and its minutes to your groups or mailbox. Change it?'],
    // PDF
    pdfMaking: ['正在生成 PDF…', 'PDF を作成中…', 'Making the PDF…'],
    noFont: ['服务器缺少中文字体，无法生成 PDF。在服务器上执行 apt-get install -y fonts-noto-cjk 后重试（Docker 镜像已自带）。', 'サーバーに日本語・中国語フォントがないため PDF を作成できません。apt-get install -y fonts-noto-cjk を実行してください（Docker イメージには同梱）。', 'The server has no Chinese/Japanese font, so no PDF can be made. Run apt-get install -y fonts-noto-cjk on it and try again (the Docker image has it).'],
  };
  const CHANNELS = ['feishu', 'dingtalk', 'slack', 'email'];
  const put = (p, b) => api(p, { method: 'PUT', body: JSON.stringify(b) });
  const del = (p) => api(p, { method: 'DELETE' });

  // ---------------- PDF ----------------
  /** Downloads through fetch, so an error becomes a message and not a page. */
  async function download(url) {
    toast(T('pdfMaking'));
    try {
      const r = await fetch(url, { credentials: 'same-origin' });
      if (!r.ok) { const e = (await r.json().catch(() => ({}))).error || r.statusText; toast(e.startsWith('no_font') ? T('noFont') : e, 9000); return; }
      const cd = r.headers.get('content-disposition') || '', m = /filename\*=UTF-8''([^;]+)/.exec(cd) || /filename="([^"]+)"/.exec(cd);
      const a = document.createElement('a'); a.href = URL.createObjectURL(await r.blob());
      a.download = m ? decodeURIComponent(m[1]) : 'download'; document.body.appendChild(a); a.click(); a.remove();
      setTimeout(() => URL.revokeObjectURL(a.href), 60000);
    } catch (e) { toast(e.message, 5000); }
  }

  // ---------------- speakers ----------------
  // "说话人1" and the like are placeholders, not names.
  const isPlaceholder = (n) => /\d$|^(我|自分|Me|对方|相手|Them)$/.test(n);

  function speakerDialog(d, name) {
    const id = d.meeting.id, others = d.speakers.filter((x) => x.name !== name), canRemember = S.me.diarization;
    modal(`<h3>${esc(T('speakerTitle'))} · ${esc(name)}</h3>
      <label class="f">${esc(T('spkName'))}</label><input type="text" id="vn" maxlength="40" value="${esc(isPlaceholder(name) ? '' : name)}" placeholder="${esc(name)}">
      ${canRemember ? `<label class="switch" style="margin-top:12px"><input type="checkbox" id="vr"> ${esc(T('voiceRemember'))}</label>
        <div id="vbox" hidden><p class="notice small" style="margin:10px 0">${esc(T('voiceConsentNote'))}</p>
          <label class="switch"><input type="checkbox" id="vc"> ${esc(T('voiceConsent'))}</label></div>` : ''}
      <p class="error small" id="verr" role="alert"></p>
      <div class="row"><span class="spacer"></span><button id="mc">${esc(T('cancel'))}</button><button class="primary" id="mo">${esc(T('save'))}</button></div>
      ${others.length ? `<div class="row" style="border-top:1px solid var(--line);margin-top:16px;padding-top:14px"><select id="vm" style="width:auto"><option value="">${esc(T('mergeInto'))}</option>
        ${others.map((o) => `<option value="${esc(o.name)}">${esc(o.name)}</option>`).join('')}</select><span class="muted small">${esc(T('mergeHint'))}</span></div>` : ''}`,
    (bg, close) => {
      const nameEl = $('#vn', bg), rem = $('#vr', bg), consent = $('#vc', bg), ok = $('#mo', bg);
      nameEl.focus();
      const sync = () => { const r = rem && rem.checked; if (rem) $('#vbox', bg).hidden = !r; ok.disabled = !nameEl.value.trim() || (r && !consent.checked); };
      [nameEl, rem, consent].forEach((x) => { if (x) x.oninput = sync; }); sync();
      $('#mc', bg).onclick = close;
      nameEl.onkeydown = (e) => { if (e.key === 'Enter' && !ok.disabled) ok.onclick(); };
      ok.onclick = async () => {
        const nn = nameEl.value.trim(); ok.disabled = true; $('#verr', bg).textContent = '';
        try {
          if (rem && rem.checked) { await post(`/api/meetings/${id}/speakers/remember`, { speaker: name, name: nn, consent: true }); toast(T('voiceSaved', { n: nn }), 4000); }
          else if (nn !== name) await put(`/api/meetings/${id}/speakers`, { old: name, new: nn });
          close(); await refresh();
        } catch (e) {
          const m = e.message; ok.disabled = false;
          $('#verr', bg).textContent = m.startsWith('no_audio') ? T('voiceNoAudio') : m.startsWith('too_short') ? T('voiceTooShort') : m.startsWith('no_models') ? T('voicesNeedModels') : m;
        }
      };
      if ($('#vm', bg)) $('#vm', bg).onchange = async (e) => {
        const into = e.target.value; if (!into) return; e.target.value = '';
        if (!(await confirmBox(T('mergeConfirm', { a: name, b: into })))) return;
        try { await post(`/api/meetings/${id}/speakers/merge`, { from: name, into }); close(); await refresh(); } catch (err) { $('#verr', bg).textContent = err.message; }
      };
    });
  }

  async function voicesCard(el) {
    const v = await api('/api/voices');
    el.innerHTML = `<h3>${esc(T('voicesTitle'))}</h3><p class="muted small" style="margin-top:0">${esc(T('voicesIntro'))}</p>
      ${v.ready ? '' : `<p class="notice small">${esc(T('voicesNeedModels'))}</p>`}
      <label class="switch"><input type="checkbox" id="von" ${v.enabled ? 'checked' : ''}> ${esc(T('voicesOn'))}</label>
      ${v.voices.length ? `<table class="list" style="margin-top:8px"><tbody>${v.voices.map((p) => `<tr><td><b>${esc(p.name)}</b></td><td class="small muted num">${esc(fmtDate(p.created_at))}</td>
        <td class="r"><button class="ghost small" data-v="${esc(p.id)}" aria-label="${esc(T('del') + ' ' + p.name)}">${esc(T('del'))}</button></td></tr>`).join('')}</tbody></table>
        <div class="row" style="margin-top:10px"><span class="spacer"></span><button class="danger" id="vall">${esc(T('voicesDelAll'))}</button></div>` : `<p class="muted small">${esc(T('voicesNone'))}</p>`}`;
    const again = () => voicesCard(el);
    $('#von', el).onchange = (e) => put('/api/voices', { enabled: e.target.checked }).then(() => toast(T('saved')), (x) => { toast(x.message); again(); });
    const drop = async (path) => { if (!(await confirmBox(T('voicesDelConfirm')))) return; try { await del(path); } catch (e) { toast(e.message); } again(); };
    $$('[data-v]', el).forEach((b) => b.onclick = () => drop('/api/voices/' + b.dataset.v));
    if ($('#vall', el)) $('#vall', el).onclick = () => drop('/api/voices');
  }

  // ---------------- glossary learning ----------------
  /** The question after an edit, at the top of the transcript. S.learn: {id, from, to, done}. */
  function learnBar(d) {
    const l = S.learn; if (!l || l.id !== d.meeting.id) return '';
    return `<div class="card row small learnbar" role="status">${l.done
      ? `<span>${esc(T('learnDone', { a: l.from, b: l.to }))}</span><button id="lundo">${esc(T('undo'))}</button><button class="ghost" id="lx">${esc(T('close'))}</button>`
      : `<span>${esc(T('learnAsk'))}</span><input type="text" id="lf" value="${esc(l.from)}" aria-label="${esc(T('original'))}"> → <input type="text" id="lt" value="${esc(l.to)}" aria-label="${esc(T('term'))}">
        <button class="primary" id="ladd">${esc(T('learnAdd'))}</button><button class="ghost" id="lx">${esc(T('dismiss'))}</button>`}</div>`;
  }
  function bindLearnBar() {
    const l = S.learn; if (!$('.learnbar')) return;
    const end = () => { S.learn = null; renderTab(); };
    $('#lx').onclick = end;
    if ($('#ladd')) $('#ladd').onclick = async () => { const from = $('#lf').value.trim(), to = $('#lt').value.trim();
      try { l.done = await post(`/api/meetings/${l.id}/learn`, { from, to }); l.from = from; l.to = to; renderTab(); } catch (e) { toast(e.message); } };
    if ($('#lundo')) $('#lundo').onclick = async () => { try { await post('/api/glossary/unlearn', l.done); end(); } catch (e) { toast(e.message); } };
  }

  // ---------------- sending minutes ----------------
  const pushError = (e) => e.startsWith('local_only') ? T('pushLocal') : e.startsWith('no_minutes') ? T('pushNoMinutes') : e.startsWith('secret_key') ? T('pushKeyLost')
    : e.startsWith('no_font') ? T('noFont') : e === 'interrupted' ? T('pushInterrupted') : e;

  function pushDialog(id) {
    modal(`<h3>${esc(T('pushTitle'))}</h3><div id="pbody"><p class="muted">…</p></div><p id="pmsg" class="small" role="status"></p>
      <div class="row"><span class="spacer"></span><button id="pclose">${esc(T('close'))}</button><button class="primary" id="psend" hidden>${esc(T('pushSend'))}</button></div><div id="plog"></div>`,
    (bg, close) => {
      let pv = null, sending = false;
      const say = (m, bad) => { const el = $('#pmsg', bg); el.textContent = m; el.classList.toggle('error', !!bad); };
      const lock = (on) => { sending = on; $$('button:not(#pclose), select', bg).forEach((b) => { b.disabled = on; }); };
      const load = async () => {
        try { pv = await api(`/api/meetings/${id}/push`); } catch (e) { $('#pbody', bg).innerHTML = `<p class="notice">${esc(pushError(e.message))}</p>`; $('#psend', bg).hidden = true; return; }
        const ready = CHANNELS.filter((c) => pv.targets[c]);
        if (!ready.length) { $('#pbody', bg).innerHTML = `<p class="notice">${esc(T('pushNoTarget'))} <a href="#/settings">${esc(T('pushGoSet'))}</a></p>`; return; }
        const last = $('#pch', bg) ? $('#pch', bg).value : localStorage.mraPush;
        $('#pbody', bg).innerHTML = `<label class="f">${esc(T('pushTo'))}</label><select id="pch">${ready.map((c) => `<option value="${c}" ${c === last ? 'selected' : ''}>${esc(T('ch_' + c))}${pv.targets[c].name ? ' · ' + esc(pv.targets[c].name) : ''}</option>`).join('')}</select>
          <p class="muted small">${esc(T('pushWarn'))}</p><div class="card pushpv"><b>${esc(pv.title)}</b><pre>${esc(pv.text)}</pre></div><p class="muted small" id="pnote"></p>`;
        const note = () => { const c = $('#pch', bg).value, m = pv.targets.email && pv.targets.email.mail;
          $('#pnote', bg).textContent = c === 'email' ? (m && m.attach_pdf ? T('mailPdf') : '') : pv.parts.length > 1 ? T('pushParts', { n: pv.parts.length }) : ''; };
        $('#pch', bg).onchange = note; note(); $('#psend', bg).hidden = false;
      };
      const history = async () => {
        const log = await api(`/api/meetings/${id}/push/history`).catch(() => []);
        $('#plog', bg).innerHTML = log.length ? `<h4 class="small muted" style="margin:16px 0 4px">${esc(T('pushHistory'))}</h4>${log.map((l) => `<div class="row small" style="margin:4px 0"><span class="muted num">${esc(fmtDate(l.created_at))}</span>
          <span>${esc(T('ch_' + l.channel))}</span><span class="${l.status === 'failed' ? 'error' : ''}">${esc(T({ sent: 'pushOk', failed: 'pushFailed' }[l.status] || 'pushSending'))}</span>
          ${l.attempts > 1 ? `<span class="muted">${esc(T('pushAttempts', { n: l.attempts }))}</span>` : ''}${l.status === 'failed' ? `<button class="small" data-r="${l.id}">${esc(T('pushRetry'))}</button>
          <span class="muted tiny" style="flex-basis:100%">${esc(pushError(l.error))}</span>` : ''}</div>`).join('')}` : '';
        $$('[data-r]', bg).forEach((b) => { b.disabled = sending; b.onclick = () => run(() => post(`/api/push/${b.dataset.r}/retry`)); });
      };
      const run = async (f) => {
        lock(true); say(T('pushSending'));
        try { const r = await f(); if (r.ok) say(T('pushOk')); else say(`${T('pushFailed')}：${pushError(r.error)}`, true); }
        catch (e) { if (e.message.startsWith('changed')) { await load(); say(T('pushChanged'), true); } else say(pushError(e.message), true); }
        lock(false); history();
      };
      $('#pclose', bg).onclick = close;
      $('#psend', bg).onclick = () => { const channel = $('#pch', bg).value; localStorage.mraPush = channel; run(() => post(`/api/meetings/${id}/push`, { channel, parts: pv.parts })); };
      load(); history();
    });
  }

  async function pushCard(el, channel = 'feishu') {
    const targets = await api('/api/push/targets'), cur = targets[channel], m = (cur && cur.mail) || { host: '', port: 465, user: '', from: '', to: '', attach_pdf: false };
    const f = (id, label, value, o = {}) => `<div style="flex:${o.flex || 1};min-width:${o.min || 150}px"><label class="f" for="${id}">${esc(T(label))}</label>
      <input type="${o.type || 'text'}" id="${id}" value="${esc(value)}" placeholder="${esc(o.ph || '')}" autocomplete="off"></div>`;
    el.innerHTML = `<h3>${esc(T('pushTitle'))}</h3><p class="muted small" style="margin-top:0">${esc(T('pushIntro'))}</p>
      <div class="row">${CHANNELS.map((c) => `<button data-c="${c}" class="${c === channel ? 'primary' : ''}">${esc(T('ch_' + c))}${targets[c] ? ' ✓' : ''}</button>`).join('')}</div>
      ${channel === 'email' ? `<div class="row">${f('mh', 'mailHost', m.host, { ph: 'smtp.example.com' })}${f('mp', 'mailPort', m.port, { type: 'number', flex: '0 0 90px', min: 90 })}</div>
        <div class="row">${f('mu', 'mailUser', m.user)}${f('mw', 'mailPass', '', { type: 'password', ph: cur ? T('pushKeep') : '' })}</div>
        <div class="row">${f('mf', 'mailFrom', m.from, { ph: 'me@example.com' })}${f('mt', 'mailTo', m.to)}</div><p class="muted tiny">${esc(T('mailPortNote'))}</p>
        <label class="switch"><input type="checkbox" id="ma" ${m.attach_pdf ? 'checked' : ''}> ${esc(T('mailPdf'))}</label>`
      : `${f('pn', 'pushName', cur ? cur.name : '')}${f('pu', 'pushUrl', '', { type: 'password', ph: cur ? T('pushKeep') : 'https://' })}
        ${channel === 'slack' ? '' : f('ps', 'pushSecret', '', { type: 'password', ph: cur && cur.signed ? T('pushKeep') : '' })}`}
      <div class="row" style="margin-top:12px">${cur ? `<button class="danger" id="prm">${esc(T('remove'))}</button>` : ''}<span class="spacer"></span><span id="perr" class="error small" role="alert"></span><button class="primary" id="psave">${esc(T('save'))}</button></div>`;
    $$('[data-c]', el).forEach((b) => b.onclick = () => pushCard(el, b.dataset.c));
    const val = (q) => { const x = $(q, el); return x ? x.value.trim() : ''; };
    // The secret belongs to the address: without a new address it cannot change.
    if ($('#ps', el) && cur) { const s = () => { $('#ps', el).disabled = !val('#pu'); }; $('#pu', el).oninput = s; s(); }
    $('#psave', el).onclick = async () => {
      const body = channel === 'email' ? { mail: { host: val('#mh'), port: +val('#mp') || 0, user: val('#mu'), from: val('#mf'), to: val('#mt'), attach_pdf: $('#ma', el).checked }, password: $('#mw', el).value }
        : { name: val('#pn'), url: val('#pu'), secret: val('#ps') };
      try { await put('/api/push/targets/' + channel, body); toast(T('saved')); pushCard(el, channel); } catch (e) { $('#perr', el).textContent = e.message; }
    };
    if ($('#prm', el)) $('#prm', el).onclick = async () => { try { await del('/api/push/targets/' + channel); } catch (e) { toast(e.message); } pushCard(el, channel); };
  }

  // ---------------- audio cleanup ----------------
  function cleanupCard(el, days, onChange) {
    el.innerHTML = `<h3>${esc(T('cleanTitle'))}</h3><p class="muted small" style="margin-top:0">${esc(T('cleanIntro'))}</p>
      ${days ? `<p><span class="chip tag">${esc(T('cleanActive', { d: days }))}</span></p>` : ''}
      <div class="row"><label class="small" for="cd">${esc(T('cleanKeep'))}</label><input type="number" id="cd" min="1" max="3650" value="${days || 90}" style="width:90px">
        <button id="con">${esc(T(days ? 'cleanApply' : 'cleanOn'))}</button>${days ? `<button id="coff">${esc(T('cleanOff'))}</button>` : ''}<span class="spacer"></span><a class="small" id="clog">${esc(T('cleanLog'))}</a></div><div id="clist"></div>`;
    const set = async (d) => { try { await put('/api/storage/auto-cleanup', { days: d }); toast(T('saved')); onChange(); } catch (e) { toast(e.message); } };
    $('#con', el).onclick = async () => { const d = +$('#cd', el).value;
      try { const p = await api('/api/storage/auto-cleanup?days=' + d);
        if (await confirmBox(p.meetings ? T('cleanConfirm', { n: p.meetings, d, s: fmtSize(p.bytes) }) : T('cleanConfirm0', { d }))) set(d); } catch (e) { toast(e.message); } };
    if ($('#coff', el)) $('#coff', el).onclick = () => set(null);
    $('#clog', el).onclick = async () => { const box = $('#clist', el); if (box.innerHTML) { box.innerHTML = ''; return; }
      const l = await api('/api/storage/cleanup-log');
      box.innerHTML = l.length ? `<table class="list" style="margin-top:8px"><tbody>${l.map((x) => `<tr><td class="small muted num">${esc(fmtDate(x.created_at))}</td><td>${esc(x.title)}</td><td class="r small num">${fmtSize(x.bytes)}</td></tr>`).join('')}</tbody></table>`
        : `<p class="muted small">${esc(T('cleanLogNone'))}</p>`; };
  }

  // ---------------- redaction ----------------
  function privacyCard(el, prefs) {
    el.innerHTML = `<h3>${esc(T('privacyTitle'))}</h3><label class="switch"><input type="checkbox" id="ron" ${prefs.redact ? 'checked' : ''}> ${esc(T('redactOn'))}</label>
      <p class="muted small">${esc(T('redactNote'))}</p><label class="f" for="rw">${esc(T('redactWords'))}</label><textarea id="rw" rows="3">${esc(prefs.redact_words.join('\n'))}</textarea>
      <label class="switch" style="margin-top:12px"><input type="checkbox" id="rl" ${prefs.glossary_learn ? 'checked' : ''}> ${esc(T('learnToggle'))}</label>
      <div class="row" style="margin-top:12px"><span class="spacer"></span><button class="primary" id="rsave">${esc(T('save'))}</button></div>`;
    $('#rsave', el).onclick = async () => { try { await put('/api/prefs', { redact: $('#ron', el).checked, redact_words: $('#rw', el).value.split('\n'), glossary_learn: $('#rl', el).checked }); toast(T('saved')); } catch (e) { toast(e.message); } };
  }

  return { STR, download, speakerDialog, voicesCard, learnBar, bindLearnBar, pushDialog, pushCard, cleanupCard, privacyCard };
})();

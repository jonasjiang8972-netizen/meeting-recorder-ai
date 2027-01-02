// Audio self-check and silence alarm (PRD 5.14). Loaded before app.js.
'use strict';

const SelfCheck = (() => {
  // ---------------- rules ----------------
  // Same as crates/core/src/selfcheck.rs (desktop); both run resources/selfcheck_cases.json.
  const LIMIT_MS = 15000, SILENT_DB = -55;

  function classify(track, o) {
    const over = (db) => o.levels.filter((l) => l > db).length;
    if (track === 'mic') {
      if (!o.nonzero) return 'no_signal';
      const room = [...o.levels].sort((a, b) => a - b)[Math.floor(o.levels.length / 5)] ?? -90;
      if (over(Math.max(room + 8, -45)) >= 5) return 'pass';
      return over(Math.max(room + 8, -70)) >= 3 ? 'too_quiet' : 'pending';
    }
    if (over(-50) >= 3) return 'pass';
    if (over(-75) >= 3) return 'too_quiet';
    return o.prompted ? 'no_signal' : 'pending';
  }

  /** heard: when mic and system last had sound (ms), or null. Returns changes: [track, silent]. */
  class SilenceWatch {
    constructor() { this.alarmed = [false, false]; }
    check(now, heard) {
      const out = [], quiet = (k) => now - (heard[k] ?? 0);
      ['mic', 'system'].forEach((track, i) => {
        const o = 1 - i;
        if (this.alarmed[i]) {
          if (heard[i] != null && quiet(i) < 10000) { this.alarmed[i] = false; out.push([track, false]); }
        } else if (heard[i] == null ? now >= 10000 : quiet(i) >= 60000 && heard[o] != null && quiet(o) < 10000) {
          this.alarmed[i] = true; out.push([track, true]);
        }
      });
      return out;
    }
  }

  // ---------------- capture (shared with recording) ----------------
  const openMic = () => navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, channelCount: 1 } });

  /** Only Chromium on a computer can share audio; Safari and Firefox share pictures only. */
  const canShareAudio = () => !!navigator.mediaDevices?.getDisplayMedia && !!navigator.userAgentData && !navigator.userAgentData.mobile;

  /** The shared tab's or screen's sound; `stream` is null when it was shared without audio. */
  async function openTab() {
    const ds = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
    const surface = ds.getVideoTracks()[0]?.getSettings().displaySurface;
    ds.getVideoTracks().forEach((t) => t.stop());
    return { stream: ds.getAudioTracks().length ? new MediaStream(ds.getAudioTracks()) : null, surface };
  }

  /** Calls on(dBFS, anySoundAtAll) about 11 times a second. Driven by audio, not by a
      timer: browsers slow timers down while the person is in the meeting tab. */
  function meter(ctx, stream, on) {
    const src = ctx.createMediaStreamSource(stream), proc = ctx.createScriptProcessor(4096, 1, 1);
    proc.onaudioprocess = (e) => { const x = e.inputBuffer.getChannelData(0); let sum = 0; for (const v of x) sum += v * v;
      on(Math.max(-90, Math.min(0, 10 * Math.log10(Math.max(sum / x.length, 1e-18)))), sum > 0); };
    src.connect(proc); proc.connect(ctx.destination); // The processor writes no output, so this is silent.
    return () => { proc.onaudioprocess = null; proc.disconnect(); src.disconnect(); };
  }

  function playTone(ctx) {
    return new Promise((res) => {
      const t0 = ctx.currentTime + 0.1; let last;
      [523.25, 659.25, 783.99].forEach((hz, i) => {
        const o = ctx.createOscillator(), g = ctx.createGain(), a = t0 + i * 0.55, b = a + 0.55;
        o.frequency.value = hz; g.gain.setValueAtTime(0, a); g.gain.linearRampToValueAtTime(0.25, a + 0.02);
        g.gain.setValueAtTime(0.25, b - 0.02); g.gain.linearRampToValueAtTime(0, b);
        o.connect(g); g.connect(ctx.destination); o.start(a); o.stop(b); last = o;
      });
      last.onended = res;
    });
  }

  const stopStream = (s) => s?.getTracks().forEach((t) => t.stop());

  /** Measures until every track has a result, at most `limit`. `on(event)`; returns a stop function. */
  function measure({ mic, tab, tone, limit = LIMIT_MS }, on) {
    const ctx = new AudioContext(); ctx.resume();
    const t0 = performance.now(); let toneOver = tone ? null : t0, speaking = !tone, over = false;
    const seen = {}, stops = [];
    const end = () => { if (over) return; over = true; stops.forEach((f) => f()); ctx.close(); };
    const add = (track, stream) => {
      const o = seen[track] = { levels: [], nonzero: false, prompted: false, done: false };
      stops.push(meter(ctx, stream, (db, sound) => {
        const now = performance.now(), late = now - t0 >= limit;
        if (!speaking && toneOver && now - toneOver >= 500) { speaking = true; on({ type: 'phase', phase: 'speak' }); }
        on({ type: 'level', track, db }); if (o.done) return;
        o.nonzero ||= sound;
        // A loudspeaker plays the test sound into the microphone: wait until it is over.
        if (track === 'system' || speaking) o.levels.push(db);
        const v = classify(track, o), settled = o.prompted && now - toneOver >= 2000;
        if (v === 'pass' || late || settled) finish(track, stream.getAudioTracks()[0]?.readyState === 'ended' ? 'device_unavailable' : v);
      }));
    };
    const finish = (track, verdict) => { if (over || seen[track].done) return; seen[track].done = true; on({ type: 'result', track, verdict });
      if (Object.values(seen).every((x) => x.done)) { end(); on({ type: 'done' }); } };
    if (mic) add('mic', mic); if (tab) add('system', tab);
    // No audio callbacks at all (context blocked): still answer in time.
    const t = setTimeout(() => Object.keys(seen).forEach((k) => finish(k, classify(k, seen[k]))), limit + 1000); stops.push(() => clearTimeout(t));
    if (tone) { on({ type: 'phase', phase: 'tone' }); playTone(ctx).then(() => { toneOver = performance.now(); if (seen.system) seen.system.prompted = true; }); }
    return end;
  }

  // ---------------- permission kept for the recording that follows ----------------
  let held = null, heldTimer = 0;
  const live = (s) => s && s.getTracks().every((t) => t.readyState === 'live') ? s : null;
  function release() { clearTimeout(heldTimer); if (held) { stopStream(held.mic); stopStream(held.tab); } held = null; }
  function hold(mic, tab) { release(); held = { mic, tab }; heldTimer = setTimeout(release, 120000); }
  /** Hands the kept streams over to the caller (once). */
  function take() { clearTimeout(heldTimer); const h = held; held = null; return { mic: live(h?.mic), tab: live(h?.tab) }; }

  // ---------------- when to suggest a check (C1) ----------------
  async function micId() {
    const d = (await navigator.mediaDevices.enumerateDevices()).find((x) => x.kind === 'audioinput'); return d ? d.groupId || d.label : '';
  }
  async function advice() {
    if (!navigator.mediaDevices?.enumerateDevices) return null;
    const was = localStorage.mraCheck; if (was === undefined) return 'first';
    const now = await micId(); return was && now && was !== now ? 'changed' : null; // Empty until permission is given.
  }
  const remember = () => micId().then((id) => { localStorage.mraCheck = id; }, () => {});

  // ---------------- dialog ----------------
  function guide(track, r) {
    if (r.why) return r.why;
    if (track === 'mic') return { permission_denied: 'scMicDenied', pending: 'scMicPending' }[r.verdict] || 'scMicSteps';
    return { unsupported: 'scUnsupported', permission_denied: 'scSysDenied', pending: 'scSysPending' }[r.verdict] || 'scSysSteps';
  }

  /** onStart(tabIncluded): the person wants to record now with what works. */
  function open(onStart) {
    release();
    const share = canShareAudio(), names = {}, res = {}; let phase = 'idle', surface, meet, inMeet = false, end = null, mic = null, tab = null, gone = false;
    let owned = false; // The streams are this dialog's to stop, until hold() takes them.
    const usable = (k) => ['pass', 'too_quiet', 'pending'].includes(res[k]?.verdict);
    const close = modal('<div id="sc"></div>', (bg) => {
      const box = $('#sc', bg);
      // The dialog can be removed from outside (navigation): give the devices back then too.
      const watch = new MutationObserver(() => { if (!bg.isConnected) { watch.disconnect(); gone = true; end?.(); if (owned) { stopStream(mic); stopStream(tab); } } });
      watch.observe(document.body, { childList: true });
      const card = (k) => { const r = res[k]; const cls = !r ? '' : r.verdict === 'pass' ? 'done' : 'busy';
        return `<div class="sc-track"><div class="row"><b>${esc(T(k === 'mic' ? 'scMe' : 'scThem'))}</b><span class="spacer"></span>
          ${r || phase !== 'idle' ? `<span class="status ${cls}" role="status">${esc(T(r ? 'scV_' + r.verdict : 'scChecking'))}</span>` : ''}</div>
          ${names[k] ? `<div class="muted tiny">${esc(names[k])}</div>` : ''}
          <div class="meter" role="meter" aria-label="${esc(T('scLevel'))}"><div data-l="${k}"></div></div>
          ${r && r.verdict !== 'pass' ? `<p class="small sc-steps">${esc(T(guide(k, r)))}</p>` : ''}</div>`; };
      const draw = () => {
        const done = phase === 'done', all = res.mic?.verdict === 'pass' && res.system?.verdict === 'pass';
        const only = usable('mic') !== usable('system') ? (usable('mic') ? 'scOnlyMic' : 'scOnlySystem') : '';
        const now = phase === 'idle' ? (share ? 'scIntro' : 'scIntroMic') : done ? (all ? 'scAllPass' : 'scSomeFail') : 'scPhase_' + phase;
        box.innerHTML = `<h3>${esc(T('scTitle'))}</h3><p class="small muted">${esc(T('scPrivacy'))}</p><p aria-live="polite"><b>${esc(T(now))}</b></p>
          ${card('mic')}${card('system')}
          ${surface === 'monitor' && res.system?.verdict === 'pass' ? `<div class="sc-track"><p class="small sc-steps">${esc(T('scMeetHow'))}</p>
            ${meet ? `<p class="small sc-steps" role="status"><b>${esc(T(meet === 'pass' ? 'scMeetOk' : 'scMeetBad'))}</b></p>` : ''}
            <button id="scm" ${done ? '' : 'disabled'}>${esc(T(meet ? 'scMeetAgain' : 'scMeetGo'))}</button></div>` : ''}
          ${done && only ? `<p class="notice small">${esc(T(only))}</p>` : ''}
          ${done && tab ? `<p class="tiny muted">${esc(T('scHeld'))}</p>` : ''}
          <div class="row"><button id="scg" class="${all ? '' : 'primary'}" ${phase === 'idle' || done ? '' : 'disabled'}>${esc(T(phase === 'idle' ? 'scGo' : 'scAgain'))}</button>
            ${done && (usable('mic') || usable('system')) ? `<button id="scs" class="${all ? 'primary' : ''}">${esc(T(only ? 'scStartAnyway' : 'scStart'))}</button>` : ''}
            <span class="spacer"></span><button id="scx">${esc(T('scClose'))}</button></div>`;
        $('#scx', box).onclick = () => close(); $('#scg', box).onclick = run;
        if ($('#scs', box)) $('#scs', box).onclick = () => { const t = !!tab; close(); onStart(t); };
        if ($('#scm', box)) $('#scm', box).onclick = () => { inMeet = true; meet = null; phase = 'listen'; draw(); end = measure({ tab }, onEvent); };
      };
      const onEvent = (e) => { if (gone) return;
        if (e.type === 'level') { const el = $(`[data-l=${e.track}]`, box); if (el) el.style.width = Math.max(0, Math.min(100, (e.db + 60) / 0.6)) + '%'; return; }
        if (e.type === 'phase') phase = e.phase;
        if (e.type === 'result') { if (inMeet) meet = e.verdict; else res[e.track] = { verdict: e.verdict }; }
        if (e.type === 'done') finish();
        draw(); };
      const finish = () => { phase = 'done'; remember(); if (owned) { owned = false; hold(mic, tab); } };
      const run = async () => {
        release(); mic = tab = null; owned = true; surface = meet = undefined; inMeet = false; for (const k of ['mic', 'system']) { delete res[k]; delete names[k]; }
        phase = 'starting'; draw();
        // Sharing first: the browser only allows it right after a click.
        if (!share) res.system = { verdict: 'unsupported' };
        else try { const t = await openTab(); tab = t.stream; surface = t.surface; if (tab) names.system = tab.getAudioTracks()[0].label; else res.system = { verdict: 'pending', why: 'scSysNoAudio' }; }
        catch (e) { res.system = { verdict: e.name === 'NotAllowedError' ? 'permission_denied' : 'device_unavailable' }; }
        if (gone) { stopStream(tab); return; }
        try { mic = await openMic(); names.mic = mic.getAudioTracks()[0].label; }
        catch (e) { res.mic = { verdict: e.name === 'NotAllowedError' ? 'permission_denied' : 'device_unavailable' }; }
        if (gone) { stopStream(mic); stopStream(tab); return; }
        if (!mic && !tab) { finish(); draw(); return; }
        // This page's test sound is only part of what a whole screen shares.
        const tone = !!tab && surface === 'monitor';
        phase = tone ? 'tone' : tab ? 'tab' : 'speak'; draw(); end = measure({ mic, tab, tone }, onEvent);
      };
      draw();
    });
  }

  const STR = {
    scTitle: ["收音自检", "録音前の音声チェック", "Audio check"],
    scLevel: ["电平", "音量", "Level"],
    scChecking: ["检测中", "確認中", "Checking"],
    scPhase_tone: ["正在播放测试音，请先不要说话。", "テスト音を再生しています。まだ話さないでください。", "Playing a test sound. Please don't speak yet."],
    scPhase_speak: ["请用平时开会的音量说一句话。", "会議のときの声の大きさで、ひとこと話してください。", "Now say a sentence at your normal meeting volume."],
    scAllPass: ["两路声音都能录到。", "両方の音声を録音できます。", "Both sides can be recorded."],
    scSomeFail: ["检测完成，请查看下面的结果。", "確認が終わりました。下の結果をご覧ください。", "Check finished. See the results below."],
    scV_pass: ["通过", "OK", "OK"],
    scV_too_quiet: ["音量过低", "音量が小さい", "Too quiet"],
    scV_no_signal: ["无信号", "信号なし", "No signal"],
    scV_device_unavailable: ["设备不可用", "デバイス使用不可", "Device unavailable"],
    scV_permission_denied: ["权限不足", "権限なし", "No permission"],
    scV_pending: ["待验证", "未確認", "Not verified"],
    scV_unsupported: ["当前环境不支持", "この環境では非対応", "Not supported here"],
    scMicPending: ["没有听到说话声。请重新检测，并在提示后说一句话。", "話し声が確認できませんでした。もう一度確認し、案内が出たら話してください。", "No speech was heard. Check again and speak when prompted."],
    scAgain: ["重新检测", "もう一度確認", "Check again"],
    scStart: ["开始录音", "録音を開始", "Start recording"],
    scStartAnyway: ["知道了，仍然开始录音", "了解して録音を開始", "I understand, record anyway"],
    scOnlyMic: ["现在开始录音，只能录到你的声音，录不到对方。", "このまま録音すると、自分の声だけが録音され、相手の声は入りません。", "If you record now, only your own voice is captured, not the other side."],
    scOnlySystem: ["现在开始录音，只能录到对方，录不到你的声音。", "このまま録音すると、相手の声だけが録音され、自分の声は入りません。", "If you record now, only the other side is captured, not your voice."],
    scClose: ["关闭", "閉じる", "Close"],
    scOpen: ["收音自检", "音声チェック", "Audio check"],
    scAdvice_first: ["第一次录音前，建议先用 15 秒确认两边的声音都能录到。", "初めて録音する前に、15 秒で両方の音声が録音できるか確認することをおすすめします。", "Before your first recording, take 15 seconds to check that both sides can be recorded."],
    scAdvice_changed: ["麦克风或播放设备换过了，建议重新做一次收音自检。", "マイクまたは再生デバイスが変わりました。もう一度音声チェックをおすすめします。", "Your microphone or output device has changed. We suggest checking again."],
    scMissing_mic: ["本次没有录你的麦克风。", "この録音にはマイクの音声が入っていません。", "Your microphone is not being recorded."],
    scSilent_mic: ["有一段时间没有录到你的声音了。如果你正在说话，请检查麦克风。", "しばらく自分の声が録音されていません。話している場合は、マイクを確認してください。", "Your voice has not been heard for a while. If you are speaking, check the microphone."],
    scMe: ["我（麦克风）", "自分（マイク）", "Me (microphone)"],
    scMeetGo: ["检测会议软件", "会議アプリを確認", "Check meeting app"],
    scMeetAgain: ["再检测一次会议软件", "会議アプリを再確認", "Check meeting app again"],
    scPrivacy: ["只在浏览器里计算音量，不保存录音，也不发给服务器。", "ブラウザ内で音量を測るだけです。録音の保存もサーバーへの送信もしません。", "Only measures levels in your browser. Nothing is saved or sent to the server."],
    scThem: ["对方（标签页或电脑的声音）", "相手（タブまたはパソコンの音声）", "Them (tab or computer audio)"],
    scIntro: ["点“开始检测”后，浏览器会请你选择要共享的内容：请选会议所在的标签页或整个屏幕，并勾选共享音频。", "「チェック開始」を押すと、共有する内容の選択画面が出ます。会議のタブまたは画面全体を選び、音声の共有をオンにしてください。", "After you press Start, the browser asks what to share: pick the meeting tab or your entire screen, and turn on audio sharing."],
    scIntroMic: ["点“开始检测”后，请允许浏览器使用麦克风。", "「チェック開始」を押したら、マイクの使用を許可してください。", "After you press Start, allow the browser to use the microphone."],
    scGo: ["开始检测", "チェック開始", "Start check"],
    scPhase_starting: ["请在浏览器弹窗里选择共享内容，并允许使用麦克风。", "ブラウザの画面で共有する内容を選び、マイクを許可してください。", "Choose what to share in the browser prompt and allow the microphone."],
    scPhase_tab: ["请用平时的音量说一句话，并在共享的标签页里播放一段声音。", "普段の声でひとこと話し、共有したタブで音声を再生してください。", "Say a sentence at your normal volume, and play some sound in the shared tab."],
    scPhase_listen: ["请在会议软件里播放它的测试音。", "会議アプリでテスト音を再生してください。", "Play the test sound in your meeting app now."],
    scUnsupported: ["这个浏览器不能共享音频，只能录麦克风。要录对方的声音，请在电脑上改用 Chrome、Edge，或使用桌面版。", "このブラウザは音声の共有に対応していないため、マイクのみ録音します。相手の声も録音するには、パソコンの Chrome・Edge またはデスクトップ版をお使いください。", "This browser cannot share audio, so only the microphone is recorded. To record the other side, use Chrome or Edge on a computer, or the desktop app."],
    scMicDenied: ["浏览器没有麦克风权限。点地址栏左侧的图标，把麦克风改为“允许”，再重新检测。如果仍然无效，请在系统的隐私设置里允许浏览器使用麦克风。", "ブラウザにマイクの権限がありません。アドレスバー左のアイコンからマイクを「許可」にして、再確認してください。変わらない場合は、OS のプライバシー設定でブラウザのマイク使用を許可してください。", "The browser has no microphone permission. Click the icon at the left of the address bar, set the microphone to Allow, and check again. If that does not help, allow the browser in your system's microphone privacy settings."],
    scMicSteps: ["1. 在系统的声音设置里，选择实际使用的麦克风并调高输入音量。\n2. 检查耳机上的静音键，也检查浏览器地址栏里选的是哪个麦克风。\n3. 仍然过弱时，换耳机或 USB 麦克风后重新检测。\nWindows：设置 → 系统 → 声音 → 输入\nmacOS：系统设置 → 声音 → 输入", "1. OS のサウンド設定で、実際に使うマイクを選び、入力音量を上げます。\n2. ヘッドセットのミュートボタンと、ブラウザで選ばれているマイクを確認します。\n3. まだ小さい場合は、ヘッドセットや USB マイクに替えて再確認します。\nWindows：設定 → システム → サウンド → 入力\nmacOS：システム設定 → サウンド → 入力", "1. In your system's sound settings, choose the microphone you use and raise the input volume.\n2. Check the mute button on your headset, and which microphone the browser has selected.\n3. If it is still weak, switch to a headset or USB microphone and check again.\nWindows: Settings → System → Sound → Input\nmacOS: System Settings → Sound → Input"],
    scSysDenied: ["没有共享内容，所以录不到对方。请重新检测，在弹窗里选择会议标签页或整个屏幕，并勾选共享音频。", "共有されなかったため、相手の声は録音できません。再確認し、会議のタブまたは画面全体を選んで音声の共有をオンにしてください。", "Nothing was shared, so the other side cannot be recorded. Check again, pick the meeting tab or entire screen, and turn on audio sharing."],
    scSysNoAudio: ["共享的内容里没有音频。请重新检测，并在弹窗里勾选共享音频；如果没有这个选项，请改选会议所在的标签页。", "共有した内容に音声が含まれていません。再確認し、音声の共有をオンにしてください。その項目がない場合は、会議のタブを選んでください。", "What you shared has no audio. Check again and turn on audio sharing; if there is no such option, pick the meeting tab instead."],
    scSysPending: ["共享的标签页里没有放出声音，还不能判断。请重新检测，并在那个标签页里播放一段声音。", "共有したタブで音が鳴らなかったため、判断できません。再確認し、そのタブで音声を再生してください。", "No sound was played in the shared tab, so this is not verified yet. Check again and play something in that tab."],
    scSysSteps: ["1. 确认系统和会议软件都没有静音，音量不要过低。\n2. 确认会议软件的扬声器与系统默认输出一致。\n3. 重新检测；网页会议建议直接共享会议标签页。\nWindows：设置 → 系统 → 声音 → 音量混合器\nmacOS：系统设置 → 声音 → 输出", "1. OS と会議アプリがミュートでなく、音量が小さすぎないことを確認します。\n2. 会議アプリのスピーカーが OS の既定の出力と同じか確認します。\n3. 再確認します。ブラウザ会議では、会議のタブを直接共有するのがおすすめです。\nWindows：設定 → システム → サウンド → 音量ミキサー\nmacOS：システム設定 → サウンド → 出力", "1. Make sure your system and meeting app are not muted or very low.\n2. Make sure the meeting app's speaker is the system's default output.\n3. Check again; for browser meetings, share the meeting tab directly.\nWindows: Settings → System → Sound → Volume mixer\nmacOS: System Settings → Sound → Output"],
    scMeetHow: ["如果会议用的是单独的软件，点下面的按钮，然后在它的音频设置里播放扬声器测试音。", "専用アプリで会議をする場合は、下のボタンを押してから、アプリの音声設定でスピーカーのテスト音を再生してください。", "If you use a separate meeting app, press the button below, then play the speaker test in its audio settings."],
    scMeetOk: ["录到了声音。请确认刚才响的是会议软件的测试音。", "音声を録音できました。鳴ったのが会議アプリのテスト音か確認してください。", "Sound was captured. Make sure it was the meeting app's test sound."],
    scMeetBad: ["没有录到会议软件的声音。请把它的扬声器改成“与系统相同”，再检测一次。", "会議アプリの音声を録音できませんでした。スピーカーを「システムと同じ」に変えて、再確認してください。", "No sound from the meeting app was captured. Set its speaker to \"Same as system\", then check again."],
    scHeld: ["已保留这次授权，2 分钟内开始录音不用再选一次共享内容。", "この許可は 2 分間保持されます。その間に録音を始めれば、共有の選び直しは不要です。", "This permission is kept for 2 minutes, so you won't have to choose what to share again if you start recording now."],
    scMissing_system: ["本次没有录到对方的声音。", "この録音には相手の音声が入っていません。", "The other side is not being recorded."],
    scSilent_system: ["有一段时间没有录到对方的声音了。如果对方正在说话，请检查共享的标签页或会议软件的扬声器。", "しばらく相手の声が録音されていません。相手が話している場合は、共有したタブや会議アプリのスピーカーを確認してください。", "The other side has not been heard for a while. If they are speaking, check the shared tab or the meeting app's speaker."],
    scEnded: ["共享已停止，之后录不到对方的声音。", "共有が停止しました。以降、相手の声は録音されません。", "Sharing has stopped. The other side is no longer being recorded."]
  };
  return { STR, LIMIT_MS, SILENT_DB, classify, SilenceWatch, openMic, openTab, canShareAudio, meter, measure, stopStream, take, release, advice, open };
})();

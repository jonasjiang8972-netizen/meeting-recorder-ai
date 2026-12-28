//! Per-meeting data shared by the desktop app and the web server: tags,
//! speakers (diarization results), translations and live captions.
//!
//! The tables keep the names the web server created first (`web_*`), so one
//! database works with both. `ensure_schema` creates them if missing and adds
//! columns additively; it does not touch `SCHEMA_VERSION`.

use crate::db::Db;
use crate::llm::{LlmClient, Usage};
use crate::model::{Minutes, Segment};
use crate::translate as tr;
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS web_speakers (
    meeting_id TEXT NOT NULL,
    track TEXT NOT NULL,
    idx INTEGER NOT NULL,
    name TEXT NOT NULL,
    gender TEXT NOT NULL DEFAULT '',
    pitch_hz REAL,
    talk_ms INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (meeting_id, track, idx)
);
CREATE TABLE IF NOT EXISTS web_meta (
    meeting_id TEXT PRIMARY KEY,
    num_speakers INTEGER NOT NULL DEFAULT 0,
    language TEXT NOT NULL DEFAULT '',
    error TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS web_translations (
    meeting_id TEXT NOT NULL,
    lang TEXT NOT NULL,
    line_no INTEGER NOT NULL,
    text TEXT NOT NULL,
    src_hash TEXT NOT NULL,
    PRIMARY KEY (meeting_id, lang, line_no)
);
CREATE TABLE IF NOT EXISTS web_translation_minutes (
    meeting_id TEXT NOT NULL,
    lang TEXT NOT NULL,
    minutes_json TEXT NOT NULL,
    src_hash TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    PRIMARY KEY (meeting_id, lang)
);
CREATE TABLE IF NOT EXISTS web_live_captions (
    meeting_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    text TEXT NOT NULL,
    translation TEXT NOT NULL DEFAULT '',
    lang TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (meeting_id, seq)
);
"#;

/// Creates the shared tables if missing and adds later columns.
pub fn ensure_schema(db: &Db) -> Result<()> {
    db.conn.execute_batch(SCHEMA)?;
    let cols: Vec<String> = db
        .conn
        .prepare("SELECT name FROM pragma_table_info('web_meta')")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if !cols.iter().any(|c| c == "tags") {
        db.conn.execute_batch("ALTER TABLE web_meta ADD COLUMN tags TEXT NOT NULL DEFAULT '[]'")?;
    }
    if !cols.iter().any(|c| c == "timings") {
        db.conn.execute_batch("ALTER TABLE web_meta ADD COLUMN timings TEXT NOT NULL DEFAULT '{}'")?;
    }
    Ok(())
}

/// Removes a meeting's rows from the shared tables (meeting deleted).
pub fn delete_meeting(db: &Db, id: &str) -> Result<()> {
    for t in ["web_speakers", "web_meta", "web_translations", "web_translation_minutes", "web_live_captions"] {
        db.conn.execute(&format!("DELETE FROM {t} WHERE meeting_id=?1"), [id])?;
    }
    Ok(())
}

// ---------------------------------------------------------------- tags

pub fn tags_of(db: &Db, id: &str) -> Vec<String> {
    db.conn
        .query_row("SELECT tags FROM web_meta WHERE meeting_id=?1", [id], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Trims, de-duplicates and stores up to 20 tags of 30 characters.
pub fn set_tags(db: &Db, id: &str, tags: &[String]) -> Result<Vec<String>> {
    let mut clean: Vec<String> =
        tags.iter().map(|t| t.trim().chars().take(30).collect::<String>()).filter(|t| !t.is_empty()).collect();
    clean.sort();
    clean.dedup();
    clean.truncate(20);
    db.conn.execute(
        "INSERT INTO web_meta(meeting_id,tags) VALUES(?1,?2) ON CONFLICT(meeting_id) DO UPDATE SET tags=excluded.tags",
        params![id, serde_json::to_string(&clean)?],
    )?;
    Ok(clean)
}

/// Every tag in use with its number of meetings, most used first.
pub fn all_tags(db: &Db) -> Result<Vec<(String, usize)>> {
    let mut st = db.conn.prepare("SELECT tags FROM web_meta WHERE tags<>'[]'")?;
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for t in st.query_map([], |r| r.get::<_, String>(0))? {
        for tag in serde_json::from_str::<Vec<String>>(&t?).unwrap_or_default() {
            *n.entry(tag).or_default() += 1;
        }
    }
    let mut v: Vec<_> = n.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(v)
}

/// Meeting ids carrying `tag`.
pub fn meetings_with_tag(db: &Db, tag: &str) -> Result<Vec<String>> {
    let mut st = db.conn.prepare("SELECT meeting_id, tags FROM web_meta WHERE tags<>'[]'")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for r in rows {
        let (id, t) = r?;
        if serde_json::from_str::<Vec<String>>(&t).unwrap_or_default().iter().any(|x| x == tag) {
            out.push(id);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- speakers

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speaker {
    /// Track the speaker was found on ("mic" / "system" / "mixed").
    pub track: String,
    pub idx: i64,
    /// Display name, also stored as `segments.speaker_id`.
    pub name: String,
    /// "male" / "female" / "" (unsure or hidden).
    pub gender: String,
    pub pitch_hz: Option<f32>,
    pub talk_ms: i64,
}

/// Replaces the speakers of one track.
pub fn save_speakers(db: &Db, id: &str, track: &str, v: &[Speaker]) -> Result<()> {
    db.conn.execute("DELETE FROM web_speakers WHERE meeting_id=?1 AND track=?2", params![id, track])?;
    for s in v {
        db.conn.execute(
            "INSERT INTO web_speakers(meeting_id,track,idx,name,gender,pitch_hz,talk_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, track, s.idx, s.name, s.gender, s.pitch_hz, s.talk_ms],
        )?;
    }
    Ok(())
}

pub fn speakers(db: &Db, id: &str) -> Result<Vec<Speaker>> {
    let mut st = db.conn.prepare("SELECT track,idx,name,gender,pitch_hz,talk_ms FROM web_speakers WHERE meeting_id=?1 ORDER BY rowid")?;
    let v = st
        .query_map([id], |r| {
            Ok(Speaker { track: r.get(0)?, idx: r.get(1)?, name: r.get(2)?, gender: r.get(3)?, pitch_hz: r.get(4)?, talk_ms: r.get(5)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Renames a speaker in the transcript and the speaker list.
pub fn rename_speaker(db: &Db, id: &str, old: &str, new: &str) -> Result<()> {
    let new = new.trim();
    anyhow::ensure!(!new.is_empty() && new.chars().count() <= 40, "name must be 1-40 characters");
    let taken: i64 = db.conn.query_row(
        "SELECT COUNT(*) FROM web_speakers WHERE meeting_id=?1 AND name=?2 AND name<>?3",
        params![id, new, old],
        |r| r.get(0),
    )?;
    anyhow::ensure!(taken == 0, "name already used by another speaker");
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("UPDATE segments SET speaker_id=?3 WHERE meeting_id=?1 AND speaker_id=?2", params![id, old, new])?;
    tx.execute("UPDATE web_speakers SET name=?3 WHERE meeting_id=?1 AND name=?2", params![id, old, new])?;
    tx.commit()?;
    Ok(())
}

/// Merges speaker `from` into `into` (one person split in two, F-15): the
/// transcript lines move over and talk times add up.
pub fn merge_speakers(db: &Db, id: &str, from: &str, into: &str) -> Result<()> {
    anyhow::ensure!(from != into, "pick two different speakers");
    let all = speakers(db, id)?;
    let find = |n: &str| all.iter().find(|s| s.name == n).ok_or_else(|| anyhow::anyhow!("speaker not found: {n}"));
    let (a, b) = (find(from)?, find(into)?);
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("UPDATE segments SET speaker_id=?3 WHERE meeting_id=?1 AND speaker_id=?2", params![id, from, into])?;
    tx.execute(
        "UPDATE web_speakers SET talk_ms=talk_ms+?4 WHERE meeting_id=?1 AND track=?2 AND idx=?3",
        params![id, b.track, b.idx, a.talk_ms],
    )?;
    for t in ["web_speakers", "speaker_matches"] {
        tx.execute(&format!("DELETE FROM {t} WHERE meeting_id=?1 AND track=?2 AND idx=?3"), params![id, a.track, a.idx])?;
    }
    tx.commit()?;
    Ok(())
}

/// Sets or clears ("") a speaker's voice label by hand.
pub fn set_speaker_gender(db: &Db, id: &str, name: &str, gender: &str) -> Result<()> {
    anyhow::ensure!(matches!(gender, "" | "male" | "female"), "gender must be male, female or empty");
    db.conn.execute("UPDATE web_speakers SET gender=?3 WHERE meeting_id=?1 AND name=?2", params![id, name, gender])?;
    Ok(())
}

pub fn set_segment_speaker(db: &Db, segment_id: i64, speaker: Option<&str>) -> Result<()> {
    db.conn.execute("UPDATE segments SET speaker_id=?2 WHERE id=?1", params![segment_id, speaker])?;
    Ok(())
}

// ---------------------------------------------------------------- translations

/// Short hash of a source text, to tell when a translation is stale.
pub fn src_hash(s: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(s.as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// Removes every translation of a meeting (e.g. re-transcribed).
pub fn clear_translations(db: &Db, id: &str) -> Result<()> {
    db.conn.execute("DELETE FROM web_translations WHERE meeting_id=?1", [id])?;
    db.conn.execute("DELETE FROM web_translation_minutes WHERE meeting_id=?1", [id])?;
    Ok(())
}

pub fn delete_translation(db: &Db, id: &str, lang: &str) -> Result<()> {
    db.conn.execute("DELETE FROM web_translations WHERE meeting_id=?1 AND lang=?2", params![id, lang])?;
    db.conn.execute("DELETE FROM web_translation_minutes WHERE meeting_id=?1 AND lang=?2", params![id, lang])?;
    Ok(())
}

/// One language's stored translation.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Translation {
    /// line_no -> (text, stale)
    pub lines: BTreeMap<i64, (String, bool)>,
    pub minutes: Option<(Minutes, bool)>,
}

pub fn translation(db: &Db, id: &str, lang: &str) -> Result<Translation> {
    let cur: BTreeMap<i64, String> = db.segments(id)?.iter().map(|s| (s.line_no, src_hash(&s.text_final))).collect();
    let mut st = db.conn.prepare("SELECT line_no,text,src_hash FROM web_translations WHERE meeting_id=?1 AND lang=?2")?;
    let lines = st
        .query_map(params![id, lang], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(n, _, _)| cur.contains_key(n))
        .map(|(n, t, h)| (n, (t, cur.get(&n) != Some(&h))))
        .collect();
    let mins_hash = db.latest_summary(id)?.map(|x| src_hash(&serde_json::to_string(&x.3).unwrap_or_default()));
    let minutes = db
        .conn
        .query_row(
            "SELECT minutes_json,src_hash FROM web_translation_minutes WHERE meeting_id=?1 AND lang=?2",
            params![id, lang],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .ok()
        .and_then(|(j, h)| serde_json::from_str::<Minutes>(&j).ok().map(|m| (m, mins_hash.as_deref() != Some(h.as_str()))));
    Ok(Translation { lines, minutes })
}

#[derive(Debug, Clone, Serialize)]
pub struct TranslationSummary {
    pub lang: String,
    pub lines: usize,
    pub stale: usize,
    pub total: usize,
    pub minutes: bool,
    pub minutes_stale: bool,
}

/// Languages with a stored translation of a meeting.
pub fn translation_summary(db: &Db, id: &str) -> Result<Vec<TranslationSummary>> {
    let langs: Vec<String> = db
        .conn
        .prepare("SELECT lang FROM web_translations WHERE meeting_id=?1 UNION SELECT lang FROM web_translation_minutes WHERE meeting_id=?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let total = db.segments(id)?.len();
    let mut out = Vec::new();
    for l in langs {
        let t = translation(db, id, &l)?;
        let stale = t.lines.values().filter(|x| x.1).count();
        out.push(TranslationSummary {
            lang: l,
            lines: t.lines.len() - stale,
            stale,
            total,
            minutes: t.minutes.is_some(),
            minutes_stale: t.minutes.as_ref().map(|m| m.1).unwrap_or(false),
        });
    }
    Ok(out)
}

/// Translation for export: line -> text (fresh and stale) and minutes.
pub fn translation_for_export(db: &Db, id: &str, lang: &str) -> Result<(BTreeMap<i64, String>, Option<Minutes>)> {
    let t = translation(db, id, lang)?;
    Ok((t.lines.into_iter().map(|(n, (x, _))| (n, x)).collect(), t.minutes.map(|m| m.0)))
}

/// Bytes of stored translations of a meeting.
pub fn translations_size(db: &Db, id: &str) -> u64 {
    db.conn
        .query_row(
            "SELECT COALESCE((SELECT SUM(LENGTH(CAST(text AS BLOB))) FROM web_translations WHERE meeting_id=?1),0)
                  + COALESCE((SELECT SUM(LENGTH(CAST(minutes_json AS BLOB))) FROM web_translation_minutes WHERE meeting_id=?1),0)",
            [id],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as u64
}

/// Translates the lines that are missing or stale, then the minutes if any.
/// Each batch is stored as it finishes, so a failure keeps the finished part
/// and the next run only fills in the rest. `progress(done, total)`.
pub async fn run_translation(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    model: &str,
    id: &str,
    lang: &str,
    progress: &(dyn Fn(usize, usize) + Send + Sync),
) -> Result<Usage> {
    let (all, summary, have) = {
        let d = db.lock().unwrap();
        (d.segments(id)?, d.latest_summary(id)?, translation(&d, id, lang)?)
    };
    let todo: Vec<Segment> = all.iter().filter(|s| !matches!(have.lines.get(&s.line_no), Some((_, false)))).cloned().collect();
    let hashes: BTreeMap<i64, String> = all.iter().map(|s| (s.line_no, src_hash(&s.text_final))).collect();
    let total = todo.len() + 1;
    progress(0, total);
    let mut on_batch = |lines: &BTreeMap<i64, String>, done: usize, _: usize| -> Result<()> {
        let d = db.lock().unwrap();
        for (n, t) in lines {
            d.conn.execute(
                "INSERT INTO web_translations(meeting_id,lang,line_no,text,src_hash) VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(meeting_id,lang,line_no) DO UPDATE SET text=excluded.text, src_hash=excluded.src_hash",
                params![id, lang, n, t, hashes.get(n).cloned().unwrap_or_default()],
            )?;
        }
        drop(d);
        progress(done, total);
        Ok(())
    };
    let mut usage = Usage::default();
    if !todo.is_empty() {
        usage += tr::translate_segments(client, model, lang, &all, &todo, &mut on_batch).await?;
    }
    if let Some((_, _, _, m)) = summary {
        if !matches!(have.minutes, Some((_, false))) {
            let (t, u) = tr::translate_minutes(client, model, lang, &m).await?;
            usage += u;
            let h = src_hash(&serde_json::to_string(&m)?);
            db.lock().unwrap().conn.execute(
                "INSERT INTO web_translation_minutes(meeting_id,lang,minutes_json,src_hash,model,created_at) VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(meeting_id,lang) DO UPDATE SET minutes_json=excluded.minutes_json, src_hash=excluded.src_hash,
                 model=excluded.model, created_at=excluded.created_at",
                params![id, lang, serde_json::to_string(&t)?, h, model, chrono::Utc::now().timestamp_millis()],
            )?;
        }
    }
    progress(total, total);
    Ok(usage)
}

// ---------------------------------------------------------------- live captions

/// One caption shown during recording, kept only if the person ticked
/// live captions before recording (PRD 5.8 T6).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Caption {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    #[serde(default)]
    pub translation: String,
}

/// Appends captions. For a local-only meeting translations are dropped.
pub fn save_captions(conn: &Connection, id: &str, lang: &str, first_seq: i64, caps: &[Caption], local_only: bool) -> Result<usize> {
    let lang: String = lang.chars().take(16).collect();
    for (i, c) in caps.iter().enumerate() {
        conn.execute(
            "INSERT OR REPLACE INTO web_live_captions(meeting_id,seq,start_ms,end_ms,text,translation,lang) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                id,
                first_seq + i as i64,
                c.start_ms.max(0),
                c.end_ms.max(0),
                c.text.chars().take(2000).collect::<String>(),
                if local_only { String::new() } else { c.translation.chars().take(4000).collect::<String>() },
                lang
            ],
        )?;
    }
    Ok(caps.len())
}

/// Sets the translation of one stored caption.
pub fn set_caption_translation(conn: &Connection, id: &str, seq: i64, translation: &str) -> Result<()> {
    conn.execute(
        "UPDATE web_live_captions SET translation=?3 WHERE meeting_id=?1 AND seq=?2",
        params![id, seq, translation.chars().take(4000).collect::<String>()],
    )?;
    Ok(())
}

/// (target language, captions in order).
pub fn captions(conn: &Connection, id: &str) -> Result<(String, Vec<Caption>)> {
    let mut st = conn.prepare("SELECT start_ms,end_ms,text,translation,lang FROM web_live_captions WHERE meeting_id=?1 ORDER BY seq")?;
    let mut lang = String::new();
    let mut out = Vec::new();
    for r in st.query_map([id], |r| {
        Ok((Caption { start_ms: r.get(0)?, end_ms: r.get(1)?, text: r.get(2)?, translation: r.get(3)? }, r.get::<_, String>(4)?))
    })? {
        let (c, l) = r?;
        lang = l;
        out.push(c);
    }
    Ok((lang, out))
}

pub fn captions_size(conn: &Connection, id: &str) -> u64 {
    conn.query_row(
        "SELECT COALESCE(SUM(LENGTH(CAST(text AS BLOB))+LENGTH(CAST(translation AS BLOB))),0) FROM web_live_captions WHERE meeting_id=?1",
        [id],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0) as u64
}

/// Captions as text: "[mm:ss] text" and, if any, the translation below.
pub fn captions_txt(caps: &[Caption]) -> String {
    let mut s = String::new();
    for c in caps {
        let t = c.start_ms / 1000;
        s.push_str(&format!("[{:02}:{:02}] {}\n", t / 60, t % 60, c.text));
        if !c.translation.is_empty() {
            s.push_str(&format!("        {}\n", c.translation));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::sample_meeting;

    fn db() -> Db {
        let d = Db::open_in_memory().unwrap();
        ensure_schema(&d).unwrap();
        ensure_schema(&d).unwrap(); // idempotent
        d
    }

    fn with_lines(d: &mut Db) -> crate::model::Meeting {
        let m = sample_meeting(d);
        for (i, t) in ["第一句", "第二句"].iter().enumerate() {
            d.insert_segment(&Segment {
                id: 0,
                meeting_id: m.id.clone(),
                line_no: 0,
                track_kind: crate::model::TrackKind::System,
                speaker_id: None,
                start_ms: i as i64 * 1000,
                end_ms: i as i64 * 1000 + 900,
                lang: "zh".into(),
                text_raw: t.to_string(),
                text_final: t.to_string(),
                asr_engine: "test".into(),
            })
            .unwrap();
        }
        d.renumber_lines(&m.id).unwrap();
        m
    }

    #[test]
    fn tags_are_cleaned_and_counted() {
        let d = db();
        let m = sample_meeting(&d);
        let t = set_tags(&d, &m.id, &[" 项目A ".into(), "项目A".into(), "".into(), "周会".into()]).unwrap();
        assert_eq!(t, vec!["周会".to_string(), "项目A".to_string()]);
        assert_eq!(tags_of(&d, &m.id), t);
        assert_eq!(all_tags(&d).unwrap(), vec![("周会".into(), 1), ("项目A".into(), 1)]);
        assert_eq!(meetings_with_tag(&d, "周会").unwrap(), vec![m.id.clone()]);
        delete_meeting(&d, &m.id).unwrap();
        assert!(tags_of(&d, &m.id).is_empty());
    }

    #[test]
    fn speakers_rename_updates_transcript() {
        let mut d = db();
        let m = with_lines(&mut d);
        let seg = d.segments(&m.id).unwrap()[0].clone();
        set_segment_speaker(&d, seg.id, Some("对方1")).unwrap();
        let s = Speaker { track: "system".into(), idx: 0, name: "对方1".into(), gender: "female".into(), pitch_hz: Some(210.0), talk_ms: 5000 };
        save_speakers(&d, &m.id, "system", &[s.clone()]).unwrap();
        rename_speaker(&d, &m.id, "对方1", "王经理").unwrap();
        assert_eq!(d.segments(&m.id).unwrap()[0].speaker_id.as_deref(), Some("王经理"));
        assert_eq!(speakers(&d, &m.id).unwrap()[0].name, "王经理");
        set_speaker_gender(&d, &m.id, "王经理", "").unwrap();
        assert_eq!(speakers(&d, &m.id).unwrap()[0].gender, "");
        assert!(set_speaker_gender(&d, &m.id, "王经理", "x").is_err());
    }

    #[test]
    fn merging_speakers_moves_lines_and_adds_talk_time() {
        let mut d = db();
        let m = with_lines(&mut d);
        let segs = d.segments(&m.id).unwrap();
        let mk = |idx: i64, talk_ms| Speaker { track: "system".into(), idx, name: format!("对方{}", idx + 1), gender: String::new(), pitch_hz: None, talk_ms };
        save_speakers(&d, &m.id, "system", &[mk(0, 3000), mk(1, 2000)]).unwrap();
        for (s, n) in segs.iter().zip(["对方1", "对方2"]) {
            set_segment_speaker(&d, s.id, Some(n)).unwrap();
        }
        assert!(merge_speakers(&d, &m.id, "对方1", "对方1").is_err());
        assert!(merge_speakers(&d, &m.id, "对方9", "对方1").is_err());
        merge_speakers(&d, &m.id, "对方2", "对方1").unwrap();
        assert!(d.segments(&m.id).unwrap().iter().all(|s| s.speaker_id.as_deref() == Some("对方1")));
        let left = speakers(&d, &m.id).unwrap();
        assert_eq!((left.len(), left[0].talk_ms), (1, 5000));
    }

    #[test]
    fn captions_roundtrip_and_local_only_drops_translation() {
        let d = db();
        let caps = vec![Caption { start_ms: 61_000, end_ms: 63_000, text: "你好".into(), translation: "Hello".into() }];
        save_captions(&d.conn, "m1", "en", 0, &caps, true).unwrap();
        let (lang, got) = captions(&d.conn, "m1").unwrap();
        assert_eq!(lang, "en");
        assert_eq!(got[0].translation, "");
        set_caption_translation(&d.conn, "m1", 0, "Hi").unwrap();
        assert!(captions_txt(&captions(&d.conn, "m1").unwrap().1).contains("[01:01] 你好\n        Hi"));
    }

    #[tokio::test]
    async fn translation_is_stored_and_goes_stale() {
        let mut d = db();
        let m = with_lines(&mut d);
        let segs = d.segments(&m.id).unwrap();
        let reply = {
            let lines: serde_json::Map<String, serde_json::Value> =
                segs.iter().map(|s| (crate::model::fmt_line_no(s.line_no), serde_json::json!("EN"))).collect();
            serde_json::json!({ "lines": lines }).to_string()
        };
        let client = crate::llm::mock::MockLlm::new(vec![reply.as_str()]);
        let db = Mutex::new(d);
        run_translation(&db, &client, "m", &m.id, "en", &|_, _| {}).await.unwrap();
        let d = db.lock().unwrap();
        let s = translation_summary(&d, &m.id).unwrap();
        assert_eq!((s[0].lines, s[0].stale), (segs.len(), 0));
        d.set_segment_final(segs[0].id, "改过的").unwrap();
        assert_eq!(translation_summary(&d, &m.id).unwrap()[0].stale, 1);
    }
}

//! Cross-meeting speaker recognition (product PRD 5.13 V1, F-19).
//!
//! A voiceprint is stored only after the person asks to remember someone and
//! confirms consent. It is AES-256-GCM encrypted with a key kept in the OS
//! keychain, never uploaded or exported. Computing the embedding is the
//! caller's job (mra-asr); this module seals, stores and matches.

use crate::db::Db;
use crate::store::{self, Speaker};
pub use crate::sealed::{new_key, Key};
use anyhow::{ensure, Result};
use rusqlite::params;
use serde::Serialize;

/// Lowest cosine similarity accepted as the same person. On ERes2Net
/// (examples/voiceprint.rs, 4 speakers) one person's clips scored 0.47-0.78,
/// longer samples 0.80, and different people up to 0.23; a stretch where two
/// people were mixed up reached 0.50. A wrong name is worse than none.
pub const MIN_SCORE: f32 = 0.50;
/// How far the best person must be ahead of the second best.
pub const MIN_MARGIN: f32 = 0.10;

/// A stored person as shown in the UI: never the voiceprint itself.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub talk_ms: i64,
    pub created_at: i64,
}

fn seal(key: &Key, id: &str, v: &[f32]) -> Result<Vec<u8>> {
    let plain: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    crate::sealed::seal(key, id, &plain)
}

fn open(key: &Key, id: &str, sealed: &[u8]) -> Result<Vec<f32>> {
    let plain = crate::sealed::open(key, id, sealed)?;
    Ok(plain.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Stores a person's voice; the same name replaces the earlier voiceprint.
/// `model` names the embedding model, since vectors of two models don't compare.
pub fn save(db: &Db, key: &Key, name: &str, model: &str, embedding: &[f32], talk_ms: i64) -> Result<Known> {
    let name = name.trim();
    ensure!(!name.is_empty() && name.chars().count() <= 40, "name must be 1-40 characters");
    ensure!(!embedding.is_empty(), "empty voiceprint");
    let k = Known { id: uuid::Uuid::new_v4().to_string(), name: name.into(), talk_ms, created_at: chrono::Utc::now().timestamp_millis() };
    let sealed = seal(key, &k.id, embedding)?;
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("DELETE FROM speaker_matches WHERE voiceprint_id IN (SELECT id FROM voiceprints WHERE name=?1)", [name])?;
    tx.execute("DELETE FROM voiceprints WHERE name=?1", [name])?;
    tx.execute(
        "INSERT INTO voiceprints(id,name,model,sealed,talk_ms,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![k.id, k.name, model, sealed, k.talk_ms, k.created_at],
    )?;
    tx.commit()?;
    Ok(k)
}

pub fn list(db: &Db) -> Result<Vec<Known>> {
    let mut st = db.conn.prepare("SELECT id,name,talk_ms,created_at FROM voiceprints ORDER BY name")?;
    let v = st
        .query_map([], |r| Ok(Known { id: r.get(0)?, name: r.get(1)?, talk_ms: r.get(2)?, created_at: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Deletes one person's voiceprint, or all with None. Names already shown in
/// meetings stay; only the "recognised automatically" marks go.
pub fn delete(db: &Db, id: Option<&str>) -> Result<usize> {
    // secure_delete overwrites the freed pages, so the biometric data is gone.
    db.conn.execute_batch("PRAGMA secure_delete = ON")?;
    let n = match id {
        Some(id) => {
            db.conn.execute("DELETE FROM speaker_matches WHERE voiceprint_id=?1", [id])?;
            db.conn.execute("DELETE FROM voiceprints WHERE id=?1", [id])?
        }
        None => {
            db.conn.execute("DELETE FROM speaker_matches", [])?;
            db.conn.execute("DELETE FROM voiceprints", [])?
        }
    };
    // The write-ahead log still holds the old pages until it is truncated.
    db.conn.execute_batch("PRAGMA secure_delete = OFF; PRAGMA wal_checkpoint(TRUNCATE);")?;
    Ok(n)
}

/// Decrypted voices of one embedding model. Entries that cannot be decrypted
/// (keychain entry lost) are skipped.
pub fn load(db: &Db, key: &Key, model: &str) -> Result<Vec<(Known, Vec<f32>)>> {
    let mut st = db.conn.prepare("SELECT id,name,talk_ms,created_at,sealed FROM voiceprints WHERE model=?1")?;
    let rows = st
        .query_map([model], |r| {
            Ok((Known { id: r.get(0)?, name: r.get(1)?, talk_ms: r.get(2)?, created_at: r.get(3)? }, r.get::<_, Vec<u8>>(4)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(k, s)| match open(key, &k.id, &s) {
            Ok(v) => Some((k, v)),
            Err(e) => {
                tracing::warn!("voiceprint {} skipped: {e:#}", k.id);
                None
            }
        })
        .collect())
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (n(a) * n(b)).max(1e-9)
}

/// Matches a meeting's speakers to known voices: (speaker, voice, score).
/// The score must pass MIN_SCORE and lead the second-best voice by
/// MIN_MARGIN; each voice goes to at most one speaker, the closest one.
pub fn match_speakers(speakers: &[Vec<f32>], known: &[Vec<f32>]) -> Vec<(usize, usize, f32)> {
    let mut hits: Vec<(usize, usize, f32)> = speakers
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let mut sc: Vec<(usize, f32)> = known.iter().enumerate().map(|(k, v)| (k, cosine(s, v))).collect();
            sc.sort_by(|a, b| b.1.total_cmp(&a.1));
            let (k, best) = *sc.first()?;
            let second = sc.get(1).map_or(-1.0, |x| x.1);
            (best >= MIN_SCORE && best - second >= MIN_MARGIN).then_some((i, k, best))
        })
        .collect();
    hits.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut used = std::collections::HashSet::new();
    hits.retain(|h| used.insert(h.1));
    hits.sort_by_key(|h| h.0);
    hits
}

/// Marks a speaker as recognised automatically.
pub fn save_match(db: &Db, meeting_id: &str, track: &str, idx: i64, voice_id: &str, score: f32) -> Result<()> {
    db.conn.execute(
        "INSERT OR REPLACE INTO speaker_matches(meeting_id,track,idx,voiceprint_id,score) VALUES(?1,?2,?3,?4,?5)",
        params![meeting_id, track, idx, voice_id, score],
    )?;
    Ok(())
}

/// Speakers of a meeting recognised automatically: (track, idx, score).
pub fn matches(db: &Db, meeting_id: &str) -> Result<Vec<(String, i64, f32)>> {
    let mut st = db.conn.prepare("SELECT track,idx,score FROM speaker_matches WHERE meeting_id=?1")?;
    let v = st.query_map([meeting_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Clears the automatic mark of a speaker the person renamed or confirmed.
pub fn clear_match(db: &Db, meeting_id: &str, track: &str, idx: i64) -> Result<()> {
    db.conn.execute("DELETE FROM speaker_matches WHERE meeting_id=?1 AND track=?2 AND idx=?3", params![meeting_id, track, idx])?;
    Ok(())
}

/// Names the meeting's speakers that match a known voice; returns how many.
pub fn apply(db: &Db, id: &str, known: &[(Known, Vec<f32>)], found: &[(Speaker, Vec<f32>)]) -> Result<usize> {
    let speakers: Vec<Vec<f32>> = found.iter().map(|f| f.1.clone()).collect();
    let voices: Vec<Vec<f32>> = known.iter().map(|k| k.1.clone()).collect();
    let mut n = 0;
    for (s, k, score) in match_speakers(&speakers, &voices) {
        let (sp, who) = (&found[s].0, &known[k].0);
        // Fails if someone in this meeting already has the name; then it stays as it is.
        if store::rename_speaker(db, id, &sp.name, &who.name).is_ok() {
            save_match(db, id, &sp.track, sp.idx, &who.id, score)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Forgets earlier recognition results of a meeting; speakers are numbered anew.
pub fn reset_matches(db: &Db, meeting_id: &str) -> Result<()> {
    db.conn.execute("DELETE FROM speaker_matches WHERE meeting_id=?1", [meeting_id])?;
    Ok(())
}

/// Speakers of a meeting named automatically: name -> score.
pub fn matched_names(db: &Db, meeting_id: &str) -> Result<std::collections::BTreeMap<String, f32>> {
    let sp = store::speakers(db, meeting_id)?;
    Ok(matches(db, meeting_id)?
        .into_iter()
        .filter_map(|(t, i, score)| Some((sp.iter().find(|s| s.track == t && s.idx == i)?.name.clone(), score)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_encrypted_and_only_readable_with_the_key() {
        let db = Db::open_in_memory().unwrap();
        let key = new_key();
        let v = vec![0.25f32; 192];
        let k = save(&db, &key, " 王经理 ", "m", &v, 9000).unwrap();
        let raw: Vec<u8> = db.conn.query_row("SELECT sealed FROM voiceprints", [], |r| r.get(0)).unwrap();
        assert!(!raw.windows(8).any(|w| w == [0.25f32.to_le_bytes(), 0.25f32.to_le_bytes()].concat()));
        assert_eq!(load(&db, &key, "m").unwrap(), vec![(k.clone(), v.clone())]);
        assert!(load(&db, &new_key(), "m").unwrap().is_empty());
        assert!(load(&db, &key, "other-model").unwrap().is_empty());
        // Same name replaces; deleting leaves nothing.
        save_match(&db, "m1", "system", 0, &k.id, 0.8).unwrap();
        save(&db, &key, "王经理", "m", &v, 9000).unwrap();
        assert_eq!(list(&db).unwrap().len(), 1);
        assert!(matches(&db, "m1").unwrap().is_empty());
        save(&db, &key, "李工", "m", &v, 9000).unwrap();
        let id = list(&db).unwrap()[0].id.clone();
        assert_eq!(delete(&db, Some(&id)).unwrap(), 1);
        assert_eq!(delete(&db, None).unwrap(), 1);
        assert!(list(&db).unwrap().is_empty());
    }

    #[test]
    fn needs_a_high_score_and_a_clear_lead() {
        let known = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]];
        // Clear match; stranger; halfway between both.
        assert_eq!(match_speakers(&[vec![0.9, 0.1, 0.1]], &known).len(), 1);
        assert!(match_speakers(&[vec![0.1, 0.1, 1.0]], &known).is_empty());
        assert!(match_speakers(&[vec![0.7, 0.68, 0.0]], &known).is_empty());
        // Two speakers close to one voice: only the closest gets the name.
        let m = match_speakers(&[vec![0.8, 0.0, 0.4], vec![1.0, 0.0, 0.0]], &known);
        assert_eq!(m.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(1, 0)]);
    }
}

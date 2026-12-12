//! Storage accounting: how much space each meeting takes, split into audio,
//! transcript, minutes and every export format. Shared by the desktop app and
//! the self-hosted web server.

use crate::db::Db;
use crate::export;
use crate::model::*;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Bytes per meeting. Text sizes are UTF-8 bytes as stored; export sizes are
/// the size the file would have if exported now (computed on demand).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MeetingStorage {
    /// Audio files on disk, by track kind ("mic" / "system"); missing files count 0.
    pub audio: Vec<TrackSize>,
    pub audio_total: u64,
    /// Final transcript text plus the raw ASR text kept for undo.
    pub transcript: u64,
    /// All stored minutes versions (JSON).
    pub minutes: u64,
    /// Corrections history.
    pub corrections: u64,
    pub exports: Option<ExportSizes>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TrackSize {
    pub kind: String,
    pub path: String,
    pub codec: String,
    pub bytes: u64,
    pub exists: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ExportSizes {
    pub md: u64,
    pub txt: u64,
    pub docx: u64,
}

impl MeetingStorage {
    /// Everything this meeting keeps on disk / in the database.
    pub fn total(&self) -> u64 {
        self.audio_total + self.transcript + self.minutes + self.corrections
    }
}

pub fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Recursive size of a directory (0 if missing). Symlinks are not followed.
pub fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(path) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Database file plus its WAL / SHM side files.
pub fn sqlite_size(db_path: &Path) -> u64 {
    let mut n = file_size(db_path);
    for ext in ["-wal", "-shm"] {
        let mut p = db_path.as_os_str().to_owned();
        p.push(ext);
        n += file_size(Path::new(&p));
    }
    n
}

/// Sizes for one meeting. `with_exports` renders md/txt/docx in memory to
/// measure them (a few ms for a 1-hour meeting; use it for detail views).
pub fn meeting_storage(db: &Db, meeting_id: &str, ui: UiLang, with_exports: bool) -> Result<MeetingStorage> {
    let mut st = db.conn.prepare("SELECT kind,file_path,codec FROM tracks WHERE meeting_id=?1 ORDER BY id")?;
    let audio: Vec<TrackSize> = st
        .query_map([meeting_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|(kind, path, codec)| {
            let p = Path::new(&path);
            TrackSize { exists: p.is_file(), bytes: file_size(p), kind, path, codec }
        })
        .collect();
    let audio_total = audio.iter().map(|t| t.bytes).sum();
    let q = |sql: &str| -> Result<u64> { Ok(db.conn.query_row(sql, [meeting_id], |r| r.get::<_, i64>(0))?.max(0) as u64) };
    let transcript = q("SELECT COALESCE(SUM(LENGTH(CAST(text_final AS BLOB)) + LENGTH(CAST(text_raw AS BLOB))),0) FROM segments WHERE meeting_id=?1")?;
    let minutes = q("SELECT COALESCE(SUM(LENGTH(CAST(json AS BLOB))),0) FROM summaries WHERE meeting_id=?1")?;
    let corrections = q(
        "SELECT COALESCE(SUM(LENGTH(CAST(c.from_text AS BLOB)) + LENGTH(CAST(c.to_text AS BLOB))),0)
         FROM corrections c JOIN segments s ON s.id=c.segment_id WHERE s.meeting_id=?1",
    )?;
    let exports = if with_exports { Some(export_sizes(db, meeting_id, ui)?) } else { None };
    Ok(MeetingStorage { audio, audio_total, transcript, minutes, corrections, exports })
}

pub fn export_sizes(db: &Db, meeting_id: &str, ui: UiLang) -> Result<ExportSizes> {
    let Some(m) = db.get_meeting(meeting_id)? else { return Ok(ExportSizes::default()) };
    let segs = db.segments(meeting_id)?;
    let mins = db.latest_summary(meeting_id)?.map(|x| x.3).unwrap_or_default();
    let md = export::minutes_markdown(&m, &mins, ui)?.len() as u64 + export::transcript_text(&segs, ui).len() as u64;
    let txt = export::transcript_text(&segs, ui).len() as u64;
    let docx = export::minutes_docx(&m, &mins, &segs, ui)?.len() as u64;
    Ok(ExportSizes { md, txt, docx })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        let db = Db::open_in_memory().unwrap();
        let m = Meeting {
            id: "m1".into(),
            title: "评审".into(),
            started_at: 0,
            duration_ms: 1000,
            domain_id: None,
            template_id: None,
            cloud_policy: CloudPolicy::LocalOnly,
            status: MeetingStatus::Done,
            folder: String::new(),
        };
        db.insert_meeting(&m).unwrap();
        db.insert_segment(&Segment {
            id: 0,
            meeting_id: "m1".into(),
            line_no: 0,
            track_kind: TrackKind::Mic,
            speaker_id: None,
            start_ms: 0,
            end_ms: 1000,
            lang: "zh".into(),
            text_raw: "你好".into(),
            text_final: "你好".into(),
            asr_engine: "t".into(),
        })
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("mic.ogg");
        std::fs::write(&f, vec![0u8; 1234]).unwrap();
        db.add_track(&m.id, TrackKind::Mic, f.to_str().unwrap(), "opus", 16000).unwrap();
        db.add_track(&m.id, TrackKind::System, "/nonexistent.ogg", "opus", 16000).unwrap();
        let s = meeting_storage(&db, &m.id, UiLang::Zh, true).unwrap();
        assert_eq!(s.audio_total, 1234);
        assert!(!s.audio[1].exists);
        assert!(s.transcript > 0);
        let e = s.exports.unwrap();
        assert!(e.docx > e.txt && e.md > 0);
        assert_eq!(dir_size(dir.path()), 1234);
    }
}

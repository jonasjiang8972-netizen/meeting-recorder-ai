//! SQLite storage (architecture PRD section 6). One meeting = one `meetings`
//! row + one folder on disk. Transcript and minutes are indexed with FTS5.

use crate::model::*;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct Db {
    pub conn: Connection,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS meetings (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    domain_id TEXT,
    template_id TEXT,
    cloud_policy TEXT NOT NULL DEFAULT 'local_only',
    status TEXT NOT NULL,
    folder TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_meetings_started ON meetings(started_at DESC);

CREATE TABLE IF NOT EXISTS tracks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    file_path TEXT NOT NULL,
    codec TEXT NOT NULL,
    sample_rate INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    line_no INTEGER NOT NULL,
    track_kind TEXT NOT NULL,
    speaker_id TEXT,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    lang TEXT NOT NULL DEFAULT '',
    text_raw TEXT NOT NULL,
    text_final TEXT NOT NULL,
    asr_engine TEXT NOT NULL DEFAULT '',
    UNIQUE(meeting_id, line_no)
);

CREATE TABLE IF NOT EXISTS corrections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    segment_id INTEGER NOT NULL REFERENCES segments(id) ON DELETE CASCADE,
    from_text TEXT NOT NULL,
    to_text TEXT NOT NULL,
    source TEXT NOT NULL,
    term_id TEXT,
    status TEXT NOT NULL DEFAULT 'applied'
);

CREATE TABLE IF NOT EXISTS summaries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS action_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    task TEXT NOT NULL,
    owner TEXT NOT NULL,
    due_date TEXT NOT NULL DEFAULT '',
    evidence_lines TEXT NOT NULL,
    done INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS domains (
    id TEXT PRIMARY KEY,
    name_zh TEXT NOT NULL,
    name_ja TEXT NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS terms (
    id TEXT PRIMARY KEY,
    domain_id TEXT NOT NULL,
    term TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    lang TEXT NOT NULL DEFAULT '',
    weight REAL NOT NULL DEFAULT 1.0,
    note TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT 'import',
    source_url TEXT NOT NULL DEFAULT '',
    from_meeting_id TEXT
);
CREATE INDEX IF NOT EXISTS idx_terms_domain ON terms(domain_id);

CREATE TABLE IF NOT EXISTS templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    lang TEXT NOT NULL,
    prompt TEXT NOT NULL,
    output_schema_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    base_url TEXT NOT NULL,
    keychain_ref TEXT NOT NULL,
    refine_model TEXT NOT NULL,
    summary_model TEXT NOT NULL,
    caps_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS jobs (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    stage TEXT NOT NULL,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    tokens_in INTEGER NOT NULL DEFAULT 0,
    tokens_out INTEGER NOT NULL DEFAULT 0,
    cost_usd REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (meeting_id, stage)
);

CREATE TABLE IF NOT EXISTS chunk_jobs (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    stage TEXT NOT NULL,
    chunk_index INTEGER NOT NULL,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    result_json TEXT,
    tokens_in INTEGER NOT NULL DEFAULT 0,
    tokens_out INTEGER NOT NULL DEFAULT 0,
    cost_usd REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (meeting_id, stage, chunk_index)
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(
    meeting_id UNINDEXED, kind UNINDEXED, body, tokenize = 'trigram'
);
"#;

/// Current database schema version. Bump it and append a step to `MIGRATIONS`
/// whenever a release changes the schema; never edit a shipped step.
pub const SCHEMA_VERSION: i64 = 4;

/// Migration steps; `MIGRATIONS[i]` takes the schema from version `i` to `i + 1`.
/// Step 0 is the MVP schema, which `SCHEMA` already creates.
const MIGRATIONS: &[&str] = &[
    "",
    // v2: AI processing module and usage ledger (product PRD 5.9).
    r#"
CREATE TABLE IF NOT EXISTS ai_templates (
    id TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS ai_outputs (
    meeting_id TEXT NOT NULL,
    section TEXT NOT NULL,
    template_id TEXT NOT NULL,
    json TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    src_hash TEXT NOT NULL,
    edited INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (meeting_id, section)
);
CREATE TABLE IF NOT EXISTS llm_usage (
    id INTEGER PRIMARY KEY,
    ts INTEGER NOT NULL,
    meeting_id TEXT,
    meeting_deleted INTEGER NOT NULL DEFAULT 0,
    feature TEXT NOT NULL,
    provider TEXT NOT NULL DEFAULT '',
    model TEXT NOT NULL DEFAULT '',
    tokens_in INTEGER NOT NULL DEFAULT 0,
    tokens_out INTEGER NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    est_in INTEGER NOT NULL DEFAULT 0,
    ms INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS llm_usage_ts ON llm_usage(ts);
CREATE INDEX IF NOT EXISTS llm_usage_meeting ON llm_usage(meeting_id);
CREATE TABLE IF NOT EXISTS model_prices (
    model TEXT PRIMARY KEY,
    input REAL NOT NULL,
    output REAL NOT NULL,
    currency TEXT NOT NULL
);
INSERT INTO llm_usage(ts,meeting_id,feature,tokens_in,tokens_out,cost,currency)
    SELECT COALESCE((SELECT started_at FROM meetings m WHERE m.id=c.meeting_id),0), c.meeting_id, 'legacy',
           SUM(c.tokens_in), SUM(c.tokens_out), SUM(c.cost_usd), 'USD'
    FROM chunk_jobs c GROUP BY c.meeting_id HAVING SUM(c.tokens_in)+SUM(c.tokens_out)>0
"#,
    // v3: Q&A and cross-meeting summaries (product PRD 5.10).
    r#"
CREATE TABLE IF NOT EXISTS ai_qa (
    id INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    question TEXT NOT NULL,
    json TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS ai_qa_meeting ON ai_qa(meeting_id);
CREATE TABLE IF NOT EXISTS ai_cross (
    key TEXT PRIMARY KEY,
    members TEXT NOT NULL,
    member_hash TEXT NOT NULL,
    json TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
)
"#,
    // v4: known voices, push history and audio cleanup (product PRD 5.13).
    r#"
CREATE TABLE IF NOT EXISTS voiceprints (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    model TEXT NOT NULL,
    sealed BLOB NOT NULL,
    talk_ms INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS speaker_matches (
    meeting_id TEXT NOT NULL,
    track TEXT NOT NULL,
    idx INTEGER NOT NULL,
    voiceprint_id TEXT NOT NULL,
    score REAL NOT NULL,
    PRIMARY KEY (meeting_id, track, idx)
);
CREATE TABLE IF NOT EXISTS push_log (
    id INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    error TEXT NOT NULL DEFAULT '',
    payload TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS push_log_meeting ON push_log(meeting_id);
CREATE TABLE IF NOT EXISTS cleanup_log (
    id INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    title TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    created_at INTEGER NOT NULL
)
"#,
];

fn migrate(conn: &Connection) -> Result<()> {
    let mut v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    while v < SCHEMA_VERSION {
        let step = MIGRATIONS[v as usize];
        conn.execute_batch(&format!(
            "BEGIN; {step}; PRAGMA user_version = {next}; COMMIT;",
            next = v + 1
        ))
        .with_context(|| format!("migrate database schema v{v} -> v{}", v + 1))?;
        v += 1;
    }
    Ok(())
}

/// Copies `meetings.db` to `backups/meetings-v{N}-{timestamp}.db` next to it.
fn backup_before_migration(path: &Path, from_version: i64) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new(".")).join("backups");
    std::fs::create_dir_all(&dir)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("db");
    let ts = chrono::Utc::now().format("%Y%m%d%H%M%S");
    let dest = dir.join(format!("{stem}-v{from_version}-{ts}.db"));
    let conn = Connection::open(path)?;
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])
        .with_context(|| format!("back up database to {}", dest.display()))?;
    Ok(())
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        // Before an app update migrates an existing database, keep a copy of it
        // so the person's data survives even a failed migration.
        if path.exists() {
            let probe = Connection::open(path).with_context(|| format!("open db {}", path.display()))?;
            let v: i64 = probe.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            drop(probe);
            if v < SCHEMA_VERSION {
                backup_before_migration(path, v)?;
            } else if v > SCHEMA_VERSION {
                anyhow::bail!(
                    "database schema v{v} is newer than this app supports (v{SCHEMA_VERSION}); \
                     install the newer version again"
                );
            }
        }
        let conn = Connection::open(path).with_context(|| format!("open db {}", path.display()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    /// Schema version of the open database (`PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    // ---------- settings ----------
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0))
            .optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- meetings ----------
    pub fn insert_meeting(&self, m: &Meeting) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meetings(id,title,started_at,duration_ms,domain_id,template_id,cloud_policy,status,folder)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                m.id,
                m.title,
                m.started_at,
                m.duration_ms,
                m.domain_id,
                m.template_id,
                m.cloud_policy.as_str(),
                m.status.as_str(),
                m.folder
            ],
        )?;
        Ok(())
    }

    fn row_to_meeting(r: &rusqlite::Row) -> rusqlite::Result<Meeting> {
        Ok(Meeting {
            id: r.get(0)?,
            title: r.get(1)?,
            started_at: r.get(2)?,
            duration_ms: r.get(3)?,
            domain_id: r.get(4)?,
            template_id: r.get(5)?,
            cloud_policy: CloudPolicy::parse(&r.get::<_, String>(6)?),
            status: MeetingStatus::parse(&r.get::<_, String>(7)?),
            folder: r.get(8)?,
        })
    }

    pub fn get_meeting(&self, id: &str) -> Result<Option<Meeting>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id,title,started_at,duration_ms,domain_id,template_id,cloud_policy,status,folder FROM meetings WHERE id=?1",
                [id],
                Self::row_to_meeting,
            )
            .optional()?)
    }

    /// Newest first (F-44).
    pub fn list_meetings(&self, limit: i64, offset: i64) -> Result<Vec<Meeting>> {
        let mut st = self.conn.prepare(
            "SELECT id,title,started_at,duration_ms,domain_id,template_id,cloud_policy,status,folder
             FROM meetings ORDER BY started_at DESC LIMIT ?1 OFFSET ?2",
        )?;
        let rows = st.query_map(params![limit, offset], Self::row_to_meeting)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn update_meeting_status(&self, id: &str, status: MeetingStatus) -> Result<()> {
        self.conn
            .execute("UPDATE meetings SET status=?2 WHERE id=?1", params![id, status.as_str()])?;
        Ok(())
    }

    pub fn update_meeting(&self, m: &Meeting) -> Result<()> {
        self.conn.execute(
            "UPDATE meetings SET title=?2,duration_ms=?3,domain_id=?4,template_id=?5,cloud_policy=?6,status=?7 WHERE id=?1",
            params![
                m.id,
                m.title,
                m.duration_ms,
                m.domain_id,
                m.template_id,
                m.cloud_policy.as_str(),
                m.status.as_str()
            ],
        )?;
        Ok(())
    }

    /// F-46: removes every row; the caller deletes the folder on disk.
    pub fn delete_meeting(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM fts WHERE meeting_id=?1", [id])?;
        self.conn.execute("DELETE FROM ai_outputs WHERE meeting_id=?1", [id])?;
        self.conn.execute("DELETE FROM ai_qa WHERE meeting_id=?1", [id])?;
        self.conn.execute("DELETE FROM speaker_matches WHERE meeting_id=?1", [id])?;
        self.conn.execute("DELETE FROM push_log WHERE meeting_id=?1", [id])?;
        // The usage ledger keeps its rows so totals never shrink.
        self.conn.execute("UPDATE llm_usage SET meeting_deleted=1 WHERE meeting_id=?1", [id])?;
        self.conn.execute("DELETE FROM meetings WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn add_track(&self, meeting_id: &str, kind: TrackKind, path: &str, codec: &str, sr: u32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tracks(meeting_id,kind,file_path,codec,sample_rate) VALUES(?1,?2,?3,?4,?5)",
            params![meeting_id, kind.as_str(), path, codec, sr],
        )?;
        Ok(())
    }

    pub fn tracks(&self, meeting_id: &str) -> Result<Vec<(TrackKind, String, u32)>> {
        let mut st = self
            .conn
            .prepare("SELECT kind,file_path,sample_rate FROM tracks WHERE meeting_id=?1")?;
        let rows = st.query_map([meeting_id], |r| {
            Ok((
                TrackKind::parse(&r.get::<_, String>(0)?).unwrap_or(TrackKind::Mic),
                r.get(1)?,
                r.get(2)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---------- segments ----------
    pub fn next_line_no(&self, meeting_id: &str) -> Result<i64> {
        let n: Option<i64> = self.conn.query_row(
            "SELECT MAX(line_no) FROM segments WHERE meeting_id=?1",
            [meeting_id],
            |r| r.get(0),
        )?;
        Ok(n.unwrap_or(0) + 1)
    }

    /// Inserts a segment, assigning the next line number. Returns the stored row.
    pub fn insert_segment(&self, s: &Segment) -> Result<Segment> {
        let line_no = self.next_line_no(&s.meeting_id)?;
        self.conn.execute(
            "INSERT INTO segments(meeting_id,line_no,track_kind,speaker_id,start_ms,end_ms,lang,text_raw,text_final,asr_engine)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                s.meeting_id,
                line_no,
                s.track_kind.as_str(),
                s.speaker_id,
                s.start_ms,
                s.end_ms,
                s.lang,
                s.text_raw,
                s.text_final,
                s.asr_engine
            ],
        )?;
        let mut out = s.clone();
        out.id = self.conn.last_insert_rowid();
        out.line_no = line_no;
        Ok(out)
    }

    /// Segments ordered by time. Line numbers are assigned on arrival, which
    /// interleaves the two tracks; `renumber_lines` fixes the order after recording.
    pub fn segments(&self, meeting_id: &str) -> Result<Vec<Segment>> {
        let mut st = self.conn.prepare(
            "SELECT id,meeting_id,line_no,track_kind,speaker_id,start_ms,end_ms,lang,text_raw,text_final,asr_engine
             FROM segments WHERE meeting_id=?1 ORDER BY line_no",
        )?;
        let rows = st.query_map([meeting_id], |r| {
            Ok(Segment {
                id: r.get(0)?,
                meeting_id: r.get(1)?,
                line_no: r.get(2)?,
                track_kind: TrackKind::parse(&r.get::<_, String>(3)?).unwrap_or(TrackKind::Mic),
                speaker_id: r.get(4)?,
                start_ms: r.get(5)?,
                end_ms: r.get(6)?,
                lang: r.get(7)?,
                text_raw: r.get(8)?,
                text_final: r.get(9)?,
                asr_engine: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Re-assigns line numbers in start-time order. Only call before any LLM
    /// stage has referenced line numbers (i.e. right after recording ends).
    pub fn renumber_lines(&mut self, meeting_id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let ids: Vec<i64> = {
                let mut st = tx.prepare(
                    "SELECT id FROM segments WHERE meeting_id=?1 ORDER BY start_ms, track_kind, id",
                )?;
                let v = st
                    .query_map([meeting_id], |r| r.get(0))?
                    .collect::<rusqlite::Result<Vec<i64>>>()?;
                v
            };
            // Two passes to avoid UNIQUE collisions.
            tx.execute(
                "UPDATE segments SET line_no = -line_no WHERE meeting_id=?1",
                [meeting_id],
            )?;
            for (i, id) in ids.iter().enumerate() {
                tx.execute(
                    "UPDATE segments SET line_no=?2 WHERE id=?1",
                    params![id, (i + 1) as i64],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_segment_final(&self, segment_id: i64, text_final: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE segments SET text_final=?2 WHERE id=?1",
            params![segment_id, text_final],
        )?;
        Ok(())
    }

    // ---------- corrections ----------
    pub fn insert_correction(&self, c: &Correction) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO corrections(segment_id,from_text,to_text,source,term_id,status) VALUES(?1,?2,?3,?4,?5,?6)",
            params![c.segment_id, c.from_text, c.to_text, c.source.as_str(), c.term_id, c.status],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn corrections(&self, meeting_id: &str) -> Result<Vec<Correction>> {
        let mut st = self.conn.prepare(
            "SELECT c.id,c.segment_id,c.from_text,c.to_text,c.source,c.term_id,c.status
             FROM corrections c JOIN segments s ON s.id=c.segment_id WHERE s.meeting_id=?1 ORDER BY c.id",
        )?;
        let rows = st.query_map([meeting_id], |r| {
            Ok(Correction {
                id: r.get(0)?,
                segment_id: r.get(1)?,
                from_text: r.get(2)?,
                to_text: r.get(3)?,
                source: CorrectionSource::parse(&r.get::<_, String>(4)?),
                term_id: r.get(5)?,
                status: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_correction_status(&self, id: i64, status: &str) -> Result<()> {
        self.conn
            .execute("UPDATE corrections SET status=?2 WHERE id=?1", params![id, status])?;
        Ok(())
    }

    // ---------- summaries ----------
    pub fn insert_summary(&self, meeting_id: &str, provider: &str, model: &str, minutes: &Minutes) -> Result<i64> {
        let version: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version),0)+1 FROM summaries WHERE meeting_id=?1",
            [meeting_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO summaries(meeting_id,version,provider,model,json,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                meeting_id,
                version,
                provider,
                model,
                serde_json::to_string(minutes)?,
                chrono::Utc::now().timestamp_millis()
            ],
        )?;
        self.conn
            .execute("DELETE FROM action_items WHERE meeting_id=?1", [meeting_id])?;
        for a in &minutes.action_items {
            self.conn.execute(
                "INSERT INTO action_items(meeting_id,task,owner,due_date,evidence_lines,done) VALUES(?1,?2,?3,?4,?5,?6)",
                params![meeting_id, a.task, a.owner, a.due, serde_json::to_string(&a.evidence)?, a.done],
            )?;
        }
        Ok(version)
    }

    pub fn latest_summary(&self, meeting_id: &str) -> Result<Option<(i64, String, String, Minutes)>> {
        let row: Option<(i64, String, String, String)> = self
            .conn
            .query_row(
                "SELECT version,provider,model,json FROM summaries WHERE meeting_id=?1 ORDER BY version DESC LIMIT 1",
                [meeting_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        match row {
            None => Ok(None),
            Some((v, p, m, j)) => Ok(Some((v, p, m, serde_json::from_str(&j)?))),
        }
    }

    // ---------- glossary ----------
    pub fn upsert_domain(&self, id: &str, name_zh: &str, name_ja: &str, builtin: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO domains(id,name_zh,name_ja,builtin) VALUES(?1,?2,?3,?4)
             ON CONFLICT(id) DO UPDATE SET name_zh=excluded.name_zh, name_ja=excluded.name_ja",
            params![id, name_zh, name_ja, builtin],
        )?;
        Ok(())
    }

    /// (id, name_zh, name_ja, builtin, term_count)
    pub fn domains(&self) -> Result<Vec<(String, String, String, bool, i64)>> {
        let mut st = self.conn.prepare(
            "SELECT d.id,d.name_zh,d.name_ja,d.builtin,(SELECT COUNT(*) FROM terms t WHERE t.domain_id=d.id)
             FROM domains d ORDER BY d.builtin DESC, d.id",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Inserts terms in one transaction (F-21: 10k terms well under 5 s).
    pub fn insert_terms(&mut self, terms: &[crate::dict::Term]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare(
                "INSERT OR REPLACE INTO terms(id,domain_id,term,aliases_json,lang,weight,note,source,source_url)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            )?;
            for t in terms {
                st.execute(params![
                    t.id,
                    t.domain_id,
                    t.term,
                    serde_json::to_string(&t.aliases)?,
                    t.lang,
                    t.weight,
                    t.note,
                    t.source,
                    t.source_url
                ])?;
            }
        }
        tx.commit()?;
        Ok(terms.len())
    }

    /// Records which meeting a learned term came from (F-24).
    pub fn set_term_meeting(&self, term_id: &str, meeting_id: &str) -> Result<()> {
        self.conn.execute("UPDATE terms SET from_meeting_id=?2 WHERE id=?1", params![term_id, meeting_id])?;
        Ok(())
    }

    /// Meeting a term was learned from, if any and still present: (id, title).
    pub fn term_meeting(&self, term_id: &str) -> Result<Option<(String, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT m.id, m.title FROM terms t JOIN meetings m ON m.id=t.from_meeting_id WHERE t.id=?1",
                [term_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub fn terms(&self, domain_id: &str) -> Result<Vec<crate::dict::Term>> {
        let mut st = self.conn.prepare(
            "SELECT id,domain_id,term,aliases_json,lang,weight,note,source,source_url FROM terms WHERE domain_id=?1 ORDER BY term",
        )?;
        let rows = st.query_map([domain_id], |r| {
            let aliases: String = r.get(3)?;
            Ok(crate::dict::Term {
                id: r.get(0)?,
                domain_id: r.get(1)?,
                term: r.get(2)?,
                aliases: serde_json::from_str(&aliases).unwrap_or_default(),
                lang: r.get(4)?,
                weight: r.get(5)?,
                note: r.get(6)?,
                source: r.get(7)?,
                source_url: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn delete_term(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM terms WHERE id=?1", [id])?;
        Ok(())
    }

    /// Bulk removal by source URL prefix (PRD risk table: withdraw a disputed source).
    pub fn delete_terms_by_source(&self, url_prefix: &str) -> Result<usize> {
        Ok(self
            .conn
            .execute("DELETE FROM terms WHERE source_url LIKE ?1", [format!("{url_prefix}%")])?)
    }

    // ---------- providers ----------
    pub fn upsert_provider(&self, p: &crate::llm::ProviderConfig, keychain_ref: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO providers(id,name,base_url,keychain_ref,refine_model,summary_model,caps_json) VALUES(?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, base_url=excluded.base_url, keychain_ref=excluded.keychain_ref,
               refine_model=excluded.refine_model, summary_model=excluded.summary_model, caps_json=excluded.caps_json",
            params![p.id, p.name, p.base_url, keychain_ref, p.refine_model, p.summary_model, serde_json::to_string(&p.caps)?],
        )?;
        Ok(())
    }

    /// (config, keychain_ref)
    pub fn providers(&self) -> Result<Vec<(crate::llm::ProviderConfig, String)>> {
        let mut st = self
            .conn
            .prepare("SELECT id,name,base_url,keychain_ref,refine_model,summary_model,caps_json FROM providers ORDER BY name")?;
        let rows = st.query_map([], |r| {
            let caps: String = r.get(6)?;
            Ok((
                crate::llm::ProviderConfig {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    base_url: r.get(2)?,
                    refine_model: r.get(4)?,
                    summary_model: r.get(5)?,
                    caps: serde_json::from_str(&caps).unwrap_or_default(),
                },
                r.get(3)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn delete_provider(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM providers WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn update_segment_user(&self, segment_id: i64, new_text: &str) -> Result<()> {
        let (old, raw): (String, String) = self.conn.query_row(
            "SELECT text_final,text_raw FROM segments WHERE id=?1",
            [segment_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let _ = raw;
        if old == new_text {
            return Ok(());
        }
        self.insert_correction(&Correction {
            id: 0,
            segment_id,
            from_text: old,
            to_text: new_text.to_string(),
            source: CorrectionSource::User,
            term_id: None,
            status: "applied".into(),
        })?;
        self.set_segment_final(segment_id, new_text)
    }

    // ---------- full text search (F-45 groundwork) ----------
    pub fn reindex_meeting(&self, meeting_id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM fts WHERE meeting_id=?1", [meeting_id])?;
        let body: String = self
            .segments(meeting_id)?
            .iter()
            .map(|s| s.text_final.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        self.conn.execute(
            "INSERT INTO fts(meeting_id,kind,body) VALUES(?1,'transcript',?2)",
            params![meeting_id, body],
        )?;
        if let Some((_, _, _, m)) = self.latest_summary(meeting_id)? {
            self.conn.execute(
                "INSERT INTO fts(meeting_id,kind,body) VALUES(?1,'minutes',?2)",
                params![meeting_id, serde_json::to_string(&m)?],
            )?;
        }
        Ok(())
    }

    pub fn search(&self, q: &str) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT DISTINCT meeting_id FROM fts WHERE body LIKE ?1 LIMIT 200")?;
        let pat = format!("%{}%", q.replace('%', "\\%"));
        let rows = st.query_map([pat], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---------- jobs ----------
    pub fn set_job(&self, meeting_id: &str, stage: &str, status: &str, error: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO jobs(meeting_id,stage,status,attempts,error) VALUES(?1,?2,?3,1,?4)
             ON CONFLICT(meeting_id,stage) DO UPDATE SET status=excluded.status, error=excluded.error, attempts=attempts+1",
            params![meeting_id, stage, status, error],
        )?;
        Ok(())
    }

    pub fn job_status(&self, meeting_id: &str, stage: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT status FROM jobs WHERE meeting_id=?1 AND stage=?2",
                params![meeting_id, stage],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn unfinished_meetings(&self) -> Result<Vec<String>> {
        let mut st = self.conn.prepare(
            "SELECT id FROM meetings WHERE status IN ('transcribing','refining','summarizing','queued')",
        )?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn chunk_result(&self, meeting_id: &str, stage: &str, idx: usize) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT result_json FROM chunk_jobs WHERE meeting_id=?1 AND stage=?2 AND chunk_index=?3 AND status='done'",
                params![meeting_id, stage, idx as i64],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_chunk(
        &self,
        meeting_id: &str,
        stage: &str,
        idx: usize,
        status: &str,
        error: Option<&str>,
        result_json: Option<&str>,
        tokens_in: u64,
        tokens_out: u64,
        cost_usd: f64,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO chunk_jobs(meeting_id,stage,chunk_index,status,attempts,error,result_json,tokens_in,tokens_out,cost_usd)
             VALUES(?1,?2,?3,?4,1,?5,?6,?7,?8,?9)
             ON CONFLICT(meeting_id,stage,chunk_index) DO UPDATE SET status=excluded.status, error=excluded.error,
               result_json=excluded.result_json, attempts=attempts+1,
               tokens_in=tokens_in+excluded.tokens_in, tokens_out=tokens_out+excluded.tokens_out, cost_usd=cost_usd+excluded.cost_usd",
            params![meeting_id, stage, idx as i64, status, error, result_json, tokens_in as i64, tokens_out as i64, cost_usd],
        )?;
        Ok(())
    }

    /// (tokens_in, tokens_out, cost_usd) for a meeting (F-35).
    pub fn usage(&self, meeting_id: &str) -> Result<(i64, i64, f64)> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(tokens_in),0),COALESCE(SUM(tokens_out),0),COALESCE(SUM(cost_usd),0) FROM chunk_jobs WHERE meeting_id=?1",
            [meeting_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    }

    pub fn clear_stage(&self, meeting_id: &str, stage: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM chunk_jobs WHERE meeting_id=?1 AND stage LIKE ?2",
            params![meeting_id, format!("{stage}%")],
        )?;
        self.conn.execute(
            "DELETE FROM jobs WHERE meeting_id=?1 AND stage=?2",
            params![meeting_id, stage],
        )?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn migrates_and_backs_up_older_database() {
        let dir = std::env::temp_dir().join(format!("mra-db-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("meetings.db");
        // An MVP-era database: schema present, user_version 0, some data.
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA).unwrap();
            conn.execute("INSERT INTO settings(key,value) VALUES('k','v')", []).unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("v"));
        let backups: Vec<_> = std::fs::read_dir(dir.join("backups")).unwrap().collect();
        assert_eq!(backups.len(), 1);
        drop(db);
        // Re-opening an up-to-date database makes no new backup.
        Db::open(&path).unwrap();
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
        // A database from a newer app version is refused, not damaged.
        Connection::open(&path).unwrap().execute_batch("PRAGMA user_version = 99").unwrap();
        assert!(Db::open(&path).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    pub fn sample_meeting(db: &Db) -> Meeting {
        let m = Meeting {
            id: "m1".into(),
            title: "技术评审会".into(),
            started_at: 1_700_000_000_000,
            duration_ms: 0,
            domain_id: Some("it_pm".into()),
            template_id: None,
            cloud_policy: CloudPolicy::LocalOnly,
            status: MeetingStatus::Recording,
            folder: "/tmp/x".into(),
        };
        db.insert_meeting(&m).unwrap();
        m
    }

    fn seg(start: i64, kind: TrackKind, text: &str) -> Segment {
        Segment {
            id: 0,
            meeting_id: "m1".into(),
            line_no: 0,
            track_kind: kind,
            speaker_id: None,
            start_ms: start,
            end_ms: start + 1000,
            lang: "zh".into(),
            text_raw: text.into(),
            text_final: text.into(),
            asr_engine: "test".into(),
        }
    }

    #[test]
    fn meeting_and_segments_roundtrip() {
        let mut db = Db::open_in_memory().unwrap();
        sample_meeting(&db);
        db.insert_segment(&seg(5000, TrackKind::System, "第二句")).unwrap();
        db.insert_segment(&seg(1000, TrackKind::Mic, "第一句")).unwrap();
        db.renumber_lines("m1").unwrap();
        let s = db.segments("m1").unwrap();
        assert_eq!(s[0].text_raw, "第一句");
        assert_eq!(s[0].line_no, 1);
        assert_eq!(s[1].line_no, 2);

        db.reindex_meeting("m1").unwrap();
        assert_eq!(db.search("第二").unwrap(), vec!["m1".to_string()]);

        db.delete_meeting("m1").unwrap();
        assert!(db.get_meeting("m1").unwrap().is_none());
        assert!(db.segments("m1").unwrap().is_empty());
    }

    #[test]
    fn summary_versions() {
        let db = Db::open_in_memory().unwrap();
        sample_meeting(&db);
        let m = Minutes { summary: "a".into(), ..Default::default() };
        assert_eq!(db.insert_summary("m1", "local", "rules", &m).unwrap(), 1);
        assert_eq!(db.insert_summary("m1", "local", "rules", &m).unwrap(), 2);
        assert_eq!(db.latest_summary("m1").unwrap().unwrap().0, 2);
    }

    #[test]
    fn chunk_resume() {
        let db = Db::open_in_memory().unwrap();
        sample_meeting(&db);
        db.set_chunk("m1", "refine", 0, "failed", Some("x"), None, 10, 0, 0.0).unwrap();
        assert!(db.chunk_result("m1", "refine", 0).unwrap().is_none());
        db.set_chunk("m1", "refine", 0, "done", None, Some("[]"), 10, 5, 0.001).unwrap();
        assert_eq!(db.chunk_result("m1", "refine", 0).unwrap().as_deref(), Some("[]"));
        assert_eq!(db.usage("m1").unwrap().0, 20);
    }

    /// PRD 5.13 V10. Slow to set up, so run by hand:
    /// `cargo test --release -p mra-core search_1000 -- --ignored --nocapture`
    #[test]
    #[ignore = "measurement"]
    fn search_1000_meetings_within_a_second() {
        let path = std::env::temp_dir().join(format!("mra-search-{}.db", std::process::id()));
        let db = Db::open(&path).unwrap();
        let words = ["预算", "上线", "测试环境", "客户", "需求", "评审", "延期", "接口", "合同", "排期", "我们", "这个", "确认", "下周"];
        db.conn.execute_batch("BEGIN").unwrap();
        for m in 0..1000usize {
            // About one hour of speech: 15,000 characters.
            let mut x = m as u64 * 7919 + 1;
            let mut body = String::new();
            while body.len() < 45_000 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                body.push_str(words[(x >> 33) as usize % words.len()]);
            }
            if m % 100 == 7 {
                body.push_str("凤凰计划启动");
            }
            db.conn.execute("INSERT INTO fts(meeting_id,kind,body) VALUES(?1,'transcript',?2)", params![format!("m{m}"), body]).unwrap();
        }
        db.conn.execute_batch("COMMIT").unwrap();
        for (q, hits) in [("凤凰计划", 10), ("凤凰", 10), ("不存在的词语", 0), ("测试环境", 200), ("无此", 0)] {
            let t = std::time::Instant::now();
            assert_eq!(db.search(q).unwrap().len(), hits, "{q}");
            let ms = t.elapsed().as_millis();
            println!("{q}: {hits} hits in {ms} ms");
            assert!(ms < 1000, "{q} took {ms} ms");
        }
        drop(db);
        let _ = std::fs::remove_file(&path);
    }
}

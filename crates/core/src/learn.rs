//! Glossary learning from manual transcript edits (F-24), with undo.
//! `dict::suggest_term` finds what an edit teaches; this module stores it.

use crate::db::Db;
use crate::dict::Term;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What `learn` did, so it can be undone.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Learned {
    pub term_id: String,
    pub alias: String,
    /// The term itself is new, not only the alias.
    pub created: bool,
}

/// Adds "`from` is misheard for `to`" to a glossary and records the meeting.
/// A new term's id starts with `id_prefix`.
pub fn learn(db: &mut Db, meeting_id: &str, domain_id: &str, from: &str, to: &str, id_prefix: &str) -> Result<Learned> {
    let clean = |s: &str| s.trim().chars().take(100).collect::<String>();
    let (from, to) = (clean(from), clean(to));
    ensure!(!from.is_empty() && !to.is_empty() && from != to, "both words are needed and must differ");
    ensure!(db.domains()?.iter().any(|d| d.0 == domain_id), "glossary not found");
    let old = db.terms(domain_id)?.into_iter().find(|t| t.term == to);
    let created = old.is_none();
    let mut t = old.unwrap_or_else(|| Term {
        id: format!("{id_prefix}:{}", uuid::Uuid::new_v4().simple()),
        domain_id: domain_id.into(),
        term: to,
        aliases: vec![],
        lang: String::new(),
        weight: 1.0,
        note: String::new(),
        source: "learned".into(),
        source_url: String::new(),
    });
    ensure!(!t.aliases.contains(&from), "this is already in the glossary");
    t.aliases.push(from.clone());
    let term_id = t.id.clone();
    let origin = db.term_meeting(&term_id)?.map_or(meeting_id.to_string(), |m| m.0);
    db.insert_terms(&[t])?;
    db.set_term_meeting(&term_id, &origin)?;
    Ok(Learned { term_id, alias: from, created })
}

pub fn unlearn(db: &mut Db, domain_id: &str, learned: &Learned) -> Result<()> {
    let Some(mut t) = db.terms(domain_id)?.into_iter().find(|t| t.id == learned.term_id) else { return Ok(()) };
    t.aliases.retain(|a| *a != learned.alias);
    if learned.created && t.aliases.is_empty() {
        return db.delete_term(&t.id);
    }
    let origin = db.term_meeting(&t.id)?;
    db.insert_terms(&[t])?;
    match origin {
        Some((m, _)) => db.set_term_meeting(&learned.term_id, &m),
        None => Ok(()),
    }
}

/// Meetings learned terms came from: term id -> (meeting id, title).
pub fn origins(db: &Db, domain_id: &str) -> Result<HashMap<String, (String, String)>> {
    let mut out = HashMap::new();
    for t in db.terms(domain_id)?.into_iter().filter(|t| t.source == "learned") {
        if let Some(m) = db.term_meeting(&t.id)? {
            out.insert(t.id, m);
        }
    }
    Ok(out)
}

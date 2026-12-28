//! mra-core: platform-independent core of the AI meeting recorder.
//!
//! Everything here is pure Rust and unit-tested on any OS: storage, glossary,
//! chunking, LLM patching and minutes, redaction, offline rule-based analysis,
//! language-pack routing, export. Audio capture, ASR inference, keychain and
//! UI live in the Tauri app (`src-tauri`).

pub mod ai;
pub mod analyzer;
pub mod audio_util;
pub mod chunk;
pub mod cleanup;
pub mod db;
pub mod dict;
pub mod export;
pub mod insight;
pub mod langpack;
pub mod learn;
pub mod llm;
pub mod local_minutes;
pub mod mail;
pub mod model;
pub mod pipeline;
pub mod push;
pub mod redact;
pub mod refine;
pub mod sealed;
pub mod selfcheck;
pub mod storage;
pub mod store;
pub mod summarize;
pub mod translate;
pub mod voiceprint;

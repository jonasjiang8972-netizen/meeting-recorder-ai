// Commands for the features shared with the web version (src-tauri/src/ai_cmds.rs).
import { invoke } from "@tauri-apps/api/core";
import { ActionItem, EvidenceItem } from "./api";

export interface Progress {
  what: string[];
  done: number;
  total: number;
  running: boolean;
  error: string;
}

export interface Estimate {
  calls: number;
  input: [number, number];
  output: [number, number];
  cost: [number, number] | null;
  currency: string;
  calibrated: boolean;
  samples?: number | null;
  reads_transcript: boolean;
  confirm_over: number;
  needs_confirm: boolean;
  model: string;
}

/** A run that needs the person first: confirm the cost or overwrite edits. */
export interface Need {
  ok: false;
  need: "confirm" | "overwrite";
  error: string;
  estimate: Estimate | null;
}

export interface AiTemplate {
  id: string;
  name: string;
  builtin: boolean;
  sections: string[];
  instructions: string;
  email_tone: string;
}

export interface Topic {
  title: string;
  start_line: number;
  end_line: number;
  conclusions: EvidenceItem[];
  points: EvidenceItem[];
}
export interface Decision {
  text: string;
  reason: string;
  evidence: number[];
}
export interface OpenQuestion {
  text: string;
  owner: string;
  evidence: number[];
}
export interface Chapter {
  title: string;
  summary: string;
  start_line: number;
  end_line: number;
}
export interface Keyword {
  term: string;
  kind: string;
  lines: number[];
}
export interface Signal {
  kind: string;
  level: string;
  text: string;
  evidence: number[];
}

export interface Section<T = unknown> {
  data: T;
  stale: boolean;
  edited: boolean;
  model: string;
  created_at: number;
  template_id: string;
}

export interface UsageGroup {
  key: string;
  label: string;
  calls: number;
  tokens_in: number;
  tokens_out: number;
  cost: Record<string, number>;
}

export interface QaTurn {
  id: number;
  question: string;
  answer: { answer: string; evidence: number[]; not_found: boolean };
  model: string;
  created_at: number;
}

export interface AiState {
  template_id: string;
  templates: AiTemplate[];
  sections: {
    summary?: Section<string>;
    topics?: Section<Topic[]>;
    decisions?: Section<Decision[]>;
    actions?: Section<ActionItem[]>;
    open_questions?: Section<OpenQuestion[]>;
    chapters?: Section<Chapter[]>;
    speakers?: Section<{ speaker: string; points: EvidenceItem[] }[]>;
    keywords?: Section<Keyword[]>;
    signals?: Section<Signal[]>;
    email?: Section<{ subject: string; body: string; tone: string; lang: string }>;
  } & Record<string, Section | undefined>;
  progress: Progress | null;
  usage: UsageGroup[];
  local_only: boolean;
  has_key: boolean;
  model: string;
  currency: string;
  confirm_over: number;
  email_langs: { code: string; name: string }[];
  extras: {
    talk: { speaker: string; ms: number; share: number; turns: number; longest_ms: number }[];
    glossary_hits: { term: string; lines: number[] }[];
    glossary_terms: string[];
    domain_id: string | null;
    qa: QaTurn[];
    qa_estimate: Estimate;
  };
}

export interface RunReq {
  template_id: string;
  sections: string[];
  tone?: string;
  lang?: string;
  confirm?: boolean;
  overwrite_edited?: boolean;
}

export interface Speaker {
  track: string;
  idx: number;
  name: string;
  gender: "" | "male" | "female";
  pitch_hz: number | null;
  talk_ms: number;
}

export interface TlSummary {
  lang: string;
  lines: number;
  stale: number;
  total: number;
  minutes: boolean;
  minutes_stale: boolean;
}

export interface Caption {
  start_ms: number;
  end_ms: number;
  text: string;
  translation: string;
}

export interface Ref {
  meeting_id: string;
  line: number;
}
export interface CrossState {
  tags: string[];
  key?: string;
  members?: { id: string; title: string; started_at: number; has_ai: boolean; used: boolean }[];
  stored?: {
    result: {
      overview: string;
      timeline: { meeting_id: string; title: string; date: string; progress: string[] }[];
      decisions: { text: string; refs: Ref[] }[];
      actions: { task: string; owner: string; due: string; status: string; refs: Ref[]; done_refs: Ref[] }[];
      open_questions: { text: string; refs: Ref[] }[];
    };
    model: string;
    created_at: number;
  } | null;
  stale?: boolean;
  progress?: Progress | null;
  estimate?: Estimate | null;
  has_key?: boolean;
}

export const x = {
  saveText: (path: string, text: string) => invoke<void>("save_text", { path, text }),
  aiGet: (id: string) => invoke<AiState>("ai_get", { id }),
  aiEstimate: (id: string, req: RunReq) => invoke<Estimate>("ai_estimate", { id, req }),
  aiRun: (id: string, req: RunReq) => invoke<{ ok: true } | Need>("ai_run", { id, req }),
  aiPutActions: (id: string, items: ActionItem[]) => invoke<void>("ai_put_actions", { id, items }),
  aiActionsText: (id: string, format: "csv" | "md") => invoke<string>("ai_actions_text", { id, format }),
  aiResultMarkdown: (id: string) => invoke<string | null>("ai_result_markdown", { id }),
  aiTemplates: () => invoke<{ templates: AiTemplate[]; sections: string[]; max_instructions: number }>("ai_templates"),
  aiSaveTemplate: (template: AiTemplate) => invoke<AiTemplate>("ai_save_template", { template }),
  aiDeleteTemplate: (id: string) => invoke<void>("ai_delete_template", { id }),
  usageOverview: () =>
    invoke<{
      today: UsageGroup;
      month: UsageGroup;
      all: UsageGroup;
      days: UsageGroup[];
      features: UsageGroup[];
      models: UsageGroup[];
      meetings: UsageGroup[];
      titles: Record<string, string>;
    }>("usage_overview", {}),
  usageCsv: (path: string) => invoke<void>("usage_csv", { path }),
  aiPrices: () =>
    invoke<{
      prices: Record<string, { input: number; output: number; currency: string }>;
      presets: { model: string; input: number; output: number; currency: string }[];
      currencies: string[];
      confirm_over: Record<string, number>;
      auto: boolean;
      model: string;
    }>("ai_prices"),
  aiSetPrices: (prices: Record<string, { input: number; output: number; currency: string }>, confirmOver: Record<string, number>, auto: boolean) =>
    invoke<void>("ai_set_prices", { prices, confirmOver, auto }),
  qaAsk: (id: string, question: string, confirm: boolean) =>
    invoke<{ ok: true; id: number; question: string; answer: QaTurn["answer"] } | Need>("qa_ask", { id, question, confirm }),
  qaDelete: (id: string, qaId: number | null) => invoke<void>("qa_delete", { id, qaId }),
  glossaryAdd: (id: string, term: string) => invoke<void>("glossary_add_from_meeting", { id, term }),
  crossGet: (tag: string, ids: string[]) => invoke<CrossState>("cross_get", { tag, ids }),
  crossRun: (tag: string, ids: string[], confirm: boolean) => invoke<{ ok: true; key: string } | Need>("cross_run", { tag, ids, confirm }),
  tlOverview: (id: string) =>
    invoke<{ languages: TlSummary[]; progress: Progress | null; targets: { code: string; name: string }[]; local_only: boolean; has_key: boolean }>(
      "translation_overview",
      { id },
    ),
  tlGet: (id: string, lang: string) =>
    invoke<{ lang: string; lines: Record<string, { text: string; stale: boolean }>; minutes: unknown; minutes_stale: boolean | null }>(
      "translation_get",
      { id, lang },
    ),
  tlTargets: () => invoke<{ code: string; name: string }[]>("translation_targets"),
  tlStart: (id: string, lang: string) => invoke<void>("translation_start", { id, lang }),
  tlDelete: (id: string, lang: string) => invoke<void>("translation_delete", { id, lang }),
  tlExport: (id: string, lang: string, mode: "only" | "both", path: string) => invoke<void>("export_translation", { id, lang, mode, path }),
  captions: (id: string) => invoke<{ lang: string; captions: Caption[] }>("captions_get", { id }),
  captionsExport: (id: string, path: string) => invoke<void>("captions_export", { id, path }),
  speakers: (id: string) => invoke<Speaker[]>("speakers_get", { id }),
  speakerRename: (id: string, old: string, name: string) => invoke<void>("speaker_rename", { id, old, new: name }),
  speakerGender: (id: string, name: string, gender: string) => invoke<void>("speaker_set_gender", { id, name, gender }),
  tagsAll: () => invoke<[string, number][]>("tags_all"),
  tagsSet: (id: string, tags: string[]) => invoke<string[]>("tags_set", { id, tags }),
  tagsOfMany: (ids: string[]) => invoke<Record<string, string[]>>("tags_of_many", { ids }),
  storageMeeting: (id: string) =>
    invoke<{
      detail: { audio: { kind: string; path: string; bytes: number; exists: boolean }[]; audio_total: number; transcript: number; minutes: number; corrections: number };
      translations: number;
      folder_bytes: number;
    }>("storage_meeting", { id }),
  storageOverview: () =>
    invoke<{ meetings: { id: string; bytes: number }[]; meetings_total: number; database: number; models: number; data_dir: string }>("storage_overview"),
  deleteAudio: (id: string) => invoke<number>("delete_audio", { id }),
  exportZip: (ids: string[], path: string, lang: string | null) => invoke<number>("export_zip", { ids, path, lang }),
  speakersPack: () =>
    invoke<{ installed: boolean; size_mb: number; enabled: boolean; room_mode: boolean; gender_labels: boolean }>("speakers_pack"),
  speakersPackInstall: () => invoke<void>("speakers_pack_install"),
  speakersPackRemove: () => invoke<void>("speakers_pack_remove"),
};

export function fmtBytes(n: number) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

export function fmtTok(n: number) {
  return n >= 10000 ? `${(n / 10000).toFixed(1)}万` : String(n);
}

const SYM: Record<string, string> = { CNY: "¥", USD: "$", JPY: "¥" };
export function fmtCost(c: Record<string, number> | null | undefined) {
  if (!c) return "";
  return Object.entries(c)
    .filter(([, v]) => v > 0)
    .map(([k, v]) => `${SYM[k] ?? ""}${v.toFixed(k === "JPY" ? 1 : 3)} ${k}`)
    .join(" + ");
}

export function estText(e: Estimate, tx: (k: string) => string) {
  const tok = `${fmtTok(e.input[0] + e.output[0])}–${fmtTok(e.input[1] + e.output[1])} tokens`;
  if (!e.cost) return `${tok} · ${tx("estNoPrice")}`;
  const s = SYM[e.currency] ?? "";
  return `${tok} · ${s}${e.cost[0].toFixed(3)}–${s}${e.cost[1].toFixed(3)} ${e.currency}`;
}

/** Turns "local_only: ..." / "no_key: ..." errors into short messages. */
export function errText(e: unknown, tx: (k: string) => string) {
  const s = String(e);
  if (s.startsWith("local_only")) return tx("aiLocal");
  if (s.startsWith("no_key")) return tx("aiNoKey");
  return s;
}

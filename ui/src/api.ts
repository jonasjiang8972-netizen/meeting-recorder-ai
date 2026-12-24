// Typed wrappers around the Tauri commands (src-tauri/src/commands.rs).
import { invoke } from "@tauri-apps/api/core";

export type TrackKind = "mic" | "system";
export type CloudPolicy = "local_only" | "allow_cloud";
export type MeetingStatus = "recording" | "transcribing" | "refining" | "summarizing" | "queued" | "done" | "failed";

export interface Meeting {
  id: string;
  title: string;
  started_at: number;
  duration_ms: number;
  domain_id: string | null;
  template_id: string | null;
  cloud_policy: CloudPolicy;
  status: MeetingStatus;
  folder: string;
}

export interface Segment {
  id: number;
  meeting_id: string;
  line_no: number;
  track_kind: TrackKind;
  speaker_id: string | null;
  start_ms: number;
  end_ms: number;
  lang: string;
  text_raw: string;
  text_final: string;
  asr_engine: string;
}

export interface Correction {
  id: number;
  segment_id: number;
  from_text: string;
  to_text: string;
  source: "dict" | "llm" | "user";
  term_id: string | null;
  status: "applied" | "rejected";
}

export interface EvidenceItem {
  text: string;
  evidence: number[];
}
export interface ActionItem {
  task: string;
  owner: string;
  due: string;
  evidence: number[];
  done: boolean;
}
export interface Minutes {
  summary: string;
  decisions: EvidenceItem[];
  action_items: ActionItem[];
  risks: EvidenceItem[];
  open_questions: EvidenceItem[];
  source: "cloud" | "local" | "";
}

export interface Analysis {
  keywords: { text: string; count: number; in_glossary: boolean }[];
  talk_time: { speaker: string; ms: number; share: number }[];
  chapters: { start_line: number; end_line: number; start_ms: number; title: string }[];
}

export interface MeetingDetail {
  meeting: Meeting;
  segments: Segment[];
  corrections: Correction[];
  minutes: { version: number; provider: string; model: string; minutes: Minutes } | null;
  analysis: Analysis | null;
  usage: [number, number, number];
  tracks: [TrackKind, string][];
}

export interface AppInfo {
  platform: string;
  os_version: string;
  os_supported: boolean;
  asr_ready: boolean;
  installed_packs: string[];
  coverage_verified: number;
  coverage_supported: number;
  data_dir: string;
  recording: { meeting_id: string; elapsed_ms: number; paused: boolean; missing: TrackKind[] } | null;
  version: string;
  db_schema: number;
}

export interface Term {
  id: string;
  domain_id: string;
  term: string;
  aliases: string[];
  lang: string;
  weight: number;
  note: string;
  source: string;
  source_url: string;
}

export interface Domain {
  id: string;
  name_zh: string;
  name_ja: string;
  builtin: boolean;
  count: number;
}

export interface ProviderConfig {
  id: string;
  name: string;
  base_url: string;
  refine_model: string;
  summary_model: string;
  caps: Record<string, unknown>;
}

export interface Pack {
  id: string;
  name: Record<string, string>;
  engine: string;
  size_mb: number;
  required: boolean;
  installed: boolean;
  languages: { code: string; name: string; status: "verified" | "experimental" }[];
}

export interface Template {
  id: string;
  name: Record<string, string>;
  hint: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSetting: (key: string) => invoke<string | null>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  listMeetings: () => invoke<Meeting[]>("list_meetings", {}),
  searchMeetings: (q: string) => invoke<Meeting[]>("search_meetings", { q }),
  getMeeting: (id: string) => invoke<MeetingDetail>("get_meeting", { id }),
  updateMeeting: (id: string, patch: Partial<Pick<Meeting, "title" | "cloud_policy" | "template_id" | "domain_id">>) =>
    invoke<Meeting>("update_meeting", { id, patch }),
  deleteMeeting: (id: string) => invoke<void>("delete_meeting", { id }),
  startRecording: (args: {
    title?: string;
    domain_id?: string | null;
    template_id?: string | null;
    cloud_policy?: CloudPolicy;
    locked_lang?: string | null;
    live_captions?: boolean;
    live_lang?: string | null;
  }) => invoke<{ meeting_id: string; system_error: string | null; mic_error: string | null }>("start_recording", { args }),
  pauseRecording: () => invoke<void>("pause_recording"),
  resumeRecording: () => invoke<void>("resume_recording"),
  stopRecording: () => invoke<string>("stop_recording"),
  recordingStatus: () => invoke<AppInfo["recording"]>("recording_status"),
  processMeeting: (id: string, regenerate: boolean) => invoke<void>("process_meeting", { id, regenerate }),
  rejectCorrection: (meetingId: string, id: number) => invoke<void>("reject_correction", { meetingId, id }),
  acceptCorrection: (meetingId: string, id: number) => invoke<void>("accept_correction", { meetingId, id }),
  rejectAllAi: (meetingId: string) => invoke<void>("reject_all_ai", { meetingId }),
  editSegment: (segmentId: number, text: string) =>
    invoke<{ from: string; to: string; domain_id: string | null } | null>("edit_segment", { segmentId, text }),
  setActionDone: (meetingId: string, index: number, done: boolean) =>
    invoke<void>("set_action_done", { meetingId, index, done }),
  exportMeeting: (id: string, format: "md" | "docx" | "pdf" | "txt", path: string) =>
    invoke<void>("export_meeting", { id, format, path }),
  minutesMarkdown: (id: string) => invoke<string>("minutes_markdown", { id }),
  defaultExportName: (id: string) => invoke<{ name: string }>("default_export_name", { id }),
  previewCloudPayload: (id: string) => invoke<string>("preview_cloud_payload", { id }),
  listDomains: () => invoke<Domain[]>("list_domains"),
  createDomain: (name: string) => invoke<string>("create_domain", { name }),
  listTerms: (domainId: string) => invoke<Term[]>("list_terms", { domainId }),
  importTermsFile: (domainId: string, path: string) => invoke<number>("import_terms_file", { domainId, path }),
  saveTerm: (term: Term) => invoke<void>("save_term", { term }),
  deleteTerm: (id: string) => invoke<void>("delete_term", { id }),
  listTemplates: () => invoke<Template[]>("list_templates"),
  getProviders: () =>
    invoke<{ presets: ProviderConfig[]; saved: { config: ProviderConfig; key_masked: string | null }[]; active: string | null }>(
      "get_providers",
    ),
  saveProvider: (config: ProviderConfig, apiKey: string | null) => invoke<void>("save_provider", { config, apiKey }),
  deleteProvider: (id: string) => invoke<void>("delete_provider", { id }),
  testProvider: (id: string) => invoke<string>("test_provider", { id }),
  listLangpacks: () => invoke<Pack[]>("list_langpacks"),
  installLangpack: (id: string) => invoke<void>("install_langpack", { id }),
  removeLangpack: (id: string) => invoke<void>("remove_langpack", { id }),
};

export function fmtTs(ms: number) {
  const s = Math.floor(ms / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
}

export function lineNo(n: number) {
  return `L${String(n).padStart(4, "0")}`;
}

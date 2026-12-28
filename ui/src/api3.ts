// Commands added in v0.3.0 (PRD 5.13): import, push, voices, local model, cleanup, captions window.
import { invoke } from "@tauri-apps/api/core";

export type Channel = "feishu" | "dingtalk" | "slack" | "email";
export const CHANNELS: Channel[] = ["feishu", "dingtalk", "slack", "email"];

export interface Mail {
  host: string;
  port: number;
  user: string;
  from: string;
  to: string;
  attach_pdf: boolean;
}
export interface PushTarget {
  name: string;
  signed: boolean;
  mail: Mail | null;
}
export interface PushLog {
  id: number;
  channel: Channel;
  status: "sending" | "sent" | "failed";
  attempts: number;
  error: string;
  created_at: number;
}
export interface Learnable {
  from: string;
  to: string;
  domain_id: string | null;
}
export interface Learned {
  term_id: string;
  alias: string;
  created: boolean;
}
export interface LocalModels {
  enabled: boolean;
  supported: boolean;
  free_mb: number;
  models: { id: string; size_mb: number; need_mb: number; installed: boolean }[];
}

export const v = {
  importExtensions: () => invoke<string[]>("import_extensions"),
  importMedia: (paths: string[]) => invoke<string[]>("import_media", { paths }),

  speakerMerge: (id: string, from: string, into: string) => invoke<void>("speaker_merge", { id, from, into }),
  voiceRemember: (id: string, speaker: string, name: string, consent: boolean) =>
    invoke<void>("voice_remember", { id, speaker, name, consent }),
  voiceMatches: (id: string) => invoke<Record<string, number>>("voice_matches", { id }),
  voices: () =>
    invoke<{ enabled: boolean; models: boolean; voices: { id: string; name: string; talk_ms: number; created_at: number }[] }>("voices_list"),
  voicesDelete: (id: string | null) => invoke<void>("voices_delete", { id }),

  learn: (meetingId: string, domainId: string, from: string, to: string) =>
    invoke<Learned>("glossary_learn", { meetingId, domainId, from, to }),
  unlearn: (domainId: string, learned: Learned) => invoke<void>("glossary_unlearn", { domainId, learned }),
  termOrigin: (domainId: string) => invoke<Record<string, [string, string]>>("term_origin", { domainId }),

  localModels: () => invoke<LocalModels>("local_model_status"),
  localInstall: (id: string) => invoke<void>("local_model_install", { id }),
  localRemove: (id: string) => invoke<void>("local_model_remove", { id }),
  localMinutes: (id: string) => invoke<void>("local_minutes_run", { id }),

  pushTargets: () => invoke<Record<Channel, PushTarget | null>>("push_targets"),
  pushSaveWebhook: (channelId: Channel, name: string, url: string, secret: string) =>
    invoke<void>("push_save_webhook", { channelId, name, url, secret }),
  pushSaveMail: (mail: Mail, password: string) => invoke<void>("push_save_mail", { mail, password }),
  pushRemove: (channelId: Channel) => invoke<void>("push_remove", { channelId }),
  pushPreview: (id: string) => invoke<{ title: string; parts: string[]; text: string }>("push_preview", { id }),
  pushSend: (id: string, channelId: Channel, parts: string[]) => invoke<void>("push_send", { id, channelId, parts }),
  pushRetry: (logId: number) => invoke<void>("push_retry", { logId }),
  pushHistory: (id: string) => invoke<PushLog[]>("push_history", { id }),

  cleanupPreview: (days: number) => invoke<{ meetings: number; bytes: number }>("cleanup_preview", { days }),
  cleanupSet: (days: number | null) => invoke<number>("cleanup_set", { days }),
  cleanupLog: () => invoke<{ meeting_id: string; title: string; bytes: number; created_at: number }[]>("cleanup_log"),

  overlayOpen: () => invoke<void>("overlay_open"),
  overlayClose: () => invoke<void>("overlay_close"),
};

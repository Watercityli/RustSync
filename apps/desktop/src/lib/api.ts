import { Channel, invoke } from "@tauri-apps/api/core";
import { t, i18n } from "./i18n.svelte";

export type FolderState =
  | { type: "Idle" }
  | { type: "Waiting"; remaining_secs: number }
  | { type: "Syncing" }
  | { type: "Synced"; at: number }
  | { type: "Conflict"; conflicts: Conflict[] }
  | { type: "PeerOffline" }
  | { type: "PeerConflict" }
  | { type: "Manual"; pending: boolean }
  | { type: "Paused"; until: number | null; pending: boolean }
  | { type: "Pending"; paths: string[] }
  | { type: "DiskFull"; need: number; free: number }
  | { type: "Error"; message: string };

/** control: false ise paylaşan (telefon) uzaktan kontrol kabul etmiyor. Eski sürümlerde alan yok. */
export type ScreenInfo = { width: number; height: number; fps: number; codec: string; control?: boolean };
/** Uzaktan kontrolün durumu (Rust'taki `ControlState`). */
export type ControlState = {
  /** Paylaşırken: kontrol isteyenler. */
  requests: string[];
  /** Paylaşırken: ekranımı şu an kontrol eden. */
  controller: string | null;
  /** İzlerken: kontrol istediğim kişi (cevap bekliyorum). */
  requested: string | null;
  /** İzlerken: ekranını kontrol ettiğim kişi. */
  controlling: string | null;
};
/** Uzaktan kontrolde giden tek olay. */
export type InputEvent =
  | { t: "move"; x: number; y: number }
  | { t: "btn"; b: number; down: boolean }
  | { t: "wheel"; dx: number; dy: number }
  | { t: "key"; code: string; down: boolean }
  /** Telefon klavyesinden yazılan metin (0.9.46+); karşıda harf harf Unicode basılır. */
  | { t: "text"; s: string };
export type DeletedFile = { path: string; commit: string; by: string; at: number; size: number | null; available: boolean };
export type FileHit = { folder: string; path: string; is_dir: boolean; size: number | null; on_disk: boolean };
export type SelectEntry = { name: string; path: string; is_dir: boolean; size: number | null; excluded: boolean; inherited: boolean; on_disk: boolean };
export type BrowseEntry = { name: string; path: string; is_dir: boolean; size: number | null; ignored: boolean; rule: string | null; default_rule: boolean };
export type VoicePeerStats = { id: string; connected: boolean; sent: number; received: number; send_errors: number; last_error: string | null; max_datagram: number | null; connects: number };
export type Transfer = { sent: number; to_send: number; received: number; to_receive?: number };
/** Aktarımın ne kadarı bitti (0..1). Toplam bilinmiyorsa null (eski sürümle konuşurken alınacak miktar bilinmez). */
export function transferProgress(tr: Transfer | undefined): number | null {
  if (!tr) return null;
  const toRecv = tr.to_receive ?? 0;
  const total = tr.to_send + toRecv;
  if (!total) return null;
  const done = Math.min(tr.sent, tr.to_send) + Math.min(tr.received, toRecv);
  return Math.max(0, Math.min(1, done / total));
}
export type FileVersion = { id: string; author: string; time: number; kind: "added" | "modified" | "deleted"; size: number | null; available: boolean; merge: boolean };
export type Skipped = { path: string; reason: string };

export type FileLock = { folder: string; path: string; owner: string; owner_name: string; at: number; mine: boolean };
export type FolderSize = { files: number; files_bytes: number; history_bytes: number };
export type ProfileInfo = { id: string; team_name: string | null; last_opened: number; active: boolean };
export type Profiles = { profiles: ProfileInfo[]; returning_to: string | null };
export type Attachment = { name: string; path: string; size: number; mime: string; kind: "image" | "audio" | "file"; duration_ms?: number };
export type ChatReply = { id: string; name: string; text: string; missing: boolean };
export type ChatReaction = { emoji: string; count: number; mine: boolean; names: string[] };
export type ChatMsg = {
  id: string; from: string; name: string; mine: boolean; at: number; text: string; attachment?: Attachment | null; mentions_me?: boolean;
  /** Yanıtladığı mesaj (yanıt değilse yok). */
  reply?: ChatReply | null;
  edited_at?: number | null;
  deleted?: boolean;
  reactions?: ChatReaction[];
};
export type Role = "viewer" | "member" | "admin" | "owner";
/** Bir rolün yapabildikleri (sahip her şeyi yapar). Motor da uygular, sadece arayüzde gizlenmiyor. */
export type Perms = { edit: boolean; share: boolean; lock: boolean; chat: boolean };
export type RolePerms = { viewer: Perms; member: Perms; admin: Perms };
export type PauseInfo = { paused: boolean; until: number | null };
/** KB/sn; 0 = sınırsız. */
export type SpeedLimits = { up_kbps: number; down_kbps: number };
export type TeamSettings = { keep_versions: number | null; members_can_invite: boolean };

export type EngineEvent =
  | { type: "State"; folder: string; state: FolderState }
  | { type: "LargeFile"; folder: string; path: string }
  | { type: "Progress"; folder: string; transfer: Transfer }
  | { type: "Uploading"; folder: string; paths: string[]; more: number }
  | { type: "Delivered"; folder: string; sent: string[]; sent_more: number; received: string[]; received_more: number }
  | { type: "Skipped"; folder: string; files: Skipped[] }
  | { type: "NoisyFile"; folder: string; path: string }
  | { type: "PeerOnline"; online: boolean }
  | { type: "TeamChanged" }
  | ({ type: "Chat" } & ChatMsg)
  | { type: "ChatChanged" }
  | { type: "InviteAccepted"; name: string }
  | { type: "InviteClosed"; reason: string }
  | { type: "FolderOffered"; folder: string; name: string }
  | { type: "PauseChanged"; paused: boolean; until: number | null }
  | { type: "Pruned"; folder: string; removed: number; freed_bytes: number }
  | { type: "Error"; message: string };

export type ConflictKind = { type: "Text" } | { type: "Binary" } | { type: "DeleteModify"; deleted_by_us: boolean };
export type Hunk = { id: number; ours: string[]; theirs: string[]; base: string[] };
export type Conflict = {
  path: string;
  kind: ConflictKind;
  ours: number[] | null;
  theirs: number[] | null;
  base: number[] | null;
  hunks: Hunk[];
};
export type HunkChoice = { type: "Ours" } | { type: "Theirs" } | { type: "Both" } | { type: "Custom"; text: string };
export type Resolution =
  | { type: "Text"; choices: [number, HunkChoice][] }
  | { type: "KeepOurs" }
  | { type: "KeepTheirs" }
  | { type: "KeepBoth" };

export type Folder = { id: string; path: string; name: string; debounce_secs: number; auto_sync: boolean };
export type Settings = { device_name: string; peer_name: string | null; folders: Folder[] };
export type Change = {
  path: string;
  kind: "added" | "modified" | "deleted" | "renamed";
  from: string | null;
  additions: number | null;
  deletions: number | null;
};
export type Commit = { id: string; author: string; time: number; merge: boolean; changed: Change[] };
export type Diff = { before: string | null; after: string | null; binary: boolean; too_large?: boolean };
export type WorkingOn = { folder: string; paths: string[] };
export type Member = { id: string; name: string; me: boolean; online: boolean | null; in_voice: boolean; voice_connected: boolean; screen?: ScreenInfo | null; camera?: ScreenInfo | null; working: WorkingOn[]; folders: string[]; role: Role; joined_at: number };
export type TeamFolder = { id: string; name: string; shared_by: string; joined: boolean; mine: boolean; synced_by: string[] };
export type Team = { id: string; name: string; members: Member[]; folders: TeamFolder[]; settings: TeamSettings; my_role: Role; can_manage: boolean; can_invite: boolean; locks?: FileLock[]; perms?: RolePerms; my_perms?: Perms };
export type Invite = { ticket: string; expires_at: number };

/** Ek gövdesi: 4 bayt bilgi uzunluğu + bilgi JSON + dosya baytları (komut tarafında açılır). */
function packAttachment(data: Uint8Array, meta: object): Uint8Array {
  const m = new TextEncoder().encode(JSON.stringify(meta));
  const out = new Uint8Array(4 + m.length + data.length);
  new DataView(out.buffer).setUint32(0, m.length, true);
  out.set(m, 4);
  out.set(data, 4 + m.length);
  return out;
}

export interface LinkInfo {
  id: string;
  ticket: string;
  name: string;
  size: number;
  created: number;
  expires: number;
  state: "waiting" | "sending" | "used" | "revoked" | "locked" | "expired";
  sent: number;
}
export interface LinkPeek {
  name: string;
  size: number;
}

export const api = {
  lowMemoryGet: () => invoke<[boolean, boolean]>("low_memory_get"),
  lowMemorySet: (on: boolean) => invoke<void>("low_memory_set", { on }),
  linkCreate: (folderId: string, path: string, ttl: number) => invoke<LinkInfo>("link_create", { folderId, path, ttl }),
  linkList: () => invoke<LinkInfo[]>("link_list"),
  linkRevoke: (id: string) => invoke<void>("link_revoke", { id }),
  linkForget: (id: string) => invoke<void>("link_forget", { id }),
  linkLooks: (text: string) => invoke<boolean>("link_looks", { text }),
  linkPeek: (ticket: string) => invoke<LinkPeek>("link_peek", { ticket }),
  linkReceive: (ticket: string, onProgress: Channel<[number, number]>) => invoke<string>("link_receive", { ticket, onProgress }),
  linkReveal: (path: string) => invoke<void>("link_reveal", { path }),
  settings: () => invoke<Settings>("get_settings"),
  syncNow: (folderId: string) => invoke<void>("sync_now", { folderId }),
  openFolder: (folderId: string) => invoke<void>("open_folder", { folderId }),
  openSupport: () => invoke<void>("open_support"),
  browse: (folderId: string, path: string) => invoke<BrowseEntry[]>("browse", { folderId, path }),
  voiceStats: () => invoke<VoicePeerStats[]>("voice_stats"),
  unshareFolder: (folderId: string) => invoke<void>("unshare_folder", { folderId }),
  joinShared: (folderId: string, path: string) => invoke<string>("join_shared", { folderId, path }),
  revealFile: (folderId: string, path: string) => invoke<void>("reveal_file", { folderId, path }),
  deleted: (folderId: string) => invoke<DeletedFile[]>("get_deleted", { folderId }),
  searchFiles: (query: string, limit = 60) => invoke<FileHit[]>("search_files", { query, limit }),
  fileBytes: (folderId: string, commitId: string, path: string, after: boolean) => invoke<ArrayBuffer>("get_file_bytes", { folderId, commitId, path, after }),
  addFolder: (path: string, asSource: boolean, id?: string) => invoke<string>("add_folder", { path, asSource, id }),
  removeFolder: (folderId: string) => invoke<void>("remove_folder", { folderId }),
  history: (folderId: string, limit = 200, since?: number) => invoke<Commit[]>("get_history", { folderId, limit, since: since === undefined ? null : Math.floor(since) }),
  fileDiff: (folderId: string, commitId: string, path: string) =>
    invoke<Diff>("get_file_diff", { folderId, commitId, path }),
  conflicts: (folderId: string) => invoke<Conflict[]>("get_conflicts", { folderId }),
  resolve: (folderId: string, resolutions: [string, Resolution][]) =>
    invoke<void>("resolve_conflicts", { folderId, resolutions }),
  fileHistory: (folderId: string, path: string, limit = 300) => invoke<FileVersion[]>("get_file_history", { folderId, path, limit }),
  locatePath: (path: string) => invoke<{ folder: string; path: string } | null>("locate_path", { path }),
  takePendingHistory: () => invoke<string | null>("take_pending_history"),
  pttWatch: (vkey: number) => invoke<void>("ptt_watch", { vkey }),
  pttStop: () => invoke<void>("ptt_stop"),
  restore: (folderId: string, commitId: string, path?: string) => invoke<void>("restore", { folderId, commitId, path }),
  setDebounce: (folderId: string, secs: number) => invoke<void>("set_debounce", { folderId, secs }),
  setAutoSync: (folderId: string, on: boolean) => invoke<void>("set_auto_sync", { folderId, on }),
  /** Bütün klasörlerin senkronunu duraklatır; `secs` = 0 sürdürülene kadar. */
  pauseSync: (secs: number) => invoke<PauseInfo>("pause_sync", { secs }),
  resumeSync: () => invoke<void>("resume_sync"),
  getPause: () => invoke<PauseInfo>("get_pause"),
  getSpeedLimits: () => invoke<SpeedLimits>("get_speed_limits"),
  setSpeedLimits: (upKbps: number, downKbps: number) => invoke<SpeedLimits>("set_speed_limits", { upKbps, downKbps }),
  getIgnore: (folderId: string) => invoke<string>("get_ignore", { folderId }),
  setIgnore: (folderId: string, text: string) => invoke<void>("set_ignore", { folderId, text }),
  repoSize: (folderId: string) => invoke<number>("get_repo_size", { folderId }),
  lockFile: (folderId: string, path: string) => invoke<void>("lock_file", { folderId, path }),
  unlockFile: (folderId: string, path: string) => invoke<void>("unlock_file", { folderId, path }),
  folderSize: (folderId: string) => invoke<FolderSize>("get_folder_size", { folderId }),
  selectiveTree: (folderId: string, dir: string) => invoke<SelectEntry[]>("selective_tree", { folderId, dir }),
  getLocalExclude: (folderId: string) => invoke<string[]>("get_local_exclude", { folderId }),
  setLocalExclude: (folderId: string, paths: string[]) => invoke<void>("set_local_exclude", { folderId, paths }),
  team: () => invoke<Team | null>("get_team"),
  createTeam: (name: string) => invoke<void>("create_team", { name }),
  renameTeam: (name: string) => invoke<void>("rename_team", { name }),
  createInvite: () => invoke<Invite>("create_invite"),
  cancelInvite: () => invoke<void>("cancel_invite"),
  joinTeam: (code: string) => invoke<void>("join_team", { code }),
  removeMember: (memberId: string) => invoke<void>("remove_member", { memberId }),
  leaveTeam: () => invoke<void>("leave_team"),
  sendChat: (text: string, replyTo?: string | null) => invoke<ChatMsg>("send_chat", { text, replyTo: replyTo ?? null }),
  editChat: (id: string, text: string) => invoke<ChatMsg>("edit_chat", { id, text }),
  deleteChat: (id: string) => invoke<ChatMsg>("delete_chat", { id }),
  reactChat: (id: string, emoji: string, on: boolean) => invoke<ChatMsg>("react_chat", { id, emoji, on }),
  chat: (limit = 300) => invoke<ChatMsg[]>("get_chat", { limit }),
  searchChat: (query: string, limit = 200) => invoke<ChatMsg[]>("search_chat", { query, limit }),
  sendAttachment: (data: Uint8Array, meta: { text?: string; name: string; mime: string; kind: Attachment["kind"]; duration_ms?: number }) =>
    invoke<ChatMsg>("send_chat_attachment", packAttachment(data, meta)),
  sendChatFile: (path: string, text?: string) => invoke<ChatMsg>("send_chat_file", { path, text: text || null }),
  // Yedek IPC yolunda baytlar sayı dizisi olarak gelebilir; ikisini de kabul et.
  readAttachment: (path: string) =>
    invoke<ArrayBuffer | number[]>("read_attachment", { path }).then((r) => (r instanceof ArrayBuffer ? r : new Uint8Array(r).buffer)),
  saveAttachment: (path: string, dest: string) => invoke<void>("save_attachment", { path, dest }),
  listProfiles: () => invoke<Profiles>("list_profiles"),
  switchProfile: (id: string) => invoke<void>("switch_profile", { id }),
  newProfile: () => invoke<string>("new_profile"),
  cancelNewProfile: () => invoke<void>("cancel_new_profile"),
  confirmNewProfile: () => invoke<void>("confirm_new_profile"),
  forgetFolder: (folderId: string) => invoke<void>("forget_folder", { folderId }),
  forgetProfile: (id: string) => invoke<void>("forget_profile", { id }),
  setRole: (memberId: string, role: Role) => invoke<void>("set_role", { memberId, role }),
  setTeamSettings: (settings: TeamSettings) => invoke<void>("set_team_settings", { settings }),
  setRolePerms: (perms: RolePerms) => invoke<void>("set_role_perms", { perms }),
  /** Davet kodunun QR'ı (SVG metni). */
  inviteQr: (code: string) => invoke<string>("invite_qr", { code }),
};

export function decode(b: number[] | null): string {
  return b ? new TextDecoder().decode(new Uint8Array(b)) : "";
}

/** Gün başlığı: Bugün / Dün / "Cuma 11 Aralık". Etkinlik ve Geçmiş aynı yazsın diye tek yerde. */
export function dayLabel(unix: number): string {
  const d = new Date(unix * 1000);
  const today = new Date();
  const y = new Date(today);
  y.setDate(today.getDate() - 1);
  if (d.toDateString() === today.toDateString()) return t("Bugün");
  if (d.toDateString() === y.toDateString()) return t("Dün");
  return d.toLocaleDateString(i18n.locale, { weekday: "long", day: "numeric", month: "long", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
}

export function ago(unix: number): string {
  const s = Math.max(0, Math.round(Date.now() / 1000 - unix));
  if (s < 10) return t("az önce");
  if (s < 60) return t("{n} sn önce", { n: s });
  if (s < 3600) return t("{n} dk önce", { n: Math.floor(s / 60) });
  if (s < 86400) return t("{n} saat önce", { n: Math.floor(s / 3600) });
  // 24 saati geçen ama takvimde dün olan şey "15 Aralık" yerine "dün" yazsın (Geçmiş ekranı da "Dün" diyor).
  const d = new Date(unix * 1000);
  const y = new Date();
  y.setDate(y.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return t("dün");
  return d.toLocaleDateString(i18n.locale, { day: "numeric", month: "long", year: d.getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
}

export function clock(unix: number): string {
  return new Date(unix * 1000).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" });
}

// Telefondakiyle aynı kural: 10'un altında bir ondalık, üstünde tam sayı ("512.0 MB" yerine "512 MB", "2.0 KB" yerine "2 KB").
export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let i = -1;
  do {
    n /= 1024;
    i++;
  } while (n >= 1023.5 && i < u.length - 1); // 1023.9 KB "1024 KB" değil "1 MB" yazsın
  // tam çıkan sayıda ".0" yazma: "2.0 KB" değil "2 KB"
  return `${n.toFixed(n < 10 && Math.round(n * 10) % 10 !== 0 ? 1 : 0)} ${u[i]}`;
}

/** Ada göre sabit, okunaklı bir renk. */
export function hueDeg(id: string): number {
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const d = h % 360;
  // Sarı-yeşil kuşağı (40-80) atla, oradakiler camgöbeğine kaysın; arayüzde sarı istemiyoruz.
  return d >= 40 && d < 80 ? d + 120 : d;
}

export function hue(id: string): string {
  return `hsl(${hueDeg(id)} 65% 62%)`;
}

export function initials(name: string): string {
  const parts = name.replace(/[-_.]/g, " ").split(/\s+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "?") + (parts[1]?.[0] ?? "")).toUpperCase();
}

/** Durumun "yeniden yükle" için önemli kısmı: türü ve son senkron zamanı. Bekleme sırasında her dosya
 *  kaydında gelen aynı durum olayları bunu değiştirmez, böylece ekranlar boşuna yeniden yüklemez. */
export function stateKey(s: FolderState | undefined): string {
  return s ? `${s.type}:${s.type === "Synced" ? s.at : ""}` : "";
}

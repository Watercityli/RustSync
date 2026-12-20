import { Channel, invoke } from "@tauri-apps/api/core";

export type Role = "owner" | "admin" | "member" | "viewer";
export type Perms = { edit: boolean; share: boolean; lock: boolean; chat: boolean };
export type RolePerms = { viewer: Perms; member: Perms; admin: Perms };
/** Telefonun ağ ayarları (bkz. src-tauri/src/ag.rs). ask_mb 0: mobil veride her zaman sor. */
export type NetSettings = { wifi_only: boolean; ask_mb: number; background: boolean; metered: boolean };
/** Mobil veride "şu kadar inecek, indirilsin mi?" sorusu. bytes yoksa boyut öğrenilemedi. */
export type Approval = { folder: string; bytes: number | null; files: number | null };
export type Member = {
  id: string; name: string; me: boolean; online: boolean | null; in_voice: boolean; voice_connected: boolean; folders: string[];
  role: Role; joined_at: number;
  /** Ekran ya da kamera paylaşıyorsa görüntü bilgisi. */
  screen?: { width: number; height: number; fps: number; codec: string; control?: boolean } | null;
  camera?: { width: number; height: number; fps: number; codec: string } | null;
};
export type TeamFolder = { id: string; name: string; shared_by: string; joined: boolean; mine?: boolean; synced_by: string[] };
export type TeamSettings = { keep_versions: number | null; members_can_invite: boolean };
export type Team = {
  id: string; name: string; members: Member[]; folders: TeamFolder[];
  settings: TeamSettings; my_role: Role; can_manage: boolean; can_invite: boolean; perms?: RolePerms; my_perms?: Perms;
  locks?: Lock[];
};
export type Lock = { folder: string; path: string; owner: string; owner_name: string; at: number; mine: boolean };
export type Invite = { ticket: string; expires_at: number };
export type Status = { name: string; me: string; team: Team | null };
export type Attachment = { name: string; path: string; size: number; mime: string; kind: string; duration_ms?: number };
export type ChatReaction = { emoji: string; count: number; mine: boolean; names: string[] };
export type Chat = {
  id: string; from: string; name: string; mine: boolean; at: number; text: string; attachment: Attachment | null;
  reply?: { id: string; name: string; text: string; missing: boolean } | null;
  edited_at?: number | null;
  deleted?: boolean;
  reactions?: ChatReaction[];
  /** Beni ya da herkesi anıyor (@ad, @herkes). */
  mentions_me?: boolean;
};
export type RemoteEntry = { name: string; path: string; is_dir: boolean; size: number };
export type FolderState =
  | { type: "Idle" } | { type: "Syncing" } | { type: "PeerOffline" } | { type: "PeerConflict" }
  | { type: "Waiting"; remaining_secs: number } | { type: "Synced"; at: number }
  | { type: "Conflict"; conflicts: unknown[] } | { type: "Manual"; pending: boolean }
  | { type: "Paused"; until: number | null; pending: boolean } | { type: "Pending"; paths: string[] }
  | { type: "WaitingWifi"; pending: boolean }
  | { type: "DiskFull"; need: number; free: number } | { type: "Error"; message: string };
/** Telefonda senkronlanan klasör. */
export type LocalFolder = { id: string; name: string; path: string; auto_sync: boolean; state: FolderState | null };
export type BrowseEntry = { name: string; path: string; is_dir: boolean; size: number | null; ignored: boolean };
export type Change = { path: string; kind: "added" | "modified" | "deleted" | "renamed"; from: string | null };
export type Commit = { id: string; author: string; time: number; merge: boolean; changed: Change[] };
export type FileVersion = { id: string; author: string; time: number; kind: "added" | "modified" | "deleted"; size: number | null; available: boolean };
export type Diff = { before: string | null; after: string | null; binary: boolean; too_large: boolean };
export type ConflictItem = { path: string; kind: { type: "Text" | "Binary" | "DeleteModify"; deleted_by_us?: boolean } };
export type DeletedFile = { path: string; commit: string; by: string; at: number; size: number | null; available: boolean };
export type FileHit = { folder: string; path: string; is_dir: boolean; size: number | null; on_disk: boolean };
export type SelectEntry = { name: string; path: string; is_dir: boolean; size: number | null; excluded: boolean; inherited: boolean; on_disk: boolean };

/** Tek seferlik dosya bağlantısı (masaüstündekiyle aynı, bkz. core/link.rs). */
export type LinkInfo = {
  id: string; ticket: string; name: string; size: number; created: number; expires: number;
  state: "waiting" | "sending" | "used" | "revoked" | "locked" | "expired"; sent: number;
};
export type LinkPeek = { name: string; size: number };

export const api = {
  linkCreate: (folderId: string, path: string, ttl: number) => invoke<LinkInfo>("link_create", { folderId, path, ttl }),
  linkList: () => invoke<LinkInfo[]>("link_list"),
  linkRevoke: (id: string) => invoke<void>("link_revoke", { id }),
  linkForget: (id: string) => invoke<void>("link_forget", { id }),
  linkLooks: (text: string) => invoke<boolean>("link_looks", { text }),
  linkPeek: (ticket: string) => invoke<LinkPeek>("link_peek", { ticket }),
  linkReceive: (ticket: string, onProgress: Channel<[number, number]>) => invoke<string>("link_receive", { ticket, onProgress }),
  status: () => invoke<Status>("m_status"),
  setName: (name: string) => invoke<void>("m_set_name", { name }),
  join: (code: string) => invoke<void>("m_join", { code }),
  leave: () => invoke<void>("m_leave"),
  createTeam: (name: string) => invoke<void>("m_create_team", { name }),
  renameTeam: (name: string) => invoke<void>("m_rename_team", { name }),
  createInvite: () => invoke<Invite>("m_create_invite"),
  cancelInvite: () => invoke<void>("m_cancel_invite"),
  removeMember: (memberId: string) => invoke<void>("m_remove_member", { memberId }),
  setRole: (memberId: string, role: Role) => invoke<void>("m_set_role", { memberId, role }),
  setTeamSettings: (settings: TeamSettings) => invoke<void>("m_set_team_settings", { settings }),
  setRolePerms: (perms: RolePerms) => invoke<void>("m_set_role_perms", { perms }),
  inviteQr: (code: string) => invoke<string>("m_invite_qr", { code }),
  netSettings: () => invoke<NetSettings>("m_net_settings"),
  setNetSettings: (wifiOnly: boolean, askMb: number, background: boolean) => invoke<void>("m_set_net_settings", { wifiOnly, askMb, background }),
  /** Bu klasörde bilgisayardan inecek: [bayt, dosya]. */
  pendingDownload: (folder: string) => invoke<[number, number]>("m_pending_download", { folder }),
  approvals: () => invoke<Approval[]>("m_approvals"),
  answerApproval: (folder: string, yes: boolean) => invoke<void>("m_answer_approval", { folder, yes }),
  searchChat: (query: string, limit = 100) => invoke<Chat[]>("search_chat", { query, limit }),
  chat: (limit = 300) => invoke<Chat[]>("get_chat", { limit }),
  send: (text: string, replyTo?: string | null) => invoke<Chat>("send_chat", { text, replyTo: replyTo ?? null }),
  edit: (id: string, text: string) => invoke<Chat>("edit_chat", { id, text }),
  remove: (id: string) => invoke<Chat>("delete_chat", { id }),
  react: (id: string, emoji: string, on: boolean) => invoke<Chat>("react_chat", { id, emoji, on }),
  attachment: (path: string) => invoke<ArrayBuffer>("read_attachment", { path }),
  list: (folderId: string, dir: string) => invoke<RemoteEntry[]>("remote_list", { folderId, dir }),
  open: (folderId: string, path: string, size: number, onProgress: Channel<[number, number]>) =>
    invoke<ArrayBuffer>("remote_open", { folderId, path, size, onProgress }),
  /** Dosyayı önbelleğe indirir; dönen yol `convertFileSrc` ile doğrudan açılır (belleğe kopyalanmaz). */
  path: (folderId: string, path: string, size: number, onProgress: Channel<[number, number]>) =>
    invoke<string>("remote_path", { folderId, path, size, onProgress }),
  cancel: () => invoke<void>("remote_cancel"),
  upBegin: (size: number) => invoke<void>("up_begin", { size }),
  upPart: (b: Uint8Array) => invoke<number>("up_part", b),
  upSend: (folderId: string, dir: string, name: string, onProgress: Channel<[number, number]>) =>
    invoke<string>("up_send", { folderId, dir, name, onProgress }),
  upCancel: () => invoke<void>("up_cancel"),
  upChat: (name: string, text?: string) => invoke<Chat>("up_chat", { name, text: text || null }),
  resume: () => invoke<void>("m_resume"),
  // --- Telefonda klasör senkronu ---
  folders: () => invoke<LocalFolder[]>("m_folders"),
  joinFolder: (folderId: string, exclude: string[]) => invoke<string>("m_join_folder", { folderId, exclude }),
  shareFolder: (name: string) => invoke<string>("m_share_folder", { name }),
  leaveFolder: (folderId: string, deleteCopy: boolean) => invoke<void>("m_leave_folder", { folderId, deleteCopy }),
  browse: (folderId: string, dir: string) => invoke<BrowseEntry[]>("m_browse", { folderId, dir }),
  localPath: (folderId: string, path: string) => invoke<string>("m_local_path", { folderId, path }),
  localRead: (folderId: string, path: string) => invoke<ArrayBuffer>("m_local_read", { folderId, path }),
  addFile: (folderId: string, dir: string, name: string) => invoke<string>("m_add_file", { folderId, dir, name }),
  newDir: (folderId: string, dir: string, name: string) => invoke<string>("m_new_dir", { folderId, dir, name }),
  del: (folderId: string, path: string) => invoke<void>("m_delete", { folderId, path }),
  rename: (folderId: string, path: string, name: string) => invoke<string>("m_rename", { folderId, path, name }),
  lock: (folderId: string, path: string) => invoke<void>("m_lock", { folderId, path }),
  unlock: (folderId: string, path: string) => invoke<void>("m_unlock", { folderId, path }),
  syncNow: (folderId: string) => invoke<void>("m_sync_now", { folderId }),
  setAutoSync: (folderId: string, on: boolean) => invoke<void>("m_set_auto_sync", { folderId, on }),
  pause: (secs: number) => invoke<number | null>("m_pause", { secs }),
  resumeSync: () => invoke<void>("m_resume_sync"),
  pauseState: () => invoke<{ paused: boolean; until: number | null }>("m_pause_state"),
  history: (folderId: string, limit = 100) => invoke<Commit[]>("m_history", { folderId, limit }),
  fileHistory: (folderId: string, path: string) => invoke<FileVersion[]>("m_file_history", { folderId, path }),
  restore: (folderId: string, commitId: string, path: string | null) => invoke<void>("m_restore", { folderId, commitId, path }),
  fileDiff: (folderId: string, commitId: string, path: string) => invoke<Diff>("m_file_diff", { folderId, commitId, path }),
  deleted: (folderId: string) => invoke<DeletedFile[]>("m_deleted", { folderId }),
  searchFiles: (query: string) => invoke<FileHit[]>("m_search_files", { query }),
  fileBytes: (folderId: string, commitId: string, path: string, after: boolean) => invoke<ArrayBuffer>("m_file_bytes", { folderId, commitId, path, after }),
  conflicts: (folderId: string) => invoke<ConflictItem[]>("m_conflicts", { folderId }),
  resolve: (folderId: string, choices: [string, "mine" | "theirs" | "both"][]) => invoke<void>("m_resolve", { folderId, choices }),
  selectTree: (folderId: string, dir: string) => invoke<SelectEntry[]>("m_selective_tree", { folderId, dir }),
  setLocalExclude: (folderId: string, paths: string[], freeSpace: boolean) => invoke<void>("m_set_local_exclude", { folderId, paths, freeSpace }),
  localExclude: (folderId: string) => invoke<string[]>("m_local_exclude", { folderId }),
  getIgnore: (folderId: string) => invoke<string>("m_get_ignore", { folderId }),
  setIgnore: (folderId: string, text: string) => invoke<void>("m_set_ignore", { folderId, text }),
  speedLimits: () => invoke<[number, number]>("m_speed_limits"),
  setSpeedLimits: (upKbps: number, downKbps: number) => invoke<void>("m_set_speed_limits", { upKbps, downKbps }),
  storage: () => invoke<[string, number | null]>("m_storage"),
  clearCache: () => invoke<number>("m_clear_cache"),
};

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

/** Üye kimliğinden sabit bir renk tonu (masaüstüyle aynı fikir). */
export function hue(id: string): number {
  let h = 0;
  for (let i = 0; i < id.length; i++) h = (h * 31 + id.charCodeAt(i)) % 360;
  return h;
}

export function mime(name: string): string {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  const m: Record<string, string> = {
    png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp", bmp: "image/bmp", svg: "image/svg+xml", avif: "image/avif",
    mp4: "video/mp4", webm: "video/webm", mov: "video/mp4", m4v: "video/mp4",
    mp3: "audio/mpeg", m4a: "audio/mp4", ogg: "audio/ogg", opus: "audio/ogg", wav: "audio/wav", flac: "audio/flac",
    pdf: "application/pdf",
  };
  return m[ext] ?? "";
}

const TEXT = /\.(txt|md|markdown|json|jsonc|ya?ml|toml|ini|cfg|conf|csv|tsv|log|xml|html?|css|scss|js|mjs|cjs|ts|tsx|jsx|svelte|vue|rs|go|py|rb|php|java|kt|kts|swift|c|h|cpp|hpp|cc|cs|sh|bat|ps1|sql|lua|gd|tex|srt|env|gitignore|dockerfile)$/i;
export const isText = (name: string) => TEXT.test(name) || !name.includes(".");

// Telefonda tek bir hazırlık alanı var: klasöre yükleme ile sohbet eki sırayla kullanır, birbirini bozmaz.
let upTail: Promise<unknown> = Promise.resolve();
export function upLocked<T>(fn: () => Promise<T>): Promise<T> {
  const run = upTail.then(fn, fn);
  upTail = run.catch(() => {});
  return run;
}

import { Channel, invoke } from "@tauri-apps/api/core";

export type Role = "owner" | "admin" | "member";
export type Member = {
  id: string; name: string; me: boolean; online: boolean | null; in_voice: boolean; voice_connected: boolean; folders: string[];
  role: Role; joined_at: number;
};
export type TeamFolder = { id: string; name: string; shared_by: string; joined: boolean; mine?: boolean; synced_by: string[] };
export type TeamSettings = { keep_versions: number | null; members_can_invite: boolean };
export type Team = {
  id: string; name: string; members: Member[]; folders: TeamFolder[];
  settings: TeamSettings; my_role: Role; can_manage: boolean; can_invite: boolean;
};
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
};
export type RemoteEntry = { name: string; path: string; is_dir: boolean; size: number };

export const api = {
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

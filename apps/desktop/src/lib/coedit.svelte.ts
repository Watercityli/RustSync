// Birlikte düzenleme: dosyanın metni bir Yjs belgesinde. Yazdıkların Rust'a, oradan da ötekilere
// gidiyor; ötekilerin yazdıkları da aynı yoldan geri geliyor. İki kişi aynı anda aynı yere yazsa bile
// kimsenin harfi kaybolmuyor. Diske yazma işini Rust tarafındaki "yazıcı" yapıyor.
import { Channel, invoke } from "@tauri-apps/api/core";
import * as Y from "yjs";

const TEXT = "metin"; // Rust tarafındaki adla aynı olmalı

export type Cursor = { peer: string; anchor: number; head: number };

function uuidBytes(id: string): Uint8Array {
  const hex = id.replaceAll("-", "");
  const b = new Uint8Array(16);
  for (let i = 0; i < 16; i++) b[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return b;
}

function b64(u: Uint8Array): string {
  let s = "";
  for (const x of u) s += String.fromCharCode(x);
  return btoa(s);
}
function unb64(s: string): Uint8Array {
  const r = atob(s);
  const u = new Uint8Array(r.length);
  for (let i = 0; i < r.length; i++) u[i] = r.charCodeAt(i);
  return u;
}

/** Açık bir ortak düzenleme oturumu. */
export class CoSession {
  folder: string;
  path: string;
  text = $state("");
  peers = $state<string[]>([]);
  writer = $state("");
  saved = $state<number | null>(null);
  error = $state<string | null>(null);
  cursors = $state<Cursor[]>([]);
  ready = $state(false);

  private doc = new Y.Doc();
  private ytext = this.doc.getText(TEXT);
  private undo: Y.UndoManager;
  private head: Uint8Array;
  private aware = new Map<string, { a: Y.RelativePosition; h: Y.RelativePosition }>();
  private closed = false;
  /** Seçim, uzaktan gelen değişiklikten sonra yerine konsun diye. */
  getSel: () => [number, number] | null = () => null;
  setSel: (a: number, b: number) => void = () => {};
  /** Metin dışarıdan değişti (uzaktan ya da geri al): textarea'ya yansıt. */
  onRemote: () => void = () => {};

  constructor(folder: string, path: string) {
    this.folder = folder;
    this.path = path;
    const pb = new TextEncoder().encode(path);
    this.head = new Uint8Array(18 + pb.length);
    this.head.set(uuidBytes(folder), 0);
    this.head[16] = pb.length >> 8;
    this.head[17] = pb.length & 255;
    this.head.set(pb, 18);
    this.undo = new Y.UndoManager(this.ytext, { trackedOrigins: new Set(["local"]), captureTimeout: 400 });
    this.doc.on("update", (u: Uint8Array, origin: unknown) => {
      if (this.closed || origin === "remote") return;
      // Kendi yazdığımız (ya da geri aldığımız) her değişiklik gönderilir.
      const b = new Uint8Array(this.head.length + u.length);
      b.set(this.head, 0);
      b.set(u, this.head.length);
      invoke("coedit_update", b).catch((e) => (this.error = String(e)));
    });
  }

  async open() {
    const ch = new Channel<ArrayBuffer | number[]>();
    ch.onmessage = (m) => this.onEvent(new Uint8Array(m instanceof ArrayBuffer ? m : m));
    const st = await invoke<ArrayBuffer | number[]>("coedit_open", { folderId: this.folder, path: this.path, onEvent: ch });
    Y.applyUpdate(this.doc, new Uint8Array(st instanceof ArrayBuffer ? st : st), "remote");
    this.text = this.ytext.toString();
    this.ready = true;
  }

  private onEvent(b: Uint8Array) {
    if (this.closed || !b.length) return;
    const body = b.subarray(1);
    switch (b[0]) {
      case 0: {
        // Seçimi göreli konumla sakla: araya yazı girse de imleç yerinde kalsın.
        const sel = this.getSel();
        const rel = sel && [Y.createRelativePositionFromTypeIndex(this.ytext, sel[0]), Y.createRelativePositionFromTypeIndex(this.ytext, sel[1])];
        Y.applyUpdate(this.doc, body, "remote");
        const now = this.ytext.toString();
        if (now !== this.text) {
          this.text = now;
          this.onRemote();
          if (rel) {
            const a = Y.createAbsolutePositionFromRelativePosition(rel[0], this.doc)?.index ?? sel![0];
            const h = Y.createAbsolutePositionFromRelativePosition(rel[1], this.doc)?.index ?? sel![1];
            this.setSel(a, h);
          }
          this.refreshCursors();
        }
        break;
      }
      case 1: {
        try {
          const { peer, data } = JSON.parse(new TextDecoder().decode(body)) as { peer: string; data: string };
          if (!data) this.aware.delete(peer);
          else {
            const j = JSON.parse(data) as { a: string; h: string };
            this.aware.set(peer, { a: Y.decodeRelativePosition(unb64(j.a)), h: Y.decodeRelativePosition(unb64(j.h)) });
          }
          this.refreshCursors();
        } catch {
          /* bozuk imleç bilgisi: yok say */
        }
        break;
      }
      case 2: {
        const j = JSON.parse(new TextDecoder().decode(body)) as { peers: string[]; writer: string };
        this.peers = j.peers;
        this.writer = j.writer;
        for (const p of [...this.aware.keys()]) if (!j.peers.includes(p)) this.aware.delete(p);
        this.refreshCursors();
        break;
      }
      case 3:
        this.saved = Date.now();
        this.error = null;
        break;
      case 4:
        this.error = new TextDecoder().decode(body);
        break;
    }
  }

  private refreshCursors() {
    const out: Cursor[] = [];
    for (const [peer, r] of this.aware) {
      const a = Y.createAbsolutePositionFromRelativePosition(r.a, this.doc)?.index;
      const h = Y.createAbsolutePositionFromRelativePosition(r.h, this.doc)?.index;
      if (a !== undefined && h !== undefined) out.push({ peer, anchor: a, head: h });
    }
    this.cursors = out;
  }

  /** Textarea'daki yeni metni belgeye işler (baştaki ve sondaki ortak kısım dışındaki fark). */
  input(next: string) {
    const prev = this.ytext.toString();
    if (next === prev) return;
    let pre = 0;
    const max = Math.min(prev.length, next.length);
    while (pre < max && prev.charCodeAt(pre) === next.charCodeAt(pre)) pre++;
    let suf = 0;
    while (suf < prev.length - pre && suf < next.length - pre && prev.charCodeAt(prev.length - 1 - suf) === next.charCodeAt(next.length - 1 - suf)) suf++;
    this.doc.transact(() => {
      const del = prev.length - pre - suf;
      if (del > 0) this.ytext.delete(pre, del);
      const ins = next.slice(pre, next.length - suf);
      if (ins) this.ytext.insert(pre, ins);
    }, "local");
    this.text = next;
    this.refreshCursors();
  }

  private lastAware = "";
  /** İmleç/seçim değişti: ötekilere göreli konum olarak gider. */
  selection(a: number, h: number) {
    const j = JSON.stringify({
      a: b64(Y.encodeRelativePosition(Y.createRelativePositionFromTypeIndex(this.ytext, a))),
      h: b64(Y.encodeRelativePosition(Y.createRelativePositionFromTypeIndex(this.ytext, h))),
    });
    if (j === this.lastAware) return;
    this.lastAware = j;
    invoke("coedit_aware", { folderId: this.folder, path: this.path, data: j }).catch(() => {});
  }

  undoStep(redo = false) {
    if (redo) this.undo.redo();
    else this.undo.undo();
    const now = this.ytext.toString();
    if (now !== this.text) {
      this.text = now;
      this.onRemote();
    }
  }

  async close() {
    if (this.closed) return;
    this.closed = true;
    this.undo.destroy();
    try {
      await invoke("coedit_close", { folderId: this.folder, path: this.path });
    } finally {
      this.doc.destroy();
    }
  }
}

/** Metin dosyası mı (birlikte düzenlemeye uygun olabilir mi) — kesin karar Rust'ta. */
export function looksText(name: string): boolean {
  const ext = name.toLowerCase().split(".").pop() ?? "";
  if (!name.includes(".")) return true;
  return [
    "txt", "md", "markdown", "csv", "tsv", "json", "jsonc", "yaml", "yml", "toml", "ini", "cfg", "conf", "xml", "html", "htm", "css", "scss",
    "js", "mjs", "cjs", "ts", "tsx", "jsx", "svelte", "vue", "rs", "py", "go", "java", "kt", "c", "h", "cpp", "hpp", "cs", "php", "rb", "lua",
    "sh", "ps1", "bat", "cmd", "sql", "log", "tex", "srt", "env", "gitignore", "rustsyncignore", "gd", "shader", "glsl", "hlsl",
  ].includes(ext);
}

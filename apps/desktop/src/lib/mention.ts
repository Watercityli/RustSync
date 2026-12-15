// Sohbette @anma ve arama yardımcıları. Çekirdekteki `team::fold` ile aynı kuralı izler:
// büyük/küçük harf ve Türkçe harf farkı yok ("Ayşe" = "ayse").

/** Tek bir harfi aramaya uygun hâle getirir (İ/I/ı → i, ş → s ...). */
function foldChar(c: string): string {
  switch (c) {
    case "İ": case "I": case "ı": case "i": return "i";
    case "̇": return "";
    case "Ş": case "ş": return "s";
    case "Ğ": case "ğ": return "g";
    case "Ü": case "ü": return "u";
    case "Ö": case "ö": return "o";
    case "Ç": case "ç": return "c";
    default: return c.toLowerCase();
  }
}

export function fold(s: string): string {
  let out = "";
  for (const c of s) out += foldChar(c);
  return out;
}

/** Herkesi çağıran sözcükler. */
export const EVERYONE = ["herkes", "everyone"];

const isWord = (c: string | undefined) => !!c && /[\p{L}\p{N}_]/u.test(c);

export type Seg = { text: string; mention?: boolean; me?: boolean; hit?: boolean };

/**
 * Yazıyı parçalara böler: "@Ad" anmaları (adlar ekip üyelerinden) ayrı parça olur,
 * `query` verilirse arama eşleşmeleri de işaretlenir.
 */
export function segments(text: string, names: string[], myName = "", query = ""): Seg[] {
  // Harf harf katlanmış metin ve her katlanmış karakterin asıl metindeki yeri.
  const chars = Array.from(text);
  let folded = "";
  const at: number[] = []; // folded indeksi → chars indeksi
  chars.forEach((c, i) => {
    const f = foldChar(c);
    for (let k = 0; k < f.length; k++) at.push(i);
    folded += f;
  });
  at.push(chars.length);

  const marks: { from: number; to: number; mention?: boolean; me?: boolean; hit?: boolean }[] = [];
  const all = [...new Set([...names.map((n) => n.trim()).filter(Boolean), ...EVERYONE])]
    .map((n) => ({ n, f: fold(n) }))
    .sort((a, b) => b.f.length - a.f.length);
  const me = fold(myName.trim());
  for (let i = folded.indexOf("@"); i >= 0; i = folded.indexOf("@", i + 1)) {
    if (isWord(folded[i - 1])) continue;
    const m = all.find(({ f }) => folded.startsWith(f, i + 1) && !isWord(folded[i + 1 + f.length]));
    if (m) marks.push({ from: i, to: i + 1 + m.f.length, mention: true, me: m.f === me || EVERYONE.includes(m.f) });
  }
  const q = fold(query.trim());
  if (q) {
    for (let i = folded.indexOf(q); i >= 0; i = folded.indexOf(q, i + q.length)) {
      if (!marks.some((x) => i < x.to && i + q.length > x.from)) marks.push({ from: i, to: i + q.length, hit: true });
    }
  }
  marks.sort((a, b) => a.from - b.from);

  const out: Seg[] = [];
  let pos = 0; // chars indeksi
  for (const m of marks) {
    const from = at[m.from];
    const to = at[m.to];
    if (from > pos) out.push({ text: chars.slice(pos, from).join("") });
    out.push({ text: chars.slice(from, to).join(""), mention: m.mention, me: m.me, hit: m.hit });
    pos = to;
  }
  if (pos < chars.length) out.push({ text: chars.slice(pos).join("") });
  return out;
}

/** İmlecin hemen önünde yazılmakta olan "@ad" varsa başladığı yer ve yazılan kısım. */
export function typingMention(before: string): { start: number; q: string } | null {
  const m = /(^|[^\p{L}\p{N}_])@([^\s@]{0,30})$/u.exec(before);
  if (!m) return null;
  return { start: before.length - m[2].length - 1, q: m[2] };
}

// Sohbet tepkileri için emoji takımları ve "son kullanılanlar". Bilgisayar ve telefon aynısını kullanıyor.
// Liste bilerek kısa: tepki için insanların gerçekten kullandıkları, her biri tek ve yaygın emoji
// (her telefonda ve Windows'ta aynı görünsün diye yeni sürüm emojiler yok).

export const QUICK = ["👍", "❤️", "😂", "🎉", "😮", "😢"];

export const GROUPS: { name: string; list: string[] }[] = [
  { name: "Yüzler", list: ["😀", "😄", "😂", "🤣", "😊", "😍", "🥰", "😘", "😎", "🤩", "🤔", "🤨", "😐", "🙄", "😴", "😅", "😬", "😮", "😢", "😭", "😡", "🤯", "🥳", "😇"] },
  { name: "Eller", list: ["👍", "👎", "👏", "🙌", "🙏", "👌", "✌️", "🤞", "💪", "👋", "🤝", "👀"] },
  { name: "Kalpler", list: ["❤️", "🧡", "💛", "💚", "💙", "💜", "🖤", "🤍", "💔", "💯"] },
  { name: "İşler", list: ["✅", "❌", "⚠️", "❓", "❗", "🔥", "⭐", "✨", "🎉", "🚀", "💡", "📌", "⏰", "☕", "🍕", "🐛"] },
];

const KEY = "rustsync.emoji.recent";

/** En son kullanılan tepkiler (en fazla 8, yeniden eskiye). */
export function recent(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string").slice(0, 8) : [];
  } catch {
    return [];
  }
}

export function remember(e: string) {
  try {
    localStorage.setItem(KEY, JSON.stringify([e, ...recent().filter((x) => x !== e)].slice(0, 8)));
  } catch {
    /* depolama yoksa önemli değil */
  }
}

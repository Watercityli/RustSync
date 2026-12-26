// Davet kodu: RSxxx-xxxxx-xxxxx-xxxxx-xxxxx (masaüstüyle aynı kurallar).
const ALPHA = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

export function norm(v: string): string {
  return v
    // Türkçe klavyede "i/ı" büyüyünce "İ" ya da "I" oluyor; "İ" eskiden atılıyordu, kod eksik kalıyordu.
    .replace(/[iıİ]/g, "I")
    .toUpperCase()
    .replace(/O/g, "0")
    .replace(/[IL]/g, "1")
    .split("")
    .filter((c) => ALPHA.includes(c))
    .join("");
}

export const isLegacy = (v: string) => /^OS1-?[A-Z2-7-]{20,}$/i.test(v) || /^[A-Z2-7]{20,}-[A-Z2-7]{6,}$/i.test(v);
export const complete = (joined: string) => joined.length === 25 && joined.startsWith("RS");

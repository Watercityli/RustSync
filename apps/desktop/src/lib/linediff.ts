export type Line = { kind: "same" | "add" | "del"; text: string };

/** Basit LCS satır farkı. Baştaki ve sondaki aynı satırlar önce ayrılır (çoğu değişiklik küçük olduğu için
 *  hesap küçük kalır); ortası hâlâ çok büyükse düz gösterime düşer (pencere donmasın, bellek şişmesin). */
export function lineDiff(before: string, after: string): Line[] {
  const a = before.split("\n");
  const b = after.split("\n");
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let endA = a.length, endB = b.length;
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) {
    endA--;
    endB--;
  }
  const out: Line[] = [];
  for (let k = 0; k < start; k++) out.push({ kind: "same", text: a[k] });
  const n = endA - start, m = endB - start;
  if (n > 3000 || m > 3000 || n * m > 4_000_000) {
    for (let k = start; k < endA; k++) out.push({ kind: "del", text: a[k] });
    for (let k = start; k < endB; k++) out.push({ kind: "add", text: b[k] });
  } else if (n > 0 || m > 0) {
    const dp: Uint32Array[] = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
    for (let i = n - 1; i >= 0; i--)
      for (let j = m - 1; j >= 0; j--) dp[i][j] = a[start + i] === b[start + j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    let i = 0, j = 0;
    while (i < n && j < m) {
      if (a[start + i] === b[start + j]) { out.push({ kind: "same", text: a[start + i] }); i++; j++; }
      else if (dp[i + 1][j] >= dp[i][j + 1]) out.push({ kind: "del", text: a[start + i++] });
      else out.push({ kind: "add", text: b[start + j++] });
    }
    while (i < n) out.push({ kind: "del", text: a[start + i++] });
    while (j < m) out.push({ kind: "add", text: b[start + j++] });
  }
  for (let k = endA; k < a.length; k++) out.push({ kind: "same", text: a[k] });
  return out;
}

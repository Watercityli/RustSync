import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";

export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "none" }
  | { kind: "available"; version: string; notes: string }
  | { kind: "downloading"; version: string; percent: number }
  | { kind: "installing"; version: string }
  | { kind: "error"; message: string };

let pending: Update | null = null;

/** İndirilen sürümün notları (güncelleme ekranında gösterilir). */
export function pendingNotes(): string {
  return pending?.body ?? "";
}

export async function currentVersion(): Promise<string> {
  try {
    return await getVersion();
  } catch {
    return "0.2.0";
  }
}

/** GitHub'daki son sürüme bakar. İmza doğrulaması indirmede yapılır. */
export async function checkForUpdate(): Promise<UpdateState> {
  try {
    const u = await check({ timeout: 15000 });
    if (!u) return { kind: "none" };
    pending = u;
    return { kind: "available", version: u.version, notes: u.body ?? "" };
  } catch (e) {
    return { kind: "error", message: String(e) };
  }
}

/** İndirir, imzayı doğrular, kurar ve uygulamayı yeniden başlatır. */
export async function installUpdate(onProgress: (s: UpdateState) => void): Promise<void> {
  if (!pending) {
    const s = await checkForUpdate();
    if (s.kind !== "available") {
      onProgress(s);
      return;
    }
  }
  const u = pending!;
  let total = 0;
  let got = 0;
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? 0;
      if (ev.event === "Progress") {
        got += ev.data.chunkLength;
        onProgress({ kind: "downloading", version: u.version, percent: total ? Math.min(100, Math.round((got / total) * 100)) : 0 });
      }
      if (ev.event === "Finished") onProgress({ kind: "installing", version: u.version });
    });
    await relaunch();
  } catch (e) {
    onProgress({ kind: "error", message: String(e) });
  }
}

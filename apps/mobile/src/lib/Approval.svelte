<script lang="ts">
  // Mobil veride "şu kadar inecek, indirilsin mi?" sorusu. Arka planda dakikada bir bakılıyor (ag.rs);
  // eşikten büyükse ya da "her zaman sor" seçiliyse buraya düşüyor.
  import { t } from "../../../desktop/src/lib/i18n.svelte";
  import { api, bytes } from "./api";
  import { m } from "./state.svelte";

  const a = $derived(m.approvals[0]);
  const name = $derived(m.folders.find((f) => f.id === a?.folder)?.name ?? "");
  async function answer(yes: boolean) {
    const cur = a;
    if (!cur) return;
    m.approvals = m.approvals.filter((x) => x.folder !== cur.folder);
    await api.answerApproval(cur.folder, yes).catch((e) => m.notify(String(e), "error"));
  }
</script>

{#if m.question}
  {@const q = m.question}
  <div class="backdrop" role="presentation" onclick={() => q.answer(false)}>
    <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" onclick={(ev) => ev.stopPropagation()} onkeydown={(ev) => ev.key === "Escape" && q.answer(false)}>
      <span class="grip" aria-hidden="true"></span>
      <p>{q.text}</p>
      <button class="primary act" onclick={() => q.answer(true)}>{q.yes}</button>
      <button class="act" onclick={() => q.answer(false)}>{t("Şimdi değil")}</button>
    </div>
  </div>
{:else if a && m.net.metered}
  <div class="backdrop" role="presentation">
    <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="onay-t">
      <span class="grip" aria-hidden="true"></span>
      <b id="onay-t">{name}</b>
      <p>
        {a.bytes === null
          ? t("Mobil veride senkronlansın mı? İnecek boyut öğrenilemedi (bilgisayar açık değil ya da eski sürüm).")
          : t("Mobil veride {size} inecek ({n} dosya). İndirilsin mi?", { size: bytes(a.bytes), n: a.files ?? 0 })}
      </p>
      <button class="primary act" onclick={() => answer(true)}>{t("İndir")}</button>
      <button class="act" onclick={() => answer(false)}>{t("Şimdi değil")}</button>
    </div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; background: rgba(5, 7, 12, 0.7); display: flex; align-items: flex-end; }
  .sheet { width: 100%; padding: 10px 16px calc(18px + env(safe-area-inset-bottom)); background: var(--ink-2); border-top: 1px solid var(--line-strong); border-radius: 18px 18px 0 0; display: flex; flex-direction: column; gap: 10px; }
  .grip { width: 40px; height: 4px; border-radius: 2px; background: var(--line-strong); align-self: center; }
  p { margin: 0; line-height: 1.5; }
  .act { min-height: 50px; font-size: 15px; }
</style>

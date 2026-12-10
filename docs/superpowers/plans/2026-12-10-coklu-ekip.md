# Birden fazla ekip — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Aynı bilgisayarda birden çok ekip profili; aynı anda yalnızca seçili ekibin motoru çalışır, kenar çubuğundan geçilir.

**Architecture:** `%APPDATA%\OtonomSync\device.json` profil listesini ve seçili profili tutar; her ekip `profiles/<uuid>/` altında bugünkü veri düzeniyle durur. Geçişte motor `Engine::shutdown` ile kapatılıp seçilen profille `Engine::start` ile açılır. Tauri komutları motoru değiştirilebilir bir yuvadan alır.

**Tech Stack:** Rust (tokio, tokio-util CancellationToken), Tauri 2, Svelte 5.

**Spec:** `docs/superpowers/specs/2026-12-10-coklu-ekip-design.md`

## Global Constraints

- Commit yazarı `Eren Gün <55639756+Watercityli@users.noreply.github.com>`, çok kısa Türkçe mesaj, Claude izi yok.
- Mavi palet; sarı yok. Arayüz metinleri Türkçe yazılır ve `t()` ile; İngilizcesi `src/lib/i18n/*.ts` sözlüğünde.
- 0.5 verisi kaybolmamalı; taşıma yeniden adlandırmayla yapılır, kopyalanmaz.
- Bilgisayarın gizli anahtarı tüm profillerde aynı.
- Sürüm 0.6.0 (dört dosya).

## Review Focus

1. Taşıma yarıda kesilirse (bir kısmı `profiles/<id>/` altına taşınmış) sonraki açılış tamamlamalı, ikinci bir profil açmamalı.
2. Geçişten sonra eski motorun görevleri (izleyici, senkron döngüsü, kabul döngüsü) gerçekten durmalı; eski profile commit yazılmamalı.
3. Yeni ekip ekleme yarıda bırakılırsa (pencere kapanır) boş profil seçili kalmamalı; açılışta boş profil varsa ve başka profil varsa öncekine dönülmeli.
4. `OTONOMSYNC_DATA_DIR` ile açılan ikinci örnek de aynı düzeni kullanmalı.
5. Ekip değiştirirken arka arkaya iki tık: geçişler sıraya girmeli, iki motor aynı anda açılmamalı.

---

### Task 1: Profil kayıt defteri ve taşıma (`crates/core/src/profiles.rs`)

**Interfaces — Produces:**
- `pub struct Device { pub secret_key: [u8;32], pub device_name: String, pub profiles: Vec<Profile>, pub active: Option<Uuid> }`
- `pub struct Profile { pub id: Uuid, pub team_name: Option<String>, pub last_opened: i64 }`
- `pub fn load_or_migrate(root: &Path) -> Result<Device>`: `device.json` yoksa kökteki eski içerikleri (`device.json`, `profiles` dışında her şey) yeni `profiles/<id>/` altına `rename` ile taşır, anahtar ve adı eski `settings.json`'dan alır; hiç eski veri yoksa yeni anahtar üretir ve boş bir profil açar. Yarım taşımada `profiles/` altında tek profil + kökte kalan eski öğeler varsa onları o profile taşımaya devam eder.
- `pub fn profile_dir(root, id) -> PathBuf`, `pub fn save(root, &Device)` (atomik), `pub fn create_profile(root, &mut Device) -> Result<Uuid>` (profil `settings.json`'unu device anahtarı ve adıyla yazar), `pub fn remove_profile(root, &mut Device, id)`, `pub fn folder_owner(root, &Device, path) -> Option<(Uuid, Option<String>)>` (yolu senkronlayan profil).

- [ ] Testler (`tests/profiles.rs`): `migrates_legacy_layout_by_rename` (eski `settings.json`+`repos/x.git`+`team/` → tek profil, dosyalar yerinde, anahtar korunur), `resumes_half_done_migration`, `fresh_install_creates_one_empty_profile`, `new_profile_shares_secret_key`, `folder_owner_finds_other_profile`. Çalıştır, kırmızı.
- [ ] Uygula, yeşil. `lib.rs`'e `pub mod profiles;`.
- [ ] Commit: "Ekip profilleri".

### Task 2: Motoru kapatma (`Engine::shutdown`)

**Interfaces — Produces:** `pub async fn shutdown(&self)` — `Inner`'a `cancel: tokio_util::sync::CancellationToken`; motorun başlattığı tüm döngüler (`tokio::spawn` olan 12 yer) `select!` ile iptali dinler; süren senkron turu en fazla 10 sn beklenir; klasör izleyicileri bırakılır; `net.shutdown()` çağrılır. Kapandıktan sonra olay kanalı kapanır (alıcı `None` alır).

- [ ] Test (`tests/engine.rs`): `shutdown_stops_tasks_and_frees_dir` — motor başlat, klasör ekle, `shutdown`, klasöre dosya yaz, 3 sn bekle: eski depoda yeni commit yok; aynı veri klasörüyle yeni motor açılabiliyor; eski olay alıcısı `None` döner. Kırmızı.
- [ ] Uygula (Cargo: `tokio-util`). Yeşil, tüm çekirdek testleri yeşil.
- [ ] Commit: "Motoru kapatma".

### Task 3: Tauri tarafında motor yuvası ve profil komutları

**Interfaces — Produces:**
- `EngineSlot { engine: RwLock<Option<Engine>>, switching: tokio::sync::Mutex<()> }` state; `CurEngine` (Deref<Target=Engine>) `CommandArg` uygular — komut imzalarındaki `tauri::State<'_, Engine>` → `CurEngine` (gövdeler değişmez).
- Komutlar: `list_profiles() -> {profiles:[{id,team_name,last_opened,active}]}`, `switch_profile(id)`, `new_profile() -> id` (oluştur + geç, önceki id'yi `pending_return` olarak sakla), `cancel_new_profile()` (boşsa sil, öncekine dön), `forget_profile(id)` (seçili değilse; dosyalar ve klasörler kalır).
- Geçiş: `switching` kilidi → eski motoru `shutdown` → `device.active` yaz → `Engine::start(profile_dir)` → olay aktarıcı görevi yeniden başlat → tepsi durumunu sıfırla → `profile-switched` olayı yayınla.
- Açılış: `profiles::load_or_migrate(data_dir())`; seçili profil boşsa (ekip yok) ve başka ekipli profil varsa ona dön ve boşu sil.
- `add_folder`: `profiles::folder_owner` başka profil döndürürse `"Bu klasör {ekip} ekibinde senkronlanıyor."` hatası.
- Ekip kurulunca/katılınca ve ad değişince `device.json`'daki `team_name` güncellenir (`TeamChanged` olayında `engine.team()` adından).
- [ ] `cargo check --target x86_64-pc-windows-gnu` temiz.
- [ ] Commit: "Ekip değiştirme altyapısı".

### Task 4: Arayüz

**Interfaces — Consumes:** Task 3 komutları ve `profile-switched` olayı.
- `api.ts`: `listProfiles`, `switchProfile`, `newProfile`, `cancelNewProfile`, `forgetProfile`.
- `state.svelte.ts`: `profiles`, `switching` durumu; `switchTeam(id)` (ses kanalındaysa önce `voice.leave()`), `profile-switched`'de tüm durumu sıfırlayıp `reload()`.
- `lib/TeamSwitcher.svelte`: kenar çubuğu üstündeki ekip bloğu düğmeye dönüşür; açılır listede ekipler (simge harfi, ad, seçiliyse tik, değilse "en son {zaman}"), altında **Ekip kur** ve **Davetle katıl**. Geçiş sırasında üstte ince ilerleme ve "{ekip} ekibine geçiliyor…".
- `Welcome.svelte`: yeni profil akışındaysa "Vazgeç, {önceki ekip} ekibine dön" düğmesi (`cancelNewProfile`).
- Ayarlar → Ekip: "Ekipten ayrıl"dan sonra profil listeden kaldırma.
- Komut paleti: "Ekibe geç: {ad}"; kısayol Ctrl+Shift+1…9.
- `preview/mock.ts`: iki profilli sahte veri, `?s=ekipler` sahnesi.
- i18n anahtarları `src/lib/i18n/c.ts`.
- [ ] `npm run check` 0 hata 0 uyarı; ekran görüntüsüyle kontrol (TR ve EN).
- [ ] Commit: "Ekip seçici".

### Task 5: Doğrulama ve yayın

- [ ] Tüm çekirdek testleri, `npm run build`, Windows `cargo check`.
- [ ] README (TR/EN) 0.6 notu ve kullanım bölümü; test sayısı.
- [ ] Sürüm 0.6.0; commit "Sürüm 0.6.0"; push; Release iş akışını `v0.6.0` ile başlat; varlıkları doğrula.

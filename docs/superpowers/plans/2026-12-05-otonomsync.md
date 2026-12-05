# OtonomSync Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** İki Windows bilgisayar arasında seçili klasörü doğrudan (P2P) senkron tutan, Git motoruyla versiyonlayan ve satır bazlı birleştiren, Tauri arayüzlü hafif bir masaüstü uygulaması.

**Mimari:** Tüm mantık Tauri'den bağımsız `otonomsync-core` kütüphanesinde, böylece Linux CI'da test edilebilir. Sürümler git2 ile, proje dışında ayrı bir git-dir'de tutuluyor. Ağ iroh (QUIC) üzerinden. Protokol bir `AsyncRead + AsyncWrite` akışı üzerinde tanımlı, bu sayede testlerde bellek içi `tokio::io::duplex` ile iki uç birlikte çalıştırılabiliyor. `apps/desktop` sadece ince bir Tauri kabuğu ve Svelte arayüzü.

**Teknoloji:** Rust 2021 (stable ≥ 1.80), tokio, git2 (vendored libgit2), iroh, notify, ignore, serde + postcard, Tauri 2, Svelte 5 + Vite, tempfile (test).

**Spec:** `docs/superpowers/specs/2026-12-05-otonomsync-design.md`

## Global Kısıtlar

- Uygulama adı: **OtonomSync**. Veri klasörü: `%APPDATA%\OtonomSync\`. Hariç tutma dosyası: `.otonomsyncignore`.
- Debounce: değişiklikten sonra **20 sn** sessizlik → senkron. İlk değişiklikten **2 dk** sonra her durumda senkron. Süre ayarlanabilir, varsayılan 20 sn.
- Git config (her depo): `core.autocrlf=false`, `core.ignorecase=true`, `core.longpaths=true`.
- Kullanıcının klasöründe asla `.git` oluşturulmaz. Var olan `.git/` hiç okunmaz/yazılmaz.
- Varsayılan hariç tutma: `node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `*.tmp`, `.vs/`, `.idea/`, `desktop.ini`, `Thumbs.db`, `~$*`.
- Büyük dosya uyarı eşiği: **50 MB**.
- Boş commit atılmaz.
- Diske yazma her zaman geçici dosya + atomik rename. Yazmadan önce boyut+mtime kontrolü yapılır.
- Kilitli dosyada 5 deneme (100, 200, 400, 800, 1600 ms), sonra "bekleyen" olarak işaretlenir.
- Çakışma çözülene kadar o klasörde ağ senkronu durur, yerel commit'ler devam eder.
- Senkron kilidi: aynı anda iki istek gelirse node ID'si (bayt karşılaştırması) küçük olan yönetir.
- Pencere kapanınca WebView yok edilir. Boşta hedef < 40 MB RAM, ~%0 CPU.
- Arayüz dili Türkçe.
- **Sessiz veri kaybı yasak:** Birleştirilemeyen her durum `Conflict` olarak arayüze gider.

## İnceleme Odağı (Review Focus)

1. **Aynı dosya bir tarafta silinip diğerinde değiştirilmiş** → çakışma çıkmalı, dosya kaybolmamalı. Test: Görev 4 `delete_vs_modify_is_conflict`.
2. **Sadece harf değişen yeniden adlandırma (`Main.rs` → `main.rs`) Windows'ta** → tek dosya olarak kalmalı, çift kopya ya da silinme olmamalı. Test: Görev 5 `case_only_rename_applies_cleanly`.
3. **Karşıdan gelen dosya yazılırken kullanıcının o dosyayı kaydetmesi** → kullanıcının sürümü korunmalı, senkron yeniden başlamalı. Test: Görev 5 `aborts_when_file_changed_since_snapshot`.
4. **İki uç aynı anda senkron istemesi** → tek birleştirme commit'i olmalı, iki uç aynı HEAD'de bitmeli. Test: Görev 8 `simultaneous_requests_converge_to_one_head`.
5. **Bağlantı senkron ortasında kopması** → iki tarafın da çalışma ağacı tutarlı kalmalı, sonraki senkron tamamlanmalı. Test: Görev 8 `interrupted_session_recovers_on_next_sync`.

---

## Dosya Yapısı

```
otonomsync/
  Cargo.toml                      # workspace: crates/core, apps/desktop/src-tauri
  crates/core/
    Cargo.toml
    src/lib.rs                    # modül dışa aktarımları
    src/config.rs                 # Settings, FolderConfig, PeerInfo; JSON kalıcılık
    src/ignore.rs                 # IgnoreMatcher (varsayılanlar + .otonomsyncignore)
    src/debounce.rs               # Debouncer: saf zaman mantığı
    src/store.rs                  # Store: ayrı git-dir, commit, history, restore, gc
    src/merge.rs                  # three_way_merge, Conflict, resolve
    src/writer.rs                 # apply_tree: atomik yazma, mtime koruması, SelfWrites
    src/protocol.rs               # Msg enum, çerçeveleme
    src/session.rs                # run_session: kilit, nesne değişimi, birleştirme
    src/net.rs                    # iroh endpoint, eşleşme, bağlantı
    src/watcher.rs                # notify → filtre → Debouncer → tetik
    src/engine.rs                 # Engine: klasör başına durum makinesi, olaylar
    tests/                        # entegrasyon testleri
  apps/desktop/
    package.json, vite.config.ts, src/   # Svelte arayüz
    src-tauri/Cargo.toml, tauri.conf.json
    src-tauri/src/main.rs         # kurulum, tepsi, pencere yaşam döngüsü
    src-tauri/src/commands.rs     # Tauri komutları → Engine
```

---

### Görev 1: Workspace, ayarlar ve hariç tutma

**Dosyalar:**
- Oluştur: `Cargo.toml`, `crates/core/Cargo.toml`, `crates/core/src/{lib.rs,config.rs,ignore.rs}`, `.gitignore`
- Test: `crates/core/src/config.rs`, `crates/core/src/ignore.rs` (birim testleri)

**Arayüzler:**
- Üretir:
  - `pub struct FolderConfig { pub id: Uuid, pub path: PathBuf, pub debounce_secs: u64 /*20*/, pub max_wait_secs: u64 /*120*/ }`
  - `pub struct PeerInfo { pub node_id: [u8; 32], pub name: String }`
  - `pub struct Settings { pub device_name: String, pub secret_key: [u8; 32], pub peer: Option<PeerInfo>, pub folders: Vec<FolderConfig> }`
  - `impl Settings { pub fn load_or_create(dir: &Path) -> Result<Settings>; pub fn save(&self, dir: &Path) -> Result<()> }` (dosya: `dir/settings.json`, atomik yazma)
  - `pub struct IgnoreMatcher; impl IgnoreMatcher { pub fn new(root: &Path) -> Result<Self>; pub fn is_ignored(&self, rel: &Path, is_dir: bool) -> bool; pub fn reload(&mut self) -> Result<()> }`
  - `pub type Result<T> = anyhow::Result<T>;`

- [ ] **Adım 1: Workspace'i kur.** `crates/core` bağımlılıkları: `anyhow, serde{derive}, serde_json, uuid{v4,serde}, ignore, git2{vendored-libgit2}, tokio{full}, notify, postcard{alloc}, iroh, rand, tracing, blake3`. Dev: `tempfile`. `cargo build -p otonomsync-core` → başarılı.
- [ ] **Adım 2: Başarısız testleri yaz.**
  - `settings_roundtrip`: `load_or_create(tmp)` yeni dosya oluşturur, `secret_key` sıfır değildir. Kaydedilip tekrar yüklenen ayarlar eşittir.
  - `folder_defaults`: Yeni `FolderConfig` için `debounce_secs == 20` ve `max_wait_secs == 120`.
  - `ignores_defaults`: `node_modules/a.js`, `target/x`, `.git/HEAD`, `desktop.ini`, `~$doc.docx`, `a.tmp` → ignored. `src/main.rs` → değil.
  - `ignores_user_file`: Kökteki `.otonomsyncignore` içinde `*.log` varsa `out.log` → ignored. `reload()` sonrası dosyadan silinen kural artık uygulanmaz.
- [ ] **Adım 3:** `cargo test -p otonomsync-core` → FAIL.
- [ ] **Adım 4: Uygula.** `IgnoreMatcher`, `ignore::gitignore::GitignoreBuilder` kullanır. Varsayılanlar Global Kısıtlar'daki listedir.
- [ ] **Adım 5:** Testler PASS.
- [ ] **Adım 6: Commit** `feat(core): workspace, ayarlar ve hariç tutma`

### Görev 2: Debouncer (20 sn sessizlik, 2 dk tavan)

**Dosyalar:** Oluştur: `crates/core/src/debounce.rs`

**Arayüzler:**
- Üretir: `pub struct Debouncer { quiet: Duration, max_wait: Duration, first: Option<Instant>, last: Option<Instant> }`
  - `pub fn new(quiet: Duration, max_wait: Duration) -> Self`
  - `pub fn on_change(&mut self, now: Instant)`
  - `pub fn deadline(&self) -> Option<Instant>` = `min(last + quiet, first + max_wait)`. Bekleyen değişiklik yoksa `None`.
  - `pub fn poll(&mut self, now: Instant) -> bool`: `now >= deadline` ise `true` döner ve sıfırlanır.
  - `pub fn remaining(&self, now: Instant) -> Option<Duration>` (arayüzdeki geri sayım için)

- [ ] **Adım 1: Test yaz** (sahte `Instant`: `let t0 = Instant::now()` + ofsetler):
  - `fires_after_quiet`: değişiklik t0 → `poll(t0+19s)==false`, `poll(t0+20s)==true`, sonra `deadline()==None`.
  - `resets_on_new_change`: t0 ve t0+15s'de değişiklik → `poll(t0+34s)==false`, `poll(t0+35s)==true`.
  - `max_wait_caps`: t0'dan itibaren her 10 sn'de bir değişiklik (t0..t0+130s) → ilk `true` t0+120s'de.
  - `idle_never_fires`: değişiklik yoksa `poll` hep `false`.
- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** `feat(core): debounce (20 sn sessizlik, 2 dk tavan)`

### Görev 3: Store — ayrı git-dir, commit, geçmiş

**Dosyalar:** Oluştur: `crates/core/src/store.rs`. Test: `crates/core/tests/store.rs`

**Arayüzler:**
- Tüketir: `IgnoreMatcher` (Görev 1)
- Üretir:
  - `pub struct Store { repo: git2::Repository, root: PathBuf }`
  - `pub fn open_or_init(git_dir: &Path, work_tree: &Path) -> Result<Store>`: `RepositoryInitOptions::workdir_path`, global kısıtlardaki üç config değerini ayarlar, `.git/` kullanıcı klasöründe oluşmaz.
  - `pub fn commit_paths(&mut self, paths: &[PathBuf], ignore: &IgnoreMatcher, author: &str) -> Result<Option<git2::Oid>>`: Sadece verilen göreli yolları index'e ekler/çıkarır. Ağaç HEAD ile aynıysa `None` döner (boş commit yok).
  - `pub fn commit_full_scan(&mut self, ignore: &IgnoreMatcher, author: &str) -> Result<Option<Oid>>` (açılışta kullanılır)
  - `pub fn head(&self) -> Option<Oid>`
  - `pub fn history(&self, limit: usize) -> Result<Vec<CommitInfo>>`; `pub struct CommitInfo { pub id: Oid, pub author: String, pub time: i64, pub changed: Vec<FileChange> }`; `pub struct FileChange { pub path: PathBuf, pub kind: ChangeKind }`; `pub enum ChangeKind { Added, Modified, Deleted, Renamed { from: PathBuf } }`
  - `pub fn file_at(&self, commit: Oid, path: &Path) -> Result<Option<Vec<u8>>>`
  - `pub fn large_files(&self, paths: &[PathBuf], threshold: u64) -> Vec<PathBuf>` (eşik 50 MB)
  - `pub fn repo_size_bytes(&self) -> u64`; `pub fn maintenance(&self) -> Result<()>` (`git gc` eşdeğeri: libgit2'de gc yok, `git2` ile loose nesneleri `PackBuilder` ile tek pack'e yazıp loose'ları sil)

- [ ] **Adım 1: Test yaz:**
  - `no_dotgit_in_worktree`: `open_or_init` sonrası `work_tree.join(".git")` yok, config değerleri `autocrlf=false, ignorecase=true, longpaths=true`.
  - `existing_user_dotgit_untouched`: Çalışma ağacında `.git/HEAD` dosyası varken full scan yapılınca commit ağacında `.git` yok ve dosyanın içeriği aynı.
  - `no_empty_commit`: Aynı yollarla ikinci `commit_paths` → `None`.
  - `crlf_preserved`: `"a\r\nb\r\n"` içerikli dosya commit edilip `file_at` ile okununca baytlar aynı.
  - `history_lists_changes`: ekle → değiştir → sil. `history(10)` sırasıyla `Deleted, Modified, Added` içerir.
  - `ignored_paths_skipped`: `node_modules/x.js` verilse bile commit'e girmez.
- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** `feat(core): ayrı git-dir ile sürüm deposu`

### Görev 4: Üç yollu birleştirme ve çakışmalar

**Dosyalar:** Oluştur: `crates/core/src/merge.rs`. Test: `crates/core/tests/merge.rs`

**Arayüzler:**
- Tüketir: `Store` (Görev 3)
- Üretir:
  - `pub enum MergeOutcome { UpToDate, FastForward(Oid), Clean(Oid /*merge commit*/), Conflicted(Vec<Conflict>) }`
  - `pub struct Conflict { pub path: PathBuf, pub kind: ConflictKind, pub ours: Option<Vec<u8>>, pub theirs: Option<Vec<u8>>, pub base: Option<Vec<u8>>, pub hunks: Vec<Hunk> }`
  - `pub enum ConflictKind { Text, Binary, DeleteModify { deleted_by_us: bool } }`
  - `pub struct Hunk { pub id: usize, pub ours: Vec<String>, pub theirs: Vec<String>, pub base: Vec<String> }`
  - `pub enum HunkChoice { Ours, Theirs, Both, Custom(String) }`
  - `pub enum Resolution { Text(Vec<(usize, HunkChoice)>), KeepOurs, KeepTheirs, KeepBoth /* theirs `ad (arkadaş).uzantı` olarak */ }`
  - `impl Store { pub fn merge_with(&mut self, theirs: Oid, author: &str) -> Result<MergeOutcome>; pub fn resolve(&mut self, theirs: Oid, resolutions: &[(PathBuf, Resolution)], author: &str) -> Result<Oid> }`
  - Commit ebeveyn sırası her zaman `[ours, theirs]`, HEAD'i sadece yöneten taraf ilerletir (Görev 8).
- Not: Ağaç birleştirmesi `Repository::merge_commits` ile yapılır. Metin hunk'ları için çakışan girdilerde `git2::merge_file` kullanılır ve sonuç `<<<<<<<` işaretleri ayrıştırılarak `Hunk`'lara çevrilir. İşaretler hiçbir zaman çalışma ağacına yazılmaz. İkili dosya tespiti: ilk 8000 baytta NUL varsa binary.

- [ ] **Adım 1: Test yaz** (iki klon arasında gerçek commit'lerle):
  - `different_lines_merge_clean`: Taban 5 satır. Biz 1. satırı, onlar 5. satırı değiştirdik → `Clean`, sonuçta ikisi de var.
  - `same_line_conflicts_with_hunk`: İki taraf 3. satırı farklı değiştirdi → `Conflicted` ve tek `Hunk { ours:["x"], theirs:["y"], base:["c"] }`.
  - `resolve_text_choices`: Önceki çakışmayı `Both` ile çöz → dosya `x\ny` içerir, HEAD'in iki ebeveyni var.
  - `binary_conflict_keep_both`: İki taraf aynı `.png`'yi değiştirdi → `ConflictKind::Binary`. `KeepBoth` sonrası `logo.png` ve `logo (arkadaş).png` var.
  - `delete_vs_modify_is_conflict`: Biz sildik, onlar değiştirdi → `DeleteModify{deleted_by_us:true}`. `KeepTheirs` → dosya geri gelir.
  - `fast_forward_when_behind`: Bizde yeni commit yok → `FastForward(theirs)`.
- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** `feat(core): üç yollu birleştirme ve çakışma çözümü`

### Görev 5: Güvenli diske yazma

**Dosyalar:** Oluştur: `crates/core/src/writer.rs`. Test: `crates/core/tests/writer.rs`

**Arayüzler:**
- Tüketir: `Store`
- Üretir:
  - `pub struct Snapshot(HashMap<PathBuf, (u64 /*size*/, i128 /*mtime ns*/)>)`; `pub fn snapshot(root: &Path, paths: &[PathBuf]) -> Result<Snapshot>`
  - `pub struct SelfWrites` (`Mutex<HashMap<PathBuf, (blake3 hash, Instant)>>`, girdiler 5 sn sonra düşer). `pub fn record(&self, path, hash)`, `pub fn is_self(&self, path: &Path, current_hash: &[u8;32]) -> bool`
  - `pub enum ApplyResult { Done, Aborted { changed: PathBuf }, Pending(Vec<PathBuf> /*kilitli*/) }`
  - `pub fn apply_tree(store: &Store, from: Option<Oid>, to: Oid, snap: &Snapshot, self_writes: &SelfWrites) -> Result<ApplyResult>`: `from→to` farkını uygular. Her dosyadan önce snapshot'la karşılaştırır, değişmişse `Aborted` döner ve hiçbir değişiklik yapılmaz (ilk dosyadan önce de kontrol edilir). Yazma: aynı dizinde `.otonomsync-tmp-<rand>` → `std::fs::rename` (Windows'ta MoveFileEx REPLACE_EXISTING). Kilit hatasında (`ERROR_SHARING_VIOLATION`=32, `ERROR_LOCK_VIOLATION`=33) global kısıtlardaki bekleme dizisi uygulanır, sonra `Pending`.
  - Harf değişikliği yeniden adlandırması: önce geçici ada, sonra hedef ada rename.

- [ ] **Adım 1: Test yaz:**
  - `applies_add_modify_delete`
  - `aborts_when_file_changed_since_snapshot`: Snapshot'tan sonra dosyaya yaz → `Aborted`, dosya kullanıcının içeriğinde, diğer dosyalar değişmemiş.
  - `no_partial_files_left`: Uygulama sonrası `.otonomsync-tmp-*` dosyası yok.
  - `self_writes_recorded`: Yazılan her dosya `is_self` ile `true`.
  - `case_only_rename_applies_cleanly`: `Main.rs` → `main.rs` farkı uygulanınca dizinde tek dosya `main.rs` (Windows'ta çalışır, Linux'ta `#[cfg(windows)]`).
  - `locked_file_pending` (`#[cfg(windows)]`): `share_mode(0)` ile açık dosya → `Pending([path])`.
- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS (Linux'ta; Windows testleri Görev 13'te).
- [ ] **Adım 5: Commit** `feat(core): atomik ve korumalı diske yazma`

### Görev 6: Geri yükleme (restore)

**Dosyalar:** Değiştir: `crates/core/src/store.rs`. Test: `crates/core/tests/store.rs`

**Arayüzler:**
- Üretir: `impl Store { pub fn restore_file(&mut self, from: Oid, path: &Path, author: &str) -> Result<Oid>; pub fn restore_all(&mut self, from: Oid, author: &str) -> Result<Oid> }`. Geri yükleme geçmişi silmez, eski içerikle **yeni commit** atar ve diske Görev 5'teki `apply_tree` ile yazar.

- [ ] **Adım 1: Test yaz:** `restore_file_creates_new_commit` (eski içerik diskte, history uzunluğu +1), `restore_all_brings_back_deleted`.
- [ ] **Adım 2–4:** FAIL → uygula → PASS.
- [ ] **Adım 5: Commit** `feat(core): dosya ve klasör geri yükleme`

### Görev 7: Protokol

**Dosyalar:** Oluştur: `crates/core/src/protocol.rs`

**Arayüzler:**
- Üretir:
  - `pub const ALPN: &[u8] = b"otonomsync/1";`
  - `#[derive(Serialize, Deserialize)] pub enum Msg { Hello { folder: Uuid, head: Option<[u8;20]>, wants_sync: bool, node: [u8;32] }, LockGranted, LockDenied, Have { commits: Vec<[u8;20]> }, Pack { data: Vec<u8> }, NewHead { head: [u8;20] }, Done, Error(String) }`
  - `pub async fn send<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg) -> Result<()>` (4 bayt BE uzunluk + postcard), `pub async fn recv<R: AsyncRead + Unpin>(r: &mut R) -> Result<Msg>`. Mesaj üst sınırı 512 MB, aşılırsa hata.
  - `impl Store { pub fn build_pack(&self, have: &[Oid], want: Oid) -> Result<Vec<u8>>; pub fn ingest_pack(&self, data: &[u8]) -> Result<()>; pub fn ancestry(&self, tip: Oid, limit: usize) -> Result<Vec<Oid>> }` (PackBuilder `insert_walk` + karşının sahip olduklarını `hide`; alım `odb.packwriter()`)

- [ ] **Adım 1: Test:** `roundtrip_all_variants` (duplex üzerinden), `rejects_oversized_frame`, `pack_transfers_only_missing` (iki depo, ortak ata + 1 yeni commit → ingest sonrası alıcıda commit var, pack boyutu tam geçmişten küçük).
- [ ] **Adım 2–4:** FAIL → uygula → PASS.
- [ ] **Adım 5: Commit** `feat(core): senkron protokolü ve pack aktarımı`

### Görev 8: Senkron oturumu (kilit + birleştirme)

**Dosyalar:** Oluştur: `crates/core/src/session.rs`. Test: `crates/core/tests/session.rs`

**Arayüzler:**
- Tüketir: Görev 3, 4, 5, 7
- Üretir:
  - `pub struct Side<'a> { pub store: &'a mut Store, pub node: [u8;32], pub wants_sync: bool, pub author: String, pub self_writes: &'a SelfWrites, pub paused_for_conflict: bool }`
  - `pub enum SessionOutcome { Synced { head: Oid }, NothingToDo, Conflicted(Vec<Conflict>), PeerPaused, Aborted /*kullanıcı yazdı, tekrar dene*/ }`
  - `pub async fn run_session<S: AsyncRead + AsyncWrite + Unpin>(side: Side<'_>, stream: S) -> Result<SessionOutcome>`
- Algoritma (karar verilmiş):
  1. İki taraf `Hello` gönderir. Yönetici = `wants_sync` olan taraf. İkisi de istiyorsa `node` küçük olan. Diğeri `LockGranted` ile onaylar. Taraflardan biri `paused_for_conflict` ise `PeerPaused`/`Conflicted` olarak biter, ağ senkronu yapılmaz.
  2. Yönetici olmayan taraf, `ancestry(head, 1000)` ile `Have` gönderir. Yönetici eksik nesneleri ister (yine `Have` + `Pack` ile, karşılıklı).
  3. Yönetici `merge_with(their_head)` çalıştırır. `Conflicted` → karşıya `Error("conflict")` yerine `Done` gönderir ve kendi tarafında çakışma durumuna geçer (karşı taraf değişmeden kalır). `Clean`/`FastForward` → `apply_tree` ile diske yazar. `Aborted` ise HEAD'i geri alır ve `Aborted` döner. Ardından yeni commit'leri `Pack` + `NewHead` ile gönderir.
  4. Diğer taraf `NewHead`'i alınca kendisi FF olmalıdır (ata kontrolü). Snapshot + `apply_tree` uygular, HEAD'i ilerletir. `Aborted` ise HEAD'i eski bırakır, sonraki senkron düzeltir.
  5. HEAD'ler ancak diske yazma başarılıysa ilerler. Kopan bağlantıda yarım kalan oturum HEAD'i değiştirmemiş olur.

- [ ] **Adım 1: Test** (iki geçici depo, `tokio::io::duplex`, iki `run_session` `tokio::join!` ile):
  - `one_side_changes_ff`: A değişti → iki taraf aynı HEAD, B'nin diskinde dosya var.
  - `both_change_different_lines_merge`: Tek birleştirme commit'i, iki disk eşit.
  - `simultaneous_requests_converge_to_one_head`: İki taraf da `wants_sync=true` ve farklı değişiklikler → iki HEAD aynı Oid, toplam birleştirme commit sayısı 1. Hemen ardından ikinci bir oturum `NothingToDo`.
  - `same_line_conflict_pauses_leader_only`: Yönetici `Conflicted` alır, karşı tarafın diski değişmez. Çözüm (`resolve`) sonrası yeni oturum `Synced`.
  - `interrupted_session_recovers_on_next_sync`: Duplex `NewHead`'den önce düşürülür → iki tarafın da diski kendi HEAD'iyle tutarlı. Yeni oturum `Synced`.
- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** `feat(core): kilitli senkron oturumu`

### Görev 9: Ağ ve eşleşme (iroh)

**Dosyalar:** Oluştur: `crates/core/src/net.rs`. Test: `crates/core/tests/net.rs`

**Arayüzler:**
- Tüketir: `Settings`, `PeerInfo`, `ALPN`, `run_session`
- Üretir:
  - `pub struct Net { endpoint: iroh::Endpoint }`; `pub async fn start(secret: [u8;32]) -> Result<Net>` (ALPN kayıtlı)
  - `pub fn pairing_code(&self) -> String`: Node ID + adres bilgisi (ticket) için base32, 6 haneli tek kullanımlık doğrulama kodu ekli
  - `pub async fn pair_accept(&self, expected_code: &str) -> Result<PeerInfo>` / `pub async fn pair_join(&self, code: &str, my_name: &str) -> Result<PeerInfo>`
  - `pub async fn connect(&self, peer: &PeerInfo) -> Result<impl AsyncRead + AsyncWrite>`, `pub async fn accept(&self) -> Result<(PeerInfo, impl AsyncRead + AsyncWrite)>`. Eşleşmiş `node_id` dışındaki bağlantılar **reddedilir**.
  - `pub fn peer_online(&self) -> watch::Receiver<bool>` (15 sn'de bir hafif ping, kapalıyken bağlantı denemesi 30 sn aralıkla)

- [ ] **Adım 1: Test** (iki endpoint, aynı süreçte, localhost, relay kapalı): `pair_then_connect`, `rejects_unpaired_node`, `wrong_code_rejected`, `session_over_iroh` (Görev 8'in FF senaryosu gerçek bağlantıyla).
- [ ] **Adım 2–4:** FAIL → uygula → PASS.
- [ ] **Adım 5: Commit** `feat(core): iroh ile eşleşme ve bağlantı`

### Görev 10: İzleyici ve Engine

**Dosyalar:** Oluştur: `crates/core/src/watcher.rs`, `crates/core/src/engine.rs`. Test: `crates/core/tests/engine.rs`

**Arayüzler:**
- Tüketir: hepsi
- Üretir:
  - `pub enum FolderState { Idle, Waiting { remaining_secs: u64 }, Syncing, Synced { at: i64 }, Conflict(Vec<Conflict>), PeerOffline, Pending(Vec<PathBuf>), Error(String) }`
  - `pub enum EngineEvent { State { folder: Uuid, state: FolderState }, LargeFile { folder: Uuid, path: PathBuf }, NoisyFile { folder: Uuid, path: PathBuf }, PeerOnline(bool) }`
  - `pub struct Engine`; `pub async fn start(data_dir: PathBuf) -> Result<(Engine, mpsc::Receiver<EngineEvent>)>`
  - `impl Engine { pub async fn sync_now(&self, folder: Uuid); pub async fn add_folder(&self, path: PathBuf, as_source: bool) -> Result<Uuid>; pub async fn remove_folder(&self, id: Uuid); pub async fn history(&self, folder: Uuid, limit: usize) -> Result<Vec<CommitInfo>>; pub async fn resolve(&self, folder: Uuid, res: Vec<(PathBuf, Resolution)>) -> Result<()>; pub async fn restore(&self, folder: Uuid, commit: Oid, path: Option<PathBuf>) -> Result<()>; pub async fn pairing_code(&self) -> String; pub async fn pair_join(&self, code: &str) -> Result<()>; pub async fn set_debounce(&self, folder: Uuid, secs: u64) }`
- Davranış (karar verilmiş):
  - Watcher: `notify::RecommendedWatcher` (Windows'ta ReadDirectoryChangesW), recursive. Olaylar `HashSet<PathBuf>`'te birleşir. Hariç tutulanlar ve `SelfWrites::is_self` olanlar atılır. `.otonomsyncignore` değişirse `reload`.
  - Kalan yollar `Debouncer::on_change`'e gider. Tick 1 sn (sadece `deadline` varken, yoksa uyur, böylece boşta CPU ~0). Tetikte `commit_paths` → peer çevrim içiyse `run_session`.
  - Aynı yol 2 dk penceresinde 3 kez tavan tetiklemesine sebep olduysa `NoisyFile` olayı gönderilir.
  - Açılışta `commit_full_scan`. Peer çevrim içi olunca ve bekleyen commit varsa senkron.
  - `Aborted` → 2 sn sonra tek tekrar. `Pending` → 30 sn sonra tekrar.
  - `add_folder(as_source=false)`: Klasör boş değilse `Err("klasör boş değil")` döner. Arayüz kullanıcıya sorup `as_source` ile tekrar çağırır (ilk eşleşme kuralı).
  - Haftada bir, 10 dk hareketsizlikten sonra `maintenance()`.

- [ ] **Adım 1: Test:** `change_triggers_commit_after_debounce` (`debounce_secs=1`, `max_wait_secs=3` ile), `self_writes_do_not_retrigger` (karşıdan gelen değişiklik sonrası 3 sn içinde yeni commit yok), `ignored_change_no_commit`, `non_empty_target_folder_rejected`.
- [ ] **Adım 2–4:** FAIL → uygula → PASS.
- [ ] **Adım 5: Commit** `feat(core): izleyici ve senkron motoru`

### Görev 11: Tauri kabuğu ve tepsi

**Dosyalar:** Oluştur: `apps/desktop/src-tauri/{Cargo.toml,tauri.conf.json,build.rs}`, `src/main.rs`, `src/commands.rs`

**Arayüzler:**
- Tüketir: `Engine`, `EngineEvent`
- Üretir (frontend'in çağırdığı komutlar, isimler sabit): `sync_now(folderId)`, `add_folder(path, asSource)`, `remove_folder(folderId)`, `get_history(folderId, limit)`, `resolve_conflicts(folderId, resolutions)`, `restore(folderId, commitId, path?)`, `get_pairing_code()`, `pair_join(code)`, `set_debounce(folderId, secs)`, `get_settings()`. Olay: `engine-event` (EngineEvent JSON).
- Davranış: Tek örnek (`tauri-plugin-single-instance`), Windows başlangıcında açılma (`tauri-plugin-autostart`, ayarlardan). Tepsi ikonu 4 durum: yeşil (senkron), mavi (bekliyor/senkronlanıyor), kırmızı (çakışma), gri (peer çevrim dışı). Tepsi menüsü: Aç, Şimdi senkronla, Çıkış. **Pencere kapatılınca `window.destroy()`**, tepsiden "Aç" ile yeniden oluşturulur.

- [ ] **Adım 1:** `cargo tauri dev` → pencere açılıyor, `get_settings` sonuç döndürüyor.
- [ ] **Adım 2:** Pencereyi kapat → süreç çalışmaya devam ediyor, WebView2 alt süreçleri sonlanmış (Görev Yöneticisi'nde `msedgewebview2.exe` yok).
- [ ] **Adım 3: Commit** `feat(desktop): Tauri kabuğu ve sistem tepsisi`

### Görev 12: Arayüz (Svelte)

**Dosyalar:** `apps/desktop/src/{App.svelte, lib/api.ts, lib/stores.ts, routes/Pano.svelte, routes/Gecmis.svelte, routes/Cakisma.svelte, routes/Ayarlar.svelte, routes/Eslesme.svelte, app.css}`

**Arayüzler:** Tüketir: Görev 11 komutları/olayları. `lib/api.ts` her komutu tipli bir fonksiyonla sarar. `lib/stores.ts` `engine-event`'i dinleyip klasör durumlarını tutar.

- Tasarım (karar verilmiş): Koyu tema (`#0b0d12` zemin), cam kartlar (`backdrop-filter: blur(16px)`, %6 beyaz kenarlık), vurgu rengi elektrik mavisi `#5b8cff`, yazı tipi Inter (gömülü). Geçişler 150–250 ms. Pencere çerçevesiz, özel başlık çubuğu.
- **Eşleşme:** İlk açılışta. "Kod oluştur" (kod + kopyala butonu) / "Kod gir".
- **Pano:** Klasör kartları. Durum rozeti, son senkron ("2 dk önce"), `Waiting` durumunda dairesel geri sayım, büyük "Senkronla" butonu, peer çevrim içi göstergesi. `LargeFile`/`NoisyFile` için "hariç tut" önerili bildirim.
- **Geçmiş:** Dikey zaman çizelgesi (kim, ne zaman, dosyalar). Dosyaya tıklayınca satır diff'i, "Bu dosyayı geri yükle", "Klasörü bu sürüme döndür" (onay penceresiyle).
- **Çakışma:** Sol "Benim", sağ "Arkadaşın", her hunk için 4 buton (Benimki / Onunki / İkisi / Düzenle). Binary ve silme/değiştirme için 3 büyük seçenek. Tüm çakışmalar seçilmeden "Uygula" pasif.
- **Ayarlar:** Klasör ekle/çıkar, debounce saniyesi, `.otonomsyncignore` düzenleyici, Windows'la başlat, depo boyutu.

- [ ] **Adım 1:** Ekranları yaz. `npm run check` (svelte-check) hatasız.
- [ ] **Adım 2: Elle doğrula** (`cargo tauri dev`, iki ayrı veri klasörüyle iki örnek: `OTONOMSYNC_DATA_DIR` ortam değişkeni): eşleş → klasör ekle → dosya değiştir → geri sayım görünür → karşıda dosya → aynı satırı iki tarafta değiştir → çakışma ekranı → çözüm → geçmişte görünür → geri yükle.
- [ ] **Adım 3: Commit** `feat(desktop): arayüz ekranları`

### Görev 13: Windows doğrulama ve sürüm paketi

**Dosyalar:** `.github/workflows/ci.yml` (ubuntu: core testleri. windows-latest: core testleri + `cargo tauri build`), `README.md` (Türkçe kurulum ve eşleşme anlatımı)

- [ ] **Adım 1:** Windows CI'da `#[cfg(windows)]` testleri (`case_only_rename_applies_cleanly`, `locked_file_pending`) PASS.
- [ ] **Adım 2: Performans kontrolü** (Windows, pencere kapalı, 10 dk boşta): Çalışan süreç RAM'i < 40 MB, CPU ortalaması < %0,1. 5.000 dosyalı klasörde açılış taraması < 3 sn. Sonuçlar README'ye yazılır.
- [ ] **Adım 3:** `cargo tauri build` → NSIS kurulum dosyası < 15 MB.
- [ ] **Adım 4: Commit** `chore: Windows CI, paketleme ve README`

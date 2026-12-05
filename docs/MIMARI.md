# Mimari

OtonomSync iki katmandan oluşur. Tüm senkron mantığı `crates/core` içindedir ve arayüzden bağımsız olarak test edilir. `apps/desktop` ise bu motoru çalıştıran ince bir Tauri kabuğu ve Svelte arayüzüdür.

```
┌─────────────── Bilgisayar A ───────────────┐            ┌──────── Bilgisayar B ────────┐
│ Svelte arayüz  ⇄  Tauri komutları/olayları  │            │            (aynısı)           │
│                     │                       │            │                               │
│ Engine ─┬─ İzleyici (notify) + Debouncer    │            │                               │
│         ├─ Store (git2, ayrı git-dir)        │   iroh     │                               │
│         ├─ Birleştirme (git2 + diffy)        │◄──QUIC────►│                               │
│         ├─ Güvenli yazma (writer)            │  şifreli   │                               │
│         └─ Ağ (iroh) + Oturum (session)      │            │                               │
└─────────────────────────────────────────────┘            └───────────────────────────────┘
```

## Modüller (`crates/core/src`)

| Modül | Görevi |
|---|---|
| `config.rs` | Ayarlar (`settings.json`): cihaz adı, gizli anahtar, eşleşilen cihaz, klasörler. Atomik yazılır. |
| `ignore.rs` | Varsayılan hariç tutma listesi + `.otonomsyncignore` (gitignore sözdizimi). |
| `debounce.rs` | 20 sn sessizlik / 2 dk tavan zamanlayıcısı. Saf mantık, zamanı dışarıdan alır. |
| `store.rs` | Sürüm deposu. Bare git deposu `%APPDATA%\OtonomSync\repos\<id>.git` altında durur, çalışma ağacı sadece bellekte kullanıcı klasörüne bağlanır, yani klasöre `.git` yazılmaz. Commit, geçmiş, bakım (gevşek nesneleri pack'leme). |
| `merge.rs` | Üç yollu birleştirme. Ağaç seviyesinde git2, çakışan metin dosyalarında diffy (diff3) ile hunk'lar. Çözüm türleri: metin seçimleri, benimki/onunki/ikisi. |
| `writer.rs` | Diske güvenli yazma: yol doğrulama, önce silmeler sonra yazmalar, geçici dosya + atomik rename, her işlemden hemen önce snapshot kontrolü, kilitli dosyada bekleme, `SelfWrites` (kendi yazdıklarımızı izleyiciden gizleme). |
| `restore.rs` | Dosya/klasör geri yükleme. Geçmişi silmez, yeni commit atar. |
| `protocol.rs` | Uzunluk önekli postcard mesajları. Pack'ler 1 MB'lık parçalarla akar. |
| `session.rs` | Bir senkron oturumu: tanışma, sahip olunanlar, eksik nesneler, birleştirme (sadece yöneticide), yeni HEAD. |
| `net.rs` | iroh uç noktası, eşleşme, bağlantı, varlık kontrolü. |
| `watcher.rs` | Dosya sistemi izleyicisi (Windows'ta ReadDirectoryChangesW). |
| `team.rs` | Takım alanının dosya düzeni: `name.txt`, `members/<kimlik>.json`, `removed/<kimlik>`, `folders/<uuid>.json`, `chat/<kimlik>.jsonl`. Her dosyayı tek üye yazar, okuyucular birleştirmeye hoşgörülüdür. |
| `engine.rs` | Her şeyi yöneten motor: klasör döngüleri, takım alanı, üyeler, davet, durum alışverişi, gelen bağlantılar, olaylar. |

## Senkron oturumu

```
A (yönetici)                                   B (takipçi)
  Hello{klasör, HEAD, istiyor, node} ─────────►
  ◄──────────────────────────────────── Hello
  Have{son 1000 commit} ─────────────────────►
  ◄───────────────────────────────────── Have
  PackChunk… (B'de olmayanlar) ───────────────►
  ◄─────────────────────────── PackChunk… (A'da olmayanlar)
  birleştir → diske yaz → HEAD ilerlet
  PackChunk… (birleştirme commit'i) ──────────►
  NewHead ───────────────────────────────────►   diske yaz → HEAD ilerlet
```

- **Yönetici seçimi:** Senkron isteyen taraf yönetir. İkisi de istiyorsa node kimliği küçük olan yönetir. Karar iki tarafta da aynı Hello'lardan hesaplandığı için ek mesaj gerekmez ve tek bir birleştirme commit'i oluşur.
- **Çakışma:** Yönetici çakışma bulursa karşıya `Error("paused")` gönderir. Takipçi "karşıda çakışma var" durumuna geçer, diski değişmez. Çakışma çözülene kadar o klasörde ağ senkronu durur, yerel commit'ler devam eder.
- **Bağlantı koparsa:** HEAD sadece diske yazma başarılı olduktan sonra ilerler. Yarıda kalan oturumdan sonra iki tarafın diski kendi HEAD'iyle tutarlıdır ve sonraki oturum kaldığı yerden tamamlar.

## Ekip modu

- **Takım alanı**, uygulamanın kendi yönettiği gizli bir klasördür (`%APPDATA%\OtonomSync\team\<takım>`). Üye listesi, paylaşılan klasörler ve sohbet burada dosya olarak durur ve diğer klasörlerle aynı senkron motoruyla yayılır. Bu sayede çevrim dışı bir üye, açıldığında hem dosyaları hem mesajları alır.
- Çakışma çıkmasın diye her kaydı tek bir üye yazar: herkes sadece kendi sohbet dosyasına ekler, üye kaydını davet eden yazar. Yine de çakışma olursa takım alanı **kayıpsız** otomatik çözülür (metinde ikisi de, diğerlerinde ikisini sakla).
- Senkron üyeler arasında **ikişerli** oturumlarla olur. Bir oturum HEAD'i ilerletirse değişiklik diğer üyelere de iletilir. Böylece iki üye doğrudan bağlanamasa bile değişiklik aradaki üye üzerinden ulaşır.
- **Durum alışverişi** (dakikada bir ve kendi durumumuz değişince): ad, katılınan klasörler, henüz gönderilmemiş dosya adları, bilinen üye adresleri. Bir üye bizdeki bir klasöre yeni katıldıysa o klasör hemen senkronlanır.
- **Elle senkron:** Otomatik senkronu kapalı bir klasör, dışarıdan başlatılan oturumları "elle modda" diyerek reddeder ve hiçbir şeyi değiştirmez. Kullanıcı **Senkronla**'ya bastığında oturumları kendisi başlatır, değişiklikler iki yönde de akar.
- **Eski sürümden geçiş:** 0.1'de eşleşmiş iki cihaz, iki kimlikten türetilen aynı takım kimliğiyle otomatik olarak aynı ekibe alınır.

## Veri kaybını önleyen kurallar

1. **HEAD, index ve disk birlikte ilerler.** `set_head` index'i yeni ağaçla eşitler. HEAD sadece `apply_tree` tamamen başarılıysa ilerler.
2. **Dokunulacak her dosya önce doğrulanır.** Diskteki içerik ya eski HEAD'le ya da hedefle aynı olmalıdır (hash ile). Aksi halde kullanıcının henüz commit'lenmemiş bir değişikliği vardır ve oturum `Aborted` olur, hiçbir şey ezilmez.
3. **Yazma anında tekrar kontrol.** Her rename/remove denemesinden hemen önce dosyanın boyutu ve değiştirilme zamanı snapshot'la karşılaştırılır.
4. **Okunamayan klasör boş sayılmaz.** Klasör yoksa ya da bir alt dizin okunamıyorsa tarama hata verir ve "her şeyi sil" commit'i oluşmaz.
5. **Hariç tutma silme değildir.** Takipteki bir dosya sonradan hariç tutulursa geçmişte kalır, karşı tarafta silinmez.
6. **Dosyalar bayt bayt aktarılır.** Kullanıcının `.gitattributes`'ı (satır sonu, `ident` vb.) uygulanmaz.
7. **Geri yükleme ve kaldırma geçmişi silmez.** Kaldırılan klasörün deposu `repos/kaldirildi-<id>-<zaman>.git` olarak kenara alınır.

## Kaynak kullanımı

- Klasör döngüsü boştayken hiçbir zamanlayıcı kurmaz, sadece dosya olayı ya da uyandırma bekler.
- Karşı tarafın çevrim içi olup olmadığı, tüm klasörler için dakikada bir tek hafif bağlantıyla kontrol edilir. Karşı taraf çevrim içi olunca klasörler bir kez senkronlanır.
- Bekleyen değişiklik varken ve karşı taraf kapalıyken 30 sn'de bir tekrar denenir. Hatalarda bekleme 2 sn'den 5 dk'ya kadar ikiye katlanır.
- Pack'ler geçici dosya üzerinden 1 MB'lık parçalarla akar. Bellek kullanımı klasör boyutundan bağımsızdır.
- Pencere kapanınca WebView yok edilir. Otomatik başlatmada pencere hiç oluşturulmaz.
- Açılışta tam tarama, index'in boyut/zaman önbelleği sayesinde sadece değişen dosyaları yeniden okur.

## Testler

```bash
cargo test -p otonomsync-core
```

| Dosya | Kapsam |
|---|---|
| `tests/store.rs` | Ayrı git-dir, boş commit yok, CRLF korunması, geçmiş, eksik klasör, hariç tutma, geri yükleme |
| `tests/merge.rs` | Farklı/aynı satır, silme-değiştirme, ekleme-ekleme, ikili dosya, benzersiz ad, değişmiş çakışma |
| `tests/writer.rs` | Atomik yazma, snapshot koruması, harf değişikliği, güvensiz yollar, kilitli dosya (Windows) |
| `tests/protocol.rs` | Mesajlar, çerçeve sınırı, sadece eksik nesneler, parçalı pack |
| `tests/session.rs` | Tek/iki taraflı değişiklik, eşzamanlı istek, çakışma, kopan bağlantı, yarım uygulama, hariç tutma |
| `tests/net.rs` | Eşleşme, yanlış kod, deneme sınırı, tek kullanımlık bilet, ad süzme, eşleşmemiş cihaz, varlık kontrolü |
| `tests/engine.rs` | Debounce, hariç tutma, iki ve üç motorun ekip olarak uçtan uca senkronu, sohbet, üye çıkarma, davet ömrü, elle senkron, geri yükleme |
| `tests/team.rs` | Takım alanı dosya düzeni, birleştirilmiş dosyaları okuma, sohbet sıralaması |
| `tests/fuzz.rs` | 2 ve 3 cihazlı rastgele düzenle/sil/senkronla/çakışma senaryoları: yakınsama, disk = HEAD, sıfır sürüm kaybı |

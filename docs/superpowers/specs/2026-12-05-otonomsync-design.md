# OtonomSync — Tasarım Dokümanı (v2)

*Tarih: 5 Aralık 2026 · Durum: Onay bekliyor*
*v2: isim ve platform netleşti, mantık/optimizasyon kontrolü sonrası düzeltmeler eklendi (Bölüm 13).*

## 1. Amaç ve neden

Eren ve arkadaşı ortak bir kod projesi (otonomkod) üzerinde çalışıyor ve dosyaları şu an paylaşılan bir OneDrive klasörüyle aktarıyorlar. OneDrive istenmeyen klasörleri (Masaüstü, Belgeler, Resimler) de yedeklemeye çalıştı, masaüstü arka planını bozdu ve genel olarak kontrol edilemez hâle geldi.

Hedef: **sadece seçilen klasörü** iki bilgisayar arasında senkron tutan, her değişikliğin geçmişini saklayan, çok hafif çalışan, modern ve "prestijli" görünen kendi masaüstü uygulamaları.

## 2. Hedefler

- **İki kullanıcı, iki cihaz:** Sadece Eren ve arkadaşı kullanacak. Hesap/kayıt sistemi olmayacak, cihazlar bir kere eşleşip birbirini tanıyacak.
- **Seçili klasör senkronu:** Kullanıcı bir (ya da birkaç) klasör seçer, sadece o senkronlanır. Başka hiçbir yere dokunulmaz.
- **Doğrudan bağlantı:** Senkron sadece iki bilgisayar da açıkken yapılır. Arada sunucu ya da bulut yok.
- **Manuel senkron:** Arayüzde "Senkronla" butonu olur. Karşı taraf çevrim içiyse hemen senkronlar.
- **Otomatik senkron (debounce):** Klasörde değişiklik algılanınca 20 saniyelik sayaç başlar. Sayaç devam ederken yeni değişiklik gelirse sıfırlanır. 20 saniye sessiz geçerse senkron başlar. İlk değişiklikten 2 dakika geçtiyse sayaç beklenmeden senkron yapılır (bkz. 13.3). Karşı taraf çevrim dışıysa bekler ve bağlantı kurulunca senkronlar.
- **Versiyon geçmişi:** Her senkron bir sürüm olarak kaydedilir. Kullanıcı geçmişi görebilir, dosya bazında farkları inceleyebilir ve tek dosyayı ya da tüm klasörü eski bir sürüme döndürebilir.
- **Satır bazlı birleştirme:** İki taraf aynı dosyanın farklı satırlarını değiştirdiyse otomatik birleşir. Aynı satır değiştiyse arayüzde iki sürüm yan yana gösterilir ve kullanıcı her çakışma için seçim yapar (benimki / onunki / ikisi de / elle düzenle).
- **Aşırı hafif:** Rust. Boştayken neredeyse sıfır CPU, düşük RAM.
- **Modern, prestijli arayüz.**

## 3. Hedef olmayanlar

- İkiden fazla kullanıcı, ekipler, izin sistemleri
- Bulut yedekleme ya da biri kapalıyken değişikliği bekletecek ara sunucu
- Mobil uygulama
- Kullanıcının kendi Git kullanımının yerini almak

## 4. Başarısızlık sayılacak durumlar

Çalışsa bile bunlar olursa proje başarısız sayılır:

- **Sessiz veri kaybı.** Herhangi bir senkron, kullanıcının bilmediği şekilde bir değişikliği silerse proje başarısızdır. Birleştirilemeyen her durum kullanıcıya gösterilir, hiçbir şey sessizce ezilmez.
- Seçilmemiş bir klasöre dokunmak.
- Arka planda fark edilir kaynak tüketmek (OneDrive'ın yaptığı gibi).
- Kullanıcının kendi `.git` klasörünü bozmak ya da ona karışmak.

## 5. Kısıtlar

- Dil: **Rust** (Eren'in isteği).
- İki taraf farklı evlerde, farklı internet bağlantılarında olabilir (NAT arkasında). Port açmak gerekmemeli.
- Bütçe: Ücretli sunucu yok.
- Hedef platform: **Sadece Windows** (iki bilgisayar da Windows). Tauri sayesinde macOS/Linux ileride mümkün, ama şimdilik test edilmeyecek.

## 6. Yaklaşımlar

| | Yaklaşım | Artısı | Eksisi |
|---|---|---|---|
| **A ✅ (seçildi)** | **Arka planda Git motoru:** Her senkron sessiz bir commit. Git nesneleri iroh üzerinden karşıya aktarılır, birleştirme Git'in 3 yollu birleştirmesiyle yapılır. | Versiyonlama ve satır bazlı birleştirme yıllardır test edilmiş kodla hazır geliyor. Veri kaybı riski düşük. Emek arayüze gider. | Büyük binary dosyalarda geçmiş şişer (hariç tutma listesiyle hafifletilir). |
| B | Sıfırdan kendi motorumuz: içerik adresli depolama, kendi geçmiş formatı, kendi birleştirme algoritması. | Tamamen bize ait, potansiyel olarak daha hafif. | İş en az 3 kat. Senkron motorundaki bir bug sessiz veri kaybı demek. |
| ~~C~~ | Syncthing + Git üstüne arayüz | — | Rust değil, tek parça uygulama değil, satır bazlı birleştirme yok. Elendi. |

**Karar:** Eren A'yı seçti.

## 7. Eren'in kararları

- Sadece Eren ve arkadaşı
- Sadece iki bilgisayar da açıkken doğrudan senkron
- "Senkronla" butonu + 20 saniyelik debounce'lu otomatik senkron
- Versiyon sistemi
- Çakışmada satır bazlı otomatik birleştirme, aynı satır çakışmasında yan yana seçim ekranı
- Rust, modern/prestijli arayüz
- Arka planda Git motoru (Yaklaşım A)

## 8. Mimari

```
┌──────────────── Eren'in PC ────────────────┐        ┌──────── Arkadaşın PC ────────┐
│  Tauri arayüz (web: React/Svelte)          │        │   (aynısı)                    │
│        │ Tauri komutları/olaylar            │        │                               │
│  Rust çekirdek                              │        │                               │
│   ├─ İzleyici (notify) + 20 sn debounce     │        │                               │
│   ├─ Sürüm motoru (gitoxide/git2)           │◄──────►│                               │
│   │    ayrı git-dir: %APPDATA%\OtonomSync\...  │ iroh   │                               │
│   ├─ Ağ (iroh, QUIC, uçtan uca şifreli)     │ (P2P)  │                               │
│   └─ Ayarlar / eşleşme anahtarları          │        │                               │
└─────────────────────────────────────────────┘        └───────────────────────────────┘
```

### 8.1 Sürüm motoru
- Her senkron klasörü için uygulamanın kendi veri klasöründe **bare olmayan ayrı bir git-dir** tutulur, çalışma ağacı (work-tree) kullanıcının klasörüdür. Projede `.git` klasörü oluşturulmaz.
- Kullanıcının klasöründe zaten bir `.git` varsa senkrona **dahil edilmez** ve hiç dokunulmaz.
- Senkrondan önce yerel değişiklikler otomatik commit edilir (mesaj: cihaz adı + zaman).
- Karşıdan gelen commit'lerle 3 yollu birleştirme yapılır (ortak ata = son senkronlanmış commit).
- Temiz birleşirse çalışma ağacı güncellenir. Çakışma varsa çalışma ağacına **çakışma işaretleri yazılmaz**: dosya kullanıcıda olduğu gibi kalır, çakışma arayüzde çözülür, çözüm sonrası birleştirme commit'i atılır.
- Binary dosyalarda satır birleştirmesi yapılmaz. Çakışırsa "benimki / onunki / ikisini de sakla" seçeneği sunulur.

### 8.2 Ağ
- **iroh** ile doğrudan bağlantı: NAT delme yapılır, olmazsa iroh'un ücretsiz relay'i kullanılır. Trafik her durumda uçtan uca şifreli.
- **Eşleşme:** Bir taraf eşleşme kodu (ya da QR) üretir, diğeri girer. İki cihaz birbirinin açık anahtarını kalıcı olarak saklar. Başka hiçbir cihaz bağlanamaz.
- Protokol: Kendi küçük mesaj protokolümüz (ref'leri karşılaştır → eksik git nesnelerini packfile olarak gönder).

### 8.3 Senkron akışı
1. Tetikleyici: buton, debounce bitişi ya da karşı tarafın çevrim içi olması
2. Yerel değişiklikleri commit et
3. Karşı tarafla ref'leri karşılaştır, eksik nesneleri alıp ver
4. Birleştir → temizse uygula, çakışma varsa "Çakışma var" durumuna geç ve arayüzde göster
5. Her iki taraf da aynı commit'e ulaşınca "Senkronlandı ✓"

Birleştirme sırasında kullanıcı dosyayı değiştirirse yazma işlemi iptal edilir ve senkron baştan alınır. Uygulama kullanıcının yeni değişikliğinin üstüne asla yazmaz.

### 8.4 İlk senkron, silme ve yeniden adlandırma *(Claude'un kararları)*
- **İlk eşleşme:** Klasörü paylaşan taraf "kaynak" olur. Diğer taraf boş bir klasör seçer ve tüm içerik oraya gelir. Seçilen klasör boş değilse kullanıcı uyarılır ve iki seçenek sunulur: boş klasör seç ya da mevcut içerikle birleştir (birleştirmede ortak ata yoktur, farklı dosyalar çakışma olarak gösterilir).
- **Silme** karşıya da yansır, ama dosya geçmişte kalır ve "Geçmiş" ekranından geri getirilebilir. Bir tarafın sildiği dosyayı diğer taraf değiştirdiyse bu bir çakışmadır ve arayüzde sorulur.
- **Yeniden adlandırma** Git'in benzerlik tespitiyle yakalanır.

### 8.5 Hariç tutma
- Klasör başına `.otonomsyncignore` (gitignore sözdizimi)
- Varsayılan liste: `node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `*.tmp`, IDE geçici dosyaları, `desktop.ini`, `Thumbs.db`, `~$*`
- Arayüzde "çok büyük dosya" uyarısı (varsayılan eşik 50 MB)

## 9. Arayüz

- **Çerçeve:** Tauri 2 (Rust arka uç, web ön yüz). Electron'a göre çok düşük RAM.
- **Tarz:** Koyu tema öncelikli, cam (blur) efektli kartlar, ince animasyonlar, sistem tepsisinde yaşayan uygulama
- **Ana ekranlar:**
  - **Pano:** Senkron klasörleri, karşı cihazın durumu (çevrim içi/dışı), son senkron zamanı, debounce sayacı (geri sayım animasyonu), büyük "Senkronla" butonu
  - **Geçmiş:** Zaman çizelgesi. Her sürümde kim, ne zaman, hangi dosyalar. Tıklanınca dosya farkları.
  - **Çakışma çözücü:** Yan yana diff görünümü, satır bazında "benimki / onunki / ikisi / düzenle"
  - **Ayarlar:** Eşleşme, klasör ekle/çıkar, hariç tutma listesi, debounce süresi (varsayılan 20 sn), başlangıçta açılma
- **Sistem tepsisi simgesi:** Senkron / bekliyor / çakışma / çevrim dışı durumlarını renkle gösterir.
- Arayüz dili: Türkçe

## 10. Performans hedefleri

- Boşta: ~%0 CPU, < 40 MB RAM (arka uç + WebView pencere kapalıyken; pencere açıkken WebView ek tüketir)
- Dosya izleme olay tabanlı (Windows ReadDirectoryChangesW / notify), periyodik tarama yok
- Kurulum boyutu: < 15 MB

## 11. Geliştiriciye bırakılanlar

- Ön yüz çerçevesi (Svelte ya da React) ve bileşen kütüphanesi
- gitoxide mi git2 (libgit2) mi: Birleştirme desteğinin olgunluğuna göre seçilir. git2 birleştirmede daha olgun.
- Protokolün mesaj formatı
- Test stratejisinin detayı. Ancak **senkron/birleştirme motoru için otomatik testler zorunlu** (veri kaybı başarısızlık kriteri).

## 12. Netleşenler

- İsim: **OtonomSync**
- İki bilgisayar da Windows

## 13. Mantık ve optimizasyon kontrolü — bulunan sorunlar ve çözümler

### Mantık hataları (veri kaybı ya da sonsuz döngü riski)

1. **Aynı anda senkron yarışı.** İki taraf da aynı anda otomatik senkron başlatırsa ikisi de ayrı birleştirme commit'i üretir. Sonra bu iki commit'i birleştirmeye çalışırlar ve bu sonsuza kadar sürebilir (ping-pong).
   → **Çözüm:** Senkronu her zaman tek bir taraf yönetir. Bağlantı kurulunca **senkron kilidi** alınır. Birleştirmeyi yalnızca kilidi alan taraf yapar, diğer taraf sonucu düz ilerletme (fast-forward) ile alır. İki taraf aynı anda isterse kilidi node ID'si küçük olan alır.

2. **Uygulama kendi yazdığını değişiklik sanar.** Karşıdan gelen dosyalar diske yazılınca izleyici bunu yeni değişiklik olarak görür. 20 sn sonra yeniden senkron başlar ve döngü oluşur.
   → **Çözüm:** Uygulama yazdığı dosyaların yol+hash listesini tutar ve bunlara ait olayları yok sayar. Ayrıca ağaç bir önceki commit'le aynıysa **boş commit atılmaz**, senkron başlamaz.

3. **Hiç bitmeyen debounce.** Sürekli değişen bir dosya (log, derleme çıktısı) sayacı sürekli sıfırlarsa senkron hiç gerçekleşmez.
   → **Çözüm:** 20 sn debounce'a ek olarak **en fazla 2 dakika bekleme sınırı**: ilk değişiklikten 2 dk sonra ne olursa olsun senkron yapılır. Ayrıca sürekli değişen dosya arayüzde "hariç tutmak ister misin?" diye önerilir.

4. **Çözülmemiş çakışma varken yeni senkron.** Çakışma ekranı açıkken yeni değişiklikler gelirse durum karışır.
   → **Çözüm:** O klasörde çakışma çözülene kadar senkron **durdurulur**. Yerel commit'ler devam eder, çözüm sonrası hepsi birlikte senkronlanır. Arayüzde "Çakışma bekliyor" uyarısı ve tepside kırmızı ikon gösterilir.

5. **Yazma sırasında kullanıcı dosyayı değiştirirse** (8.3'te vardı, yöntemi netleşti): Her dosya yazılmadan hemen önce boyut+değiştirilme zamanı birleştirme başındaki değerle karşılaştırılır. Farklıysa senkron iptal edilir ve baştan alınır.
   → Yazma her zaman **geçici dosya + atomik değiştirme** (Windows `ReplaceFileW`/rename) ile yapılır. Yarım yazılmış dosya asla oluşmaz.

### Windows'a özel tuzaklar

6. **Satır sonları (CRLF/LF).** Git'in `core.autocrlf` ayarı açık kalırsa dosyaların satır sonlarını değiştirir. Her senkronda tüm dosyalar "değişmiş" görünür.
   → `core.autocrlf=false`. Dosyalar bayt bayt korunur.
7. **Büyük/küçük harf.** Windows'ta `Main.rs` ile `main.rs` aynı dosyadır.
   → `core.ignorecase=true`. Sadece harf değiştiren yeniden adlandırmalar özel olarak ele alınır.
8. **Uzun yollar** (260 karakter sınırı, `node_modules` derinliği).
   → `core.longpaths=true` ve `\\?\` önekli yollar.
9. **Kilitli dosyalar.** Bir editör ya da derleyici dosyayı açık tutuyorsa yazma başarısız olur.
   → Artan bekleme süresiyle 5 deneme yapılır. Olmazsa dosya "bekleyen" olarak işaretlenir ve arayüzde gösterilir. Senkronun geri kalanı devam eder.
10. **Windows'un geçici/sistem dosyaları** (`desktop.ini`, `Thumbs.db`, `~$` ile başlayan Office kilit dosyaları) varsayılan hariç tutma listesine eklendi.

### Optimizasyon

11. **Her senkronda tüm klasörü taramak pahalı.** `git status` tüm ağacı gezer.
    → İzleyicinin bildirdiği değişen yollar biriktirilir ve **sadece onlar** index'e eklenir. Tam tarama sadece uygulama açılışında yapılır, çünkü kapalıyken olan değişiklikler kaçmış olabilir. Index'in stat önbelleği sayesinde bu tarama da hızlıdır.
12. **Depo zamanla şişer.** Her senkron yeni nesneler üretir.
    → Boşta kalınca (örneğin 10 dk hareketsizlik) haftada bir `gc`/repack yapılır. Arayüzde depo boyutu gösterilir.
13. **Ağda gereksiz veri.** Sadece karşıda olmayan nesneler packfile olarak delta sıkıştırmasıyla gönderilir. Küçük bir değişiklik birkaç KB tutar.
14. **RAM hedefi ve WebView.** Pencere sadece gizlenirse WebView2 50–100 MB tutmaya devam eder.
    → Pencere kapatılınca WebView **tamamen yok edilir**, uygulama sadece tepside Rust çekirdeğiyle yaşar. Böylece boşta < 40 MB hedefi tutar.
15. **İzleyici olay seli.** `npm install` gibi işlemler binlerce olay üretir.
    → Olaylar kanalda birleştirilir (aynı yol tek kayıt). Hariç tutulan yollar izleyici seviyesinde erkenden elenir.

### Bilinen sınırlar (bilerek kabul edilenler)

- iroh'un ücretsiz genel relay sunucuları garanti vermez. Doğrudan bağlantı (NAT delme) çoğu ev internetinde çalışır, relay sadece yedektir. Gerekirse ileride Eren'in kendi bilgisayarında relay çalıştırılabilir.
- Büyük binary dosyaların geçmişi depo boyutunu büyütür. 50 MB uyarısı ve hariç tutma listesi bunu hafifletir, tamamen çözmez.

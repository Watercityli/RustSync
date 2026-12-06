<p align="center">
  <img src="docs/images/logo.png" width="72" alt="OtonomSync logosu" />
</p>

<h1 align="center">OtonomSync</h1>

<p align="center">
  Ekibinle <b>sadece seçtiğin klasörleri</b> senkron tutan, her değişikliğin geçmişini saklayan, sunucusuz ve hafif bir masaüstü uygulaması.
</p>

<p align="center">
  <a href="https://github.com/Watercityli/otonomsync/releases/latest"><img src="https://img.shields.io/github/v/release/Watercityli/otonomsync?label=s%C3%BCr%C3%BCm" alt="Son sürüm" /></a>
  <img src="https://img.shields.io/badge/platform-Windows-5b8cff" alt="Platform: Windows" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-kullan%C4%B1m%20lisans%C4%B1-3ddc97" alt="Lisans: kullanım lisansı" /></a>
</p>

<p align="center">
  <img src="docs/images/pano.png" width="860" alt="OtonomSync: klasör panosu, üyeler ve senkron durumu" />
</p>

---

## Neden?

OneDrive gibi servisler tek bir proje klasörünü paylaşmak isterken Masaüstü'nü, Belgeler'i ve Resimler'i de yedeklemeye girişiyor, arka planda kaynak tüketiyor ve kontrol edilemez hâle geliyor. OtonomSync tam tersini yapıyor: ekibin, seçtiğin klasörler, o kadar. Başka hiçbir yere dokunmuyor.

## Özellikler

| | |
|---|---|
| **Ekip çalışması** | Davet koduyla istediğin kadar üye ekle. Klasörler kanal gibi listelenir. Kimin çevrim içi olduğunu ve **kimin şu an hangi dosyada çalıştığını** görürsün. Ekip sohbeti de var. |
| **Ses kanalı** | Discord tarzı: kenar çubuğundaki **Ses kanalı**'na tıkla, içerideki herkesle konuş. Yankı engelleme ve gürültü bastırma açık, ses Opus ile sıkıştırılıp doğrudan ve şifreli gider. Konuşanın avatarı yeşil yanar; mikrofonu kapatabilir ya da sesi tamamen kesebilirsin. |
| **Sadece seçili klasörler** | Masaüstün, belgelerin ve diğer her şey olduğu yerde kalır. Ekipteki her klasöre katılmak zorunda değilsin. |
| **Doğrudan bağlantı** | Bilgisayarlar [iroh](https://iroh.computer) ile birbirine doğrudan bağlanır. Arada sunucu ya da bulut yoktur, port açmak gerekmez, trafik uçtan uca şifrelidir. |
| **Otomatik ya da elle senkron** | Kaydedince 20 sn sayaç başlar, bitince değişiklik gider. İstersen klasör başına otomatik senkronu kapat: o zaman hiçbir şey sen **Senkronla**'ya basmadan gidip gelmez. |
| **Versiyon geçmişi** | Her senkron bir sürümdür. Dosya başına **+eklenen / −silinen satır** sayısını ve farkı görür, tek dosyayı ya da tüm klasörü eski bir hâline döndürürsün. Geri yükleme geçmişi silmez. |
| **Akıllı birleştirme** | Farklı satırlardaki değişiklikler otomatik birleşir. Aynı satırdaysa iki sürüm yan yana gösterilir, sen seçersin. |
| **Sıfır veri kaybı** | Senkron sırasında senin kaydettiğin dosya asla ezilmez. Birleştirilemeyen her durum ekrana gelir. Dosyalar bayt bayt aynen aktarılır (satır sonu ya da `.gitattributes` dönüşümü yok). Rastgele çok cihazlı stres testleriyle doğrulanır. |
| **Hafif** | Rust çekirdek. Boştayken ~17 MB RAM, zamanlayıcı ya da ağ oturumu yok. Pencere kapanınca arayüz bellekten çıkar, uygulama tepside yaşar. |
| **Kendini günceller** | Yeni sürüm çıktığında üstte **Şimdi güncelle** şeridi belirir. Güncelleme GitHub'dan indirilir, **imzası doğrulanır**, kurulur ve uygulama yeniden başlar. |
| **Projene karışmaz** | Klasörün içine `.git` koymaz. Geçmiş `%APPDATA%\OtonomSync` altında tutulur. Klasörde kendi Git deponuz varsa ona dokunulmaz. |

## Ekranlar

| Geçmiş: dosya başına satır değişimi | Çakışma çözücü |
|---|---|
| <img src="docs/images/gecmis.png" alt="Geçmiş ekranı" /> | <img src="docs/images/cakisma.png" alt="Çakışma ekranı" /> |
| **Ekip sohbeti** | **Davet** |
| <img src="docs/images/sohbet.png" alt="Sohbet ekranı" /> | <img src="docs/images/invite.png" alt="Davet penceresi" /> |

## Adım adım kurulum ve kullanım

### Adım 1: İndir ve kur

1. [**Releases**](https://github.com/Watercityli/otonomsync/releases/latest) sayfasından `OtonomSync_x.y.z_x64-setup.exe` dosyasını indir ve çalıştır. Yönetici izni istemez.
2. Mavi **"Windows bilgisayarınızı korudu"** ekranı çıkarsa **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla. Kurulum dosyası kod imzalama sertifikasıyla imzalı olmadığı için çıkar ve bir kez görünür.
3. Son ekranda **Masaüstü kısayolu oluştur** kutusunu işaretli bırak ve **Bitir**'e bas.

> Gereksinim: Windows 10 ya da 11. WebView2 Windows 11'de hazır gelir, Windows 10'da eksikse kurulum kendisi indirir.

Bundan sonraki sürümleri elle indirmen gerekmez: uygulama yeni sürümü kendisi bulur ve **Şimdi güncelle** der.

### Adım 2: Ekip kur ya da katıl

<img src="docs/images/welcome.png" width="640" alt="Karşılama ekranı" />

- **Ekip kuran kişi:** Ekip adını yaz ve **Ekibi kur**'a bas.
- **Katılan kişi:** Sana gönderilen davet kodunu **Davetle katıl** kutusuna yapıştır ve **Katıl**'a bas.

### Adım 3: Üye davet et

1. Sağ üstteki **Davet et**'e bas.
2. **Kodu kopyala**'ya bas ve kodu davet ettiğin kişiye güvendiğin bir yoldan gönder (WhatsApp, Discord…).
3. O kişi katılınca pencerede "… ekibe katıldı" yazar.

Kod **10 dakika** geçerlidir ve **tek kullanımlıktır**. Süresi dolarsa ya da kullanılırsa pencere bunu gösterir. **Yeni kod** ile yenisini oluşturabilirsin; yeni kod eskisini geçersiz kılar. Ekipteki herkes davet edebilir, yeni üyeyi diğer herkes otomatik olarak tanır.

### Adım 4: Klasör paylaş ya da katıl

- **Paylaşan:** Sol alttaki **Klasör paylaş**'a bas ve klasörü seç (ör. `otonomkod`).
- **Diğer üyeler:** Klasör, soldaki **Katılabileceğin klasörler** bölümünde görünür. **Katıl**'a bas ve **boş** bir klasör seç; içerik oraya gelir.

### Adım 5: Çalış

- Bir dosyayı kaydettiğinde halkada 20 saniyelik geri sayım başlar, bitince değişiklik ekibe gider.
- Sağdaki üye listesinde bir üyenin adının altında yeşil noktalı bir dosya görürsen, o üyenin o dosyada **henüz göndermediği değişiklik** var demektir. Aynı dosyada çalışmadan önce haber vermek çakışmaları önler.
- Bir üyenin bilgisayarı kapalıysa değişiklikler bekler, açılınca kendiliğinden gider. Başka bir üye çevrim içiyse değişikliği o da iletir.
- Otomatik senkronu kapatmak için klasör başlığındaki **Otomatik senkron** anahtarını kapat. Kapalıyken hiçbir şey gidip gelmez; hazır olduğunda **Senkronla**'ya bas.

<img src="docs/images/manual.png" width="640" alt="Elle senkron modu" />

Pencereyi kapatmak uygulamayı kapatmaz, uygulama tepside çalışmaya devam eder. Tamamen çıkmak için tepsi simgesine sağ tıklayıp **Çıkış**'ı seç.

| Tepsi simgesi | Anlamı |
|---|---|
| 🟢 Yeşil | Her şey senkron |
| 🔵 Mavi | Değişiklik bekliyor ya da aktarılıyor |
| 🔴 Kırmızı | Çakışma ya da hata var, uygulamayı aç |
| ⚪ Gri | Ekipte çevrim içi kimse yok |

### Ses kanalı

1. Sol alttaki **Ses kanalı**'na tıkla. İlk seferde Windows mikrofon izni isteyebilir.
2. Kanaldaki herkes altta listelenir; konuşanın avatarı yeşil halkayla yanar. Sağdaki üye listesinde de kanaldakilerin yanında hoparlör simgesi olur.
3. Alttaki çubuktan mikrofonu kapat/aç, sesi tamamen kes ya da kanaldan ayrıl.

Kanaldayken pencereyi kapatırsan görüşme kesilmez, pencere tepsiye gizlenir. Ses sadece kanaldayken çalışır; boşta hiçbir kaynak kullanmaz. 5–6 kişiye kadar rahat çalışır.

### Aynı satırı değiştirdiyseniz

1. Klasördeki **Çakışmalar** sekmesinde kırmızı bir sayı belirir.
2. Her parça için **Benimki**, **Onunki**, **İkisi de** ya da **Düzenle**'yi seç.
3. **Uygula**'ya bas. Sonuç ekibe gider.

### Eski bir sürüme dönmek

1. Klasördeki **Geçmiş** sekmesine geç. Her dosyanın yanında kaç satır eklenip silindiği yazar.
2. Bir dosyaya tıkla, sağda farkı gör.
3. **Bu hâline geri yükle**'ye ya da tüm klasör için **Bu sürüme döndür**'e bas.

Döndüğün hâl de yeni bir sürüm olarak kaydedilir, istersen geri alabilirsin.

### Senkronlanmayan dosyalar

`node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `.vs/`, `.idea/`, `*.tmp`, `desktop.ini`, `Thumbs.db` ve `~$*` zaten hariçtir. Kendi kurallarını **Ayarlar → Senkronlanmayacak dosyalar** alanına ya da klasörün kökündeki `.otonomsyncignore` dosyasına `.gitignore` sözdizimiyle yazabilirsin. Zaten senkronlanan bir dosyayı sonradan hariç tutarsan kimsede silinmez, son hâlinde kalır.

## Sık sorulanlar

<details>
<summary><b>Eski (0.1) sürümde iki kişiyle kullanıyorduk, ne yapmalıyız?</b></summary>

Hiçbir şey. 0.2'ye geçtiğinizde ikiniz otomatik olarak aynı ekibe alınırsınız, klasörleriniz ve geçmişiniz aynen kalır. Sonra **Davet et** ile başka üyeler ekleyebilirsiniz. 0.1 kendini güncelleyemediği için 0.2'yi bir kez elle kurmanız gerekir; sonrasında güncellemeler otomatik.
</details>

<details>
<summary><b>Yanlışlıkla bir dosyayı sildim, geri gelir mi?</b></summary>

Evet. **Geçmiş** sekmesinde dosyanın silindiği sürümü bul, dosyaya tıkla ve **Dosyayı geri getir**'e bas.
</details>

<details>
<summary><b>Bir üye ekipten ayrılırsa ya da çıkarılırsa ne olur?</b></summary>

Çıkarılan üye artık hiçbir ekip üyesine bağlanamaz. Onun bilgisayarındaki dosyalar ve geçmiş olduğu gibi kalır. Kendi isteğinle **Ayarlar → Ekipten ayrıl** dersen de klasörlerin ve geçmişi bilgisayarında durur, sadece senkron durur.
</details>

<details>
<summary><b>Farklı şehirlerdeysek de çalışır mı?</b></summary>

Evet. iroh önce bilgisayarları doğrudan bağlamayı dener. Olmazsa ücretsiz bir aktarma (relay) sunucusu üzerinden geçer. İki durumda da trafik uçtan uca şifrelidir, aktarma sunucusu içeriği göremez.
</details>

<details>
<summary><b>Davet kodu çalışmıyor.</b></summary>

Kod 10 dakika geçerli ve tek kullanımlıktır. Kodun tamamını kopyaladığından ve davet edenin uygulamasının açık olduğundan emin ol. Olmazsa davet edenden **Yeni kod** iste.
</details>

## Geliştirme

Gereksinimler: [Rust](https://rustup.rs) (stable), Node.js 20+, Windows'ta WebView2.

```bash
# senkron motorunun testleri (stres testleri dahil)
cargo test -p otonomsync-core

# uygulamayı geliştirme modunda çalıştır
cd apps/desktop
npm install
npx tauri dev

# aynı bilgisayarda ikinci bir örnek (ayrı veri klasörüyle)
set OTONOMSYNC_DATA_DIR=C:\temp\otonomsync-ikinci
npx tauri dev
```

Tauri olmadan, sahte verilerle sadece arayüzü görmek için `apps/desktop` içinde `npx vite` çalıştırıp `http://localhost:5173/preview/index.html?s=pano` adresini aç. `s` parametresi `pano`, `syncing`, `synced`, `manual`, `gecmis`, `cakisma`, `sohbet`, `ayarlar`, `welcome`, `invite` ya da `update` olabilir.

### Sürüm yayınlama

1. `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/package.json` ve iki `Cargo.toml` içindeki sürümü artır, commit'le ve gönder.
2. GitHub'da **Actions → Release → Run workflow**'a bas ve etiketi yaz (ör. `v0.3.0`).

İş akışı Windows'ta testleri çalıştırır, kurulum dosyasını üretir, güncelleme için imzalar ve `latest.json` ile birlikte Releases'e yükler. Kurulu uygulamalar yeni sürümü buradan bulur. İmzalama için depo ayarlarında `TAURI_SIGNING_PRIVATE_KEY` gizli değeri tanımlı olmalı.

### Proje yapısı

```
otonomsync/
├── crates/core/          Senkron motoru (Tauri'den bağımsız, tüm testler burada)
├── apps/desktop/
│   ├── src-tauri/        Tauri kabuğu: komutlar, sistem tepsisi, güncelleyici
│   ├── src/              Svelte 5 arayüz
│   └── preview/          Tarayıcıda sahte verilerle arayüz önizlemesi
└── docs/                 Mimari, güvenlik, tasarım dokümanı ve planlar
```

Motorun nasıl çalıştığı için [Mimari](docs/MIMARI.md), davet, ekip ve bağlantı güvenliği için [Güvenlik](docs/GUVENLIK.md) belgesine bak.

## Durum

Sürüm 0.2. Senkron motoru 100'ü aşkın otomatik testle doğrulanıyor: birleştirme, çakışma, yarıda kesilen ve eşzamanlı senkron, güvensiz yollar, davet saldırıları, 2 ve 3 cihazlı rastgele stres testleri (yakınsama ve sıfır sürüm kaybı) ve üç motorun gerçek ağ üzerinden uçtan uca ekip senkronu.

Bilinen sınırlar:
- Windows için tasarlandı (macOS ve Linux derlenir ama test edilmedi).
- Kurulum dosyası kod imzalama sertifikasıyla imzalı olmadığı için ilk kurulumda SmartScreen uyarısı çıkar. Güncellemeler ise ayrı bir anahtarla imzalanır ve doğrulanır.
- Bir dosya, editör tarafından kilitliyken çok dar bir zaman aralığında kaydedilirse üzerine yazılabilir. Bu durumda eski hâli geçmişte kalır.

## Lisans

Telif hakkı © 2026 Eren Gün. Tüm hakları saklıdır.

OtonomSync'i kurup kullanabilir, kaynak kodunu inceleyip kendi kullanımın için derleyebilirsin. **Yayınlama, dağıtma, paylaşma ve türetilmiş sürüm yayınlama hakları yalnızca hak sahibine aittir.** Ayrıntılar için [LICENSE](LICENSE).

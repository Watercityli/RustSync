<p align="center">
  <img src="docs/images/logo.png" width="72" alt="OtonomSync logosu" />
</p>

<h1 align="center">OtonomSync</h1>

<p align="center">
  İki bilgisayar arasında <b>sadece seçtiğin klasörü</b> senkron tutan, her değişikliğin geçmişini saklayan, sunucusuz ve hafif bir masaüstü uygulaması.
</p>

<p align="center">
  <a href="https://github.com/Watercityli/otonomsync/releases/latest"><img src="https://img.shields.io/github/v/release/Watercityli/otonomsync?label=s%C3%BCr%C3%BCm" alt="Son sürüm" /></a>
  <img src="https://img.shields.io/badge/platform-Windows-5b8cff" alt="Platform: Windows" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-3ddc97" alt="Lisans: MIT" /></a>
</p>

<p align="center">
  <img src="docs/images/syncing.png" width="820" alt="OtonomSync pano ekranı: iki bilgisayar arasında senkron" />
</p>

---

## Neden?

OneDrive gibi servisler tek bir proje klasörünü paylaşmak isterken Masaüstü'nü, Belgeler'i ve Resimler'i de yedeklemeye girişiyor, arka planda kaynak tüketiyor ve kontrol edilemez hâle geliyor. OtonomSync tam tersini yapıyor. İki kişi, iki bilgisayar ve tek bir klasör var. Başka hiçbir yere dokunmuyor.

## Özellikler

| | |
|---|---|
| **Sadece seçili klasör** | Masaüstün, belgelerin ve diğer her şey olduğu yerde kalır. |
| **Doğrudan bağlantı** | İki bilgisayar [iroh](https://iroh.computer) ile birbirine doğrudan bağlanır. Arada sunucu ya da bulut yoktur, port açmak gerekmez. Trafik uçtan uca şifrelidir. |
| **Otomatik senkron** | Bir dosyayı kaydedince 20 sn sayaç başlar. Kaydetmeye devam ettikçe sayaç baştan başlar. Sürekli değişiklik olsa bile en geç 2 dakikada bir gönderilir. İstersen "Senkronla"ya bas. |
| **Versiyon geçmişi** | Her senkron bir sürümdür. Dosya farklarını görebilir, tek dosyayı ya da tüm klasörü eski bir hâline döndürebilirsin. Geri yükleme geçmişi silmez. |
| **Akıllı birleştirme** | İkiniz aynı dosyanın farklı satırlarını değiştirdiyseniz otomatik birleşir. Aynı satırdaysa iki sürüm yan yana gösterilir ve sen seçersin. |
| **Sessiz veri kaybı yok** | Senkron sırasında senin kaydettiğin bir dosya asla ezilmez, birleştirilemeyen her durum ekrana gelir. |
| **Hafif** | Rust çekirdek. Boştayken zamanlayıcı ya da ağ oturumu çalışmaz. Pencere kapanınca arayüz bellekten tamamen çıkar ve uygulama sistem tepsisinde yaşar. Kurulum dosyası yaklaşık 4 MB. |
| **Projene karışmaz** | Klasörün içine `.git` koymaz. Geçmiş `%APPDATA%\OtonomSync` altında tutulur. Klasörde kendi Git deponuz varsa ona dokunulmaz. |

## Ekranlar

| Ayarlar | Arkadaşın çevrim dışıyken |
|---|---|
| <img src="docs/images/ayarlar.png" alt="Ayarlar ekranı" /> | <img src="docs/images/offline.png" alt="Çevrim dışı durumu" /> |


## Adım adım kurulum ve kullanım

Toplam süre yaklaşık 5 dakika. İki bilgisayarda da aynı adımlar uygulanır, sadece 3. ve 4. adımlarda iki taraf farklı düğmelere basar.

### Adım 1: Kurulum dosyasını indir

[**Releases**](https://github.com/Watercityli/otonomsync/releases/latest) sayfasına git ve `OtonomSync_x.y.z_x64-setup.exe` dosyasını indir.

> Gereksinim: Windows 10 ya da 11. Uygulamanın kullandığı WebView2 Windows 11'de hazır gelir. Windows 10'da eksikse kurulum kendisi indirir.

### Adım 2: Kur

1. İndirdiğin dosyayı çift tıklayarak çalıştır. Yönetici izni istemez, sadece senin kullanıcına kurulur.
2. Mavi **"Windows bilgisayarınızı korudu"** ekranı çıkarsa **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla. Bu uyarı, kurulum dosyası dijital olarak imzalı olmadığı için çıkar ve sadece bir kez görünür.
3. Kurulumun son ekranında **Masaüstü kısayolu oluştur** kutusunu işaretli bırak ve **Bitir**'e bas.

Uygulama açılır ve sağ alttaki sistem tepsisine bir simge yerleşir.

### Adım 3: İki bilgisayarı eşleştir (bir kere yapılır)

<img src="docs/images/eslesme.png" width="640" alt="Eşleşme ekranı" />

| Birinci bilgisayar | İkinci bilgisayar |
|---|---|
| 1. **Kod oluştur**'a bas. | |
| 2. **Kodu kopyala**'ya bas ve kodu arkadaşına gönder (WhatsApp, Discord…). | |
| | 3. Kodu **Kod gir** kutusuna yapıştır. |
| | 4. **Eşleş**'e bas. |
| 5. İki ekran da Pano'ya geçer. | 5. İki ekran da Pano'ya geçer. |

Kod 10 dakika geçerlidir ve tek kullanımlıktır. Eşleşmeden sonra iki bilgisayar birbirini şifreli kimlikleriyle tanır ve başka hiçbir cihaz bağlanamaz.

### Adım 4: Paylaşılacak klasörü seç

| Klasörün olduğu bilgisayar | Diğer bilgisayar |
|---|---|
| 1. **Klasör seç**'e bas ve paylaşmak istediğin klasörü seç (ör. `otonomkod`). | |
| | 2. Ekranın üstünde "… klasörünü paylaşmak istiyor" bildirimi çıkar. **Klasör seç ve al**'a bas. |
| | 3. **Boş** bir klasör seç (yoksa yeni bir klasör oluştur). İçerik oraya gelir. |

Klasörün içeriği birkaç saniye içinde ikinci bilgisayara kopyalanır.

### Adım 5: Çalışmaya başla

<img src="docs/images/syncing.png" width="640" alt="Pano ekranı" />

Artık hiçbir şey yapmana gerek yok:
- Bir dosyayı kaydettiğinde ortadaki halkada 20 saniyelik bir geri sayım başlar ve bitince değişiklik arkadaşına gider.
- Arkadaşının değişiklikleri de aynı şekilde sana gelir.
- Arkadaşının bilgisayarı kapalıysa değişiklikler bekler ve açıldığında kendiliğinden gönderilir.
- Hemen göndermek istersen ortadaki halkaya tıkla.

Pencereyi kapatmak uygulamayı kapatmaz, uygulama tepside çalışmaya devam eder. Tamamen çıkmak için tepsi simgesine sağ tıklayıp **Çıkış**'ı seç.

| Tepsi simgesi | Anlamı |
|---|---|
| 🟢 Yeşil | Her şey senkron |
| 🔵 Mavi | Değişiklik bekliyor ya da aktarılıyor |
| 🔴 Kırmızı | Çakışma ya da hata var, uygulamayı aç |
| ⚪ Gri | Arkadaşının bilgisayarı kapalı |

### İkiniz aynı satırı değiştirirseniz

<img src="docs/images/cakisma.png" width="640" alt="Çakışma ekranı" />

1. Sol menüde **Çakışmalar**'ın yanında kırmızı bir sayı belirir. Oraya tıkla.
2. Her parça için **Benimki**, **Onunki**, **İkisi de** ya da **Düzenle** seçeneklerinden birini seç.
3. **Uygula**'ya bas. Sonuç arkadaşına da gider.

### Eski bir sürüme dönmek

<img src="docs/images/gecmis.png" width="640" alt="Geçmiş ekranı" />

1. Sol menüden **Geçmiş**'e git.
2. Bir dosyaya tıkla ve sağ tarafta neyin değiştiğine bak.
3. **Bu hâline geri yükle**'ye bas ya da tüm klasör için **Bu sürüme döndür**'ü kullan.

Geri yükleme geçmişi silmez. Döndüğün hâl de yeni bir sürüm olarak kaydedilir, istersen geri alabilirsin.

### Senkronlanmayan dosyalar
`node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `.vs/`, `.idea/`, `*.tmp`, `desktop.ini`, `Thumbs.db` ve `~$*` zaten hariçtir. Kendi kurallarını **Ayarlar → Senkronlanmayacak dosyalar** alanına ya da klasörün kökündeki `.otonomsyncignore` dosyasına `.gitignore` sözdizimiyle yazabilirsin.

Zaten senkronlanan bir dosyayı sonradan hariç tutarsan dosya iki tarafta da silinmez. Son senkronlanan hâlinde kalır, sonraki değişiklikleri artık gönderilmez.

## Sık sorulanlar

<details>
<summary><b>İkimiz aynı anda aynı dosyayı değiştirirsek ne olur?</b></summary>

Farklı satırlara dokunduysanız değişiklikler otomatik birleşir. Aynı satırı değiştirdiyseniz **Çakışmalar** ekranında iki sürüm yan yana gösterilir. Her parça için *Benimki*, *Onunki*, *İkisi de* ya da *Düzenle* seçeneklerinden birini seçersin. İkili dosyalarda (resim gibi) "ikisini de sakla" seçeneği diğer sürümü `dosya (arkadaş).png` adıyla ekler.
</details>

<details>
<summary><b>Yanlışlıkla bir dosyayı sildim, geri gelir mi?</b></summary>

Evet. **Geçmiş** ekranında dosyanın silindiği sürümü bul, dosyaya tıkla ve **Dosyayı geri getir**'e bas.
</details>

<details>
<summary><b>Eşleşme kodu çalışmıyor.</b></summary>

Kodun 10 dakika içinde ve tamamıyla kopyalandığından, iki bilgisayarda da uygulamanın açık olduğundan emin ol. Kod tek kullanımlıktır. Hata alırsan birinci bilgisayarda yeni bir kod oluştur.
</details>

<details>
<summary><b>Farklı şehirlerdeysek de çalışır mı?</b></summary>

Evet. iroh önce iki bilgisayarı doğrudan bağlamayı dener (NAT delme). Olmazsa ücretsiz bir aktarma (relay) sunucusu üzerinden geçer. İki durumda da trafik uçtan uca şifrelidir ve aktarma sunucusu içeriği göremez.
</details>

<details>
<summary><b>Bilgisayar açılınca kendiliğinden başlasın mı?</b></summary>

**Ayarlar → Windows açılınca başlat** seçeneğini aç. Uygulama pencere açmadan doğrudan tepside başlar.
</details>

## Geliştirme

Gereksinimler: [Rust](https://rustup.rs) (stable), Node.js 20+, Windows'ta WebView2.

```bash
# senkron motorunun testleri
cargo test -p otonomsync-core

# uygulamayı geliştirme modunda çalıştır
cd apps/desktop
npm install
npx tauri dev

# aynı bilgisayarda ikinci bir örnek (ayrı veri klasörüyle)
set OTONOMSYNC_DATA_DIR=C:\temp\otonomsync-ikinci
npx tauri dev

# kurulum dosyası (target/release/bundle/nsis altında)
npx tauri build
```

Tauri olmadan, sahte verilerle sadece arayüzü görmek için `apps/desktop` içinde `npx vite` çalıştırıp `http://localhost:5173/preview/index.html?s=pano` adresini aç. `s` parametresi `pano`, `syncing`, `offline`, `gecmis`, `cakisma`, `ayarlar`, `eslesme` ya da `offer` olabilir.

### Linux'tan Windows kurulum dosyası üretmek

```bash
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
cd apps/desktop && npx tauri build --target x86_64-pc-windows-gnu --bundles nsis
```

### Proje yapısı

```
otonomsync/
├── crates/core/          Senkron motoru (Tauri'den bağımsız, tüm testler burada)
├── apps/desktop/
│   ├── src-tauri/        Tauri kabuğu: komutlar, sistem tepsisi, pencere yaşam döngüsü
│   ├── src/              Svelte 5 arayüz
│   └── preview/          Tarayıcıda sahte verilerle arayüz önizlemesi
└── docs/                 Mimari, güvenlik, tasarım dokümanı ve uygulama planı
```

Motorun nasıl çalıştığı için [Mimari](docs/MIMARI.md), eşleşme ve bağlantı güvenliği için [Güvenlik](docs/GUVENLIK.md) belgesine bak.

## Durum

İlk sürüm (0.1). Senkron motoru 85 otomatik testle doğrulanıyor: birleştirme, çakışma, yarıda kesilen senkron, eşzamanlı senkron isteği, güvensiz yol, eşleşme saldırıları ve iki motorun gerçek ağ üzerinden uçtan uca senkronu. Windows'a özel testler (kilitli dosya, sadece harf değişen yeniden adlandırma) CI'da Windows üzerinde çalışır.

Bilinen sınırlar:
- Sadece iki bilgisayar ve Windows için tasarlandı (macOS ve Linux derlenir ama test edilmedi).
- Kurulum dosyası imzasız olduğu için SmartScreen uyarısı çıkar.
- Bir dosya, editör tarafından kilitliyken çok dar bir zaman aralığında kaydedilirse üzerine yazılabilir. Bu durumda eski hâli geçmişte kalır.

### Performans hedefleri

| Ölçüm | Hedef |
|---|---|
| Boşta RAM (pencere kapalı) | < 40 MB |
| Boşta CPU | ~%0 (zamanlayıcı yok, dakikada bir varlık kontrolü) |
| 5.000 dosyalı klasörde açılış taraması | < 3 sn |
| Kurulum dosyası | ~4 MB |

## Lisans

[MIT](LICENSE) © 2026 Eren Gün. Kodu kullanabilir, değiştirebilir ve dağıtabilirsin; lisans metnini korumak yeterli.

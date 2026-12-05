<p align="center">
  <img src="docs/images/logo.png" width="72" alt="OtonomSync logosu" />
</p>

<h1 align="center">OtonomSync</h1>

<p align="center">
  İki bilgisayar arasında <b>sadece seçtiğin klasörü</b> senkron tutan, her değişikliğin geçmişini saklayan, sunucusuz ve hafif bir masaüstü uygulaması.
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

| Geçmiş ve dosya farkı | Çakışma çözücü |
|---|---|
| <img src="docs/images/gecmis.png" alt="Geçmiş ekranı" /> | <img src="docs/images/cakisma.png" alt="Çakışma ekranı" /> |
| **Eşleşme** | **Arkadaşın çevrim dışıyken** |
| <img src="docs/images/eslesme.png" alt="Eşleşme ekranı" /> | <img src="docs/images/offline.png" alt="Çevrim dışı durumu" /> |

## Kurulum

1. [Releases](../../releases) sayfasından `OtonomSync_x.y.z_x64-setup.exe` dosyasını indir ve çalıştır. Yönetici izni istemez.
2. Kurulumun son ekranında **Masaüstü kısayolu oluştur** kutusunu işaretli bırak. Başlat menüsü kısayolu her durumda oluşur.
3. Aynı dosyayı arkadaşın da kursun.

> **"Windows bilgisayarınızı korudu" uyarısı:** Kurulum dosyası dijital olarak imzalı olmadığı için Windows SmartScreen ilk çalıştırmada uyarı gösterir. **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla.

Gereksinim: Windows 10 veya 11. WebView2, Windows 11'de hazır gelir. Windows 10'da yoksa kurulum kendisi indirir.

## Kullanım

### 1. Eşleşme (bir kere yapılır)
- Bir bilgisayarda **Kod oluştur**'a bas ve kodu arkadaşına güvendiğin bir yoldan gönder.
- Diğer bilgisayarda **Kod gir**'e yapıştırıp **Eşleş**'e bas.

Kod 10 dakika ve tek kullanım için geçerlidir. Eşleşmeden sonra iki cihaz birbirini kriptografik kimlikleriyle tanır ve başka hiçbir cihaz bağlanamaz. Ayrıntılar [Güvenlik](docs/GUVENLIK.md) belgesinde.

### 2. Klasör paylaşma
- Klasörü paylaşacak taraf **Klasör seç** ile klasörü ekler (ör. `otonomkod`).
- Diğer tarafta "… klasörünü paylaşmak istiyor" bildirimi çıkar. **Boş** bir klasör seçilir ve içerik oraya gelir.

### 3. Günlük kullanım
Hiçbir şey yapmana gerek yok. Kaydettiğin değişiklikler 20 saniye sonra arkadaşına gider, onunkiler de sana gelir. Arkadaşının bilgisayarı kapalıysa değişiklikler bekler ve açıldığında kendiliğinden gönderilir.

Pencereyi kapatmak uygulamayı kapatmaz. Tamamen çıkmak için sistem tepsisindeki simgeye sağ tıklayıp **Çıkış**'ı seç.

| Tepsi simgesi | Anlamı |
|---|---|
| 🟢 Yeşil | Her şey senkron |
| 🔵 Mavi | Değişiklik bekliyor ya da aktarılıyor |
| 🔴 Kırmızı | Çakışma ya da hata var, uygulamayı aç |
| ⚪ Gri | Arkadaşının bilgisayarı kapalı |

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

Evet. **Geçmiş** ekranında dosyanın silindiği sürümü bul, dosyaya tıkla ve **Dosyayı geri getir**'e bas. Tüm klasörü eski bir hâline de döndürebilirsin. Önceki hâl yine geçmişte kalır.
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

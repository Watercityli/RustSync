# OtonomSync

İki Windows bilgisayar arasında **seçtiğin klasörü** senkron tutan, her değişikliğin geçmişini saklayan hafif bir masaüstü uygulaması. OneDrive'ın yerine, sadece iki kişi için.

- Doğrudan bağlantı (iroh, uçtan uca şifreli). Arada sunucu yok, port açmak gerekmiyor.
- Değişiklikten **20 sn** sonra otomatik senkron. Sürekli değişiklik olsa bile en geç **2 dk** içinde. İstersen "Senkronla" butonu.
- Her senkron bir sürüm. Geçmişte dosya farklarını görebilir, tek dosyayı ya da tüm klasörü geri yükleyebilirsin.
- İkiniz farklı satırları değiştirdiyseniz otomatik birleşir. Aynı satırdaysa yan yana gösterir, sen seçersin. Hiçbir değişiklik sessizce ezilmez.
- Projenin içine `.git` koymaz. Geçmiş `%APPDATA%\OtonomSync` altında durur.

## Kurulum

1. `OtonomSync_x.y.z_x64-setup.exe` dosyasını iki bilgisayara da kur.
2. Birinde **Kod oluştur**'a bas, kodu arkadaşına gönder. O **Kod gir**'e yapıştırsın.
3. Klasörü paylaşacak taraf **Klasör seç** ile klasörü (ör. `otonomkod`) eklesin.
4. Diğer tarafta "… klasörünü paylaşmak istiyor" bildirimi çıkar. **Boş** bir klasör seç, içerik oraya gelir.

Uygulama sistem tepsisinde yaşar. Pencereyi kapatmak uygulamayı kapatmaz. Tamamen çıkmak için tepsi menüsünden **Çıkış**'ı seç.

| Tepsi rengi | Anlamı |
|---|---|
| Yeşil | Her şey senkron |
| Mavi | Değişiklik bekliyor ya da senkronlanıyor |
| Kırmızı | Çakışma ya da hata, uygulamayı aç |
| Gri | Arkadaşının bilgisayarı kapalı |

## Hariç tutulanlar

`node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `*.tmp`, `.vs/`, `.idea/`, `desktop.ini`, `Thumbs.db` ve `~$*` zaten senkronlanmaz. Kendi kurallarını klasörün kökündeki `.otonomsyncignore` dosyasına (gitignore sözdizimi) ya da **Ayarlar → Senkronlanmayacak dosyalar** alanına yazabilirsin.

Zaten senkronlanan bir dosyayı sonradan hariç tutarsan dosya iki tarafta da silinmez. Son senkronlanan hâlinde donar, sonraki değişiklikleri artık gönderilmez.

## Geliştirme

```bash
# motor testleri
cargo test -p otonomsync-core

# arayüz + uygulama (geliştirme modu)
cd apps/desktop
npm install
npx tauri dev

# iki örneği aynı bilgisayarda denemek için
set OTONOMSYNC_DATA_DIR=C:\temp\os-ikinci && npx tauri dev

# kurulum dosyası
npx tauri build
```

`apps/desktop/preview/` sadece tarayıcıda arayüz önizlemesi içindir (Tauri olmadan, sahte verilerle): `npx vite` çalıştırıp `http://localhost:5173/preview/index.html?s=pano` adresini aç (`s` = `pano`, `synced`, `gecmis`, `cakisma`, `ayarlar`, `eslesme`, `offer`).

### Yapı

| Klasör | İçerik |
|---|---|
| `crates/core` | Tüm senkron mantığı (Tauri'den bağımsız): sürüm deposu (git2), birleştirme, güvenli diske yazma, protokol, iroh ağı, izleyici, motor |
| `apps/desktop/src-tauri` | Tauri kabuğu: komutlar, sistem tepsisi, pencere yaşam döngüsü |
| `apps/desktop/src` | Svelte 5 arayüz |
| `docs/superpowers` | Tasarım dokümanı ve uygulama planı |

## Performans hedefleri (Windows'ta ölçülecek)

| Ölçüm | Hedef | Sonuç |
|---|---|---|
| Boşta RAM (pencere kapalı) | < 40 MB | henüz ölçülmedi |
| Boşta CPU | < %0,1 | henüz ölçülmedi |
| 5.000 dosyalı klasörde açılış taraması | < 3 sn | henüz ölçülmedi |
| Kurulum dosyası | < 15 MB | henüz ölçülmedi |
